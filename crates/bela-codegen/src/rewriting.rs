//! The rules of `sympy.codegen.rewriting`'s optimizations: the queries,
//! values and cost functions of `exp2_opt`, `log2_opt`, `log1p_opt`,
//! `logsumexp_2terms_opt`, `create_expand_pow_optimization`'s and
//! `FuncMinusOneOptim.replace_in_Add`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::order::sympy_args;
use crate::{Error, Result};

/// The function a `FuncMinusOneOptim` replaces: a built-in function, or
/// `Pow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FuncClass {
    Func(Func),
    Pow,
}

impl FuncClass {
    /// `e.func == self`.
    fn is(self, e: &Expr) -> bool {
        match (self, e.node()) {
            (FuncClass::Func(f), Node::Func(g, _)) => f == *g,
            (FuncClass::Pow, Node::Pow(_)) => true,
            _ => false,
        }
    }

    /// `e.has(self)`.
    fn in_tree(self, e: &Expr) -> bool {
        crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|x| self.is(x))
    }
}

/// `expr.count(query)`: the subexpressions (in preorder, repeated as they
/// occur) for which `query` holds.
pub fn count(e: &Expr, query: &dyn Fn(&Expr) -> bool) -> i64 {
    let mut n = 0;
    let mut stack = vec![e.clone()];
    while let Some(x) = stack.pop() {
        if query(&x) {
            n += 1;
        }
        stack.extend(sympy_args(&x).into_iter().rev());
    }
    n
}

/// `exp2_opt`'s query: `p.is_Pow and p.base == 2`.
pub fn exp2_query(e: &Expr) -> bool {
    matches!(e.node(), Node::Pow([b, _]) if b.as_number().is_some_and(|n| *n == crate::Number::int(2)))
}

/// `exp2_opt`'s value: `exp2(p.exp)`.
pub fn exp2_value(ctx: &Context, e: &Expr) -> Result<Expr> {
    ctx.func(Func::Exp2, &[e.args()[1].clone()])
}

/// `log2_opt`'s cost: the divisions and the transcendental functions of
/// non-numbers.
pub fn log2_cost(e: &Expr) -> i64 {
    count(e, &|x| match x.node() {
        Node::Pow([_, ex]) => ask(ex, Fact::Negative) == Some(true),
        Node::Func(Func::Log | Func::Log2, a) => !crate::assume::is_number(&a[0]),
        _ => false,
    })
}

/// The arguments of the two `exp`s of `log(exp(a) + exp(b))`.
fn logsumexp_args(e: &Expr) -> Option<(Expr, Expr)> {
    let Node::Func(Func::Log, a) = e.node() else {
        return None;
    };
    if a.len() != 1 {
        return None;
    }
    let Node::Add(_) = a[0].node() else {
        return None;
    };
    let terms = sympy_args(&a[0]);
    if terms.len() != 2 {
        return None;
    }
    let arg = |t: &Expr| match t.node() {
        Node::Func(Func::Exp, x) => Some(x[0].clone()),
        _ => None,
    };
    Some((arg(&terms[0])?, arg(&terms[1])?))
}

/// `logsumexp_2terms_opt`'s query.
pub fn logsumexp_query(e: &Expr) -> bool {
    logsumexp_args(e).is_some()
}

/// `logsumexp_2terms_opt`'s value: `Max(a, b) + log1p(exp(Min(a, b)))`.
pub fn logsumexp_value(ctx: &Context, e: &Expr) -> Result<Expr> {
    let (a, b) =
        logsumexp_args(e).ok_or_else(|| Error::InvalidArgument("not a logsumexp".into()))?;
    let mx = ctx.func(Func::Max, &[a.clone(), b.clone()])?;
    let mn = ctx.func(Func::Min, &[a, b])?;
    let l = ctx.func(Func::Log1p, &[ctx.func(Func::Exp, &[mn])?])?;
    ctx.add([mx, l])
}

/// `log1p_opt`'s value of a `log`: `expand_log(l.replace(log, lambda
/// arg: log(arg.factor()))).replace(log(_u + 1), log1p(_u))`, `_u` not a
/// number nor a sum.
pub fn log1p_value(ctx: &Context, l: &Expr) -> Result<Expr> {
    let factored = ctx.replace_bottom_up(l, &mut |x| match x.node() {
        Node::Func(Func::Log, a) if a.len() == 1 => {
            let f = crate::ext::polys::polys().factor(ctx, &a[0], &[])?;
            Ok(Some(ctx.func(Func::Log, &[f])?))
        }
        _ => Ok(None),
    })?;
    let expanded = ctx.expand_log_full(&factored, true, false, false)?;
    ctx.replace_bottom_up(&expanded, &mut |x| {
        let Node::Func(Func::Log, a) = x.node() else {
            return Ok(None);
        };
        if a.len() != 1 || !matches!(a[0].node(), Node::Add(_)) {
            return Ok(None);
        }
        let terms = sympy_args(&a[0]);
        if terms.len() != 2 {
            return Ok(None);
        }
        let u = match (terms[0].is_one(), terms[1].is_one()) {
            (true, false) => &terms[1],
            (false, true) => &terms[0],
            _ => return Ok(None),
        };
        if crate::assume::is_number(u) || matches!(u.node(), Node::Add(_)) {
            return Ok(None);
        }
        Ok(Some(ctx.func(Func::Log1p, std::slice::from_ref(u))?))
    })
}

fn sqrtm1_parts(ctx: &Context, e: &Expr) -> Option<(Expr, Expr, Expr)> {
    let Node::Add(terms) = e.node() else {
        return None;
    };
    let [left, right] = terms.as_ref() else {
        return None;
    };
    let (constant, term) = if left.as_number().is_some() {
        (left, right)
    } else {
        (right, left)
    };
    constant.as_number()?;
    let (coeff, power) = ctx.as_coeff_mul(term);
    let coeff = coeff.expr(ctx);
    let Node::Pow([base, exponent]) = power.node() else {
        return None;
    };
    if *exponent != ctx.rat(1.into(), 2.into()) || ctx.neg_(constant) != coeff {
        return None;
    }
    Some((coeff, base.clone(), power))
}

pub fn sqrtm1_query(ctx: &Context, e: &Expr) -> bool {
    sqrtm1_parts(ctx, e).is_some()
}

/// c*sqrt(a) - c = c*(a - 1)/(sqrt(a) + 1), for finite inputs.
pub fn sqrtm1_value(ctx: &Context, e: &Expr) -> Result<Expr> {
    let Some((coeff, base, power)) = sqrtm1_parts(ctx, e) else {
        return Ok(e.clone());
    };
    let numerator = ctx.mul([coeff, ctx.sub(&base, &ctx.one())?])?;
    let denominator = ctx.add([power, ctx.one()])?;
    ctx.div(&numerator, &denominator)
}

/// `FuncMinusOneOptim._group_Add_terms(add)`: the sum of the numbers, the
/// terms with the function and the others.
pub fn group_add_terms(
    ctx: &Context,
    add: &Expr,
    func: FuncClass,
) -> Result<(Expr, Vec<Expr>, Vec<Expr>)> {
    let (mut numbers, mut non_num) = (vec![], vec![]);
    for a in sympy_args(add) {
        if crate::assume::is_number(&a) {
            numbers.push(a);
        } else {
            non_num.push(a);
        }
    }
    let mut numsum = ctx.zero();
    for n in numbers {
        numsum = ctx.add([numsum, n])?;
    }
    let (with, other): (Vec<Expr>, Vec<Expr>) = non_num.into_iter().partition(|a| func.in_tree(a));
    Ok((numsum, with, other))
}

/// `bool(a < b)`, false when it can't be decided.
fn lt(ctx: &Context, a: &Expr, b: &Expr) -> Result<bool> {
    let r = ctx.relational(Compound::StrictLessThan, a, b)?;
    Ok(matches!(r.node(), Node::Special(crate::Special::True)))
}

/// `FuncMinusOneOptim.replace_in_Add(e)`: the terms `c*func(args)` that
/// cancel some of the sum's number `n` made `c*func_m_1(args)` (with `n`
/// made `n + c`).
pub fn replace_in_add(
    ctx: &Context,
    e: &Expr,
    func: FuncClass,
    func_m_1: Func,
    opportunistic: bool,
) -> Result<Expr> {
    let (mut numsum, with_func, other) = group_add_terms(ctx, e, func)?;
    if numsum.is_zero() {
        return Ok(e.clone());
    }
    let sign = |x: &Expr| ctx.func(Func::Sign, std::slice::from_ref(x));
    let abs = |x: &Expr| ctx.func(Func::Abs, std::slice::from_ref(x));
    let (mut substituted, mut untouched) = (vec![], vec![]);
    for w in with_func {
        let found = if matches!(w.node(), Node::Mul(_)) {
            let (f, c): (Vec<Expr>, Vec<Expr>) =
                sympy_args(&w).into_iter().partition(|a| func.is(a));
            if f.len() == 1 && c.len() == 1 {
                Some((f[0].clone(), c[0].clone()))
            } else {
                None
            }
        } else if func.is(&w) {
            Some((w.clone(), ctx.one()))
        } else {
            None
        };
        if let Some((f, coeff)) = found
            && crate::assume::is_number(&coeff)
            && sign(&coeff)? == ctx.neg(&sign(&numsum)?)?
        {
            let sum = ctx.add([coeff.clone(), numsum.clone()])?;
            let substitute = if opportunistic {
                lt(ctx, &abs(&sum)?, &abs(&numsum)?)?
            } else {
                sum.is_zero()
            };
            if substitute {
                numsum = sum;
                let inner = ctx.func(func_m_1, &sympy_args(&f))?;
                substituted.push(ctx.mul([coeff, inner])?);
                continue;
            }
        }
        untouched.push(w);
    }
    let mut args = vec![numsum];
    args.extend(substituted);
    args.extend(untouched);
    args.extend(other);
    ctx.add(args)
}

/// `FuncMinusOneOptim`'s cost: `expr.count_ops() - 10*expr.count(func_m_1)`.
pub fn func_minus_one_cost(ctx: &Context, e: &Expr, func_m_1: Func) -> i64 {
    let n = count(
        e,
        &|x| matches!(x.node(), Node::Func(g, _) if *g == func_m_1),
    );
    ctx.count_ops(e) - 10 * n
}

/// `create_expand_pow_optimization`'s query, without `base_req`: an
/// integer power at most `limit` in absolute value.
pub fn expand_pow_query(e: &Expr, limit: &Expr) -> Option<Expr> {
    let Node::Pow([b, x]) = e.node() else {
        return None;
    };
    let Some(crate::Number::Integer(n)) = x.as_number() else {
        return None;
    };
    let ok = match limit.as_number() {
        Some(l) => {
            let a = crate::Number::Integer(n.abs());
            a.cmp_value(l) != std::cmp::Ordering::Greater
        }
        None => false,
    };
    ok.then(|| b.clone())
}

/// `create_expand_pow_optimization`'s value: the power as an unevaluated
/// product, `1/` that for a negative exponent.
pub fn expand_pow_value(ctx: &Context, p: &Expr) -> Result<Expr> {
    let (b, x) = (&p.args()[0], &p.args()[1]);
    let Some(crate::Number::Integer(n)) = x.as_number() else {
        return Err(Error::InvalidArgument("not an integer power".into()));
    };
    let k = n
        .abs()
        .to_i64()
        .and_then(|n| usize::try_from(n).ok())
        .filter(|&n| n <= isize::MAX as usize)
        .ok_or_else(|| {
            Error::Overflow("cannot fit 'Integer' into an index-sized integer".into())
        })?;
    let mut factors = Vec::new();
    factors.try_reserve_exact(k).map_err(|_| Error::Memory)?;
    factors.resize(k, b.clone());
    let m = ctx.mul_unevaluated(factors)?;
    let u = ctx.unevaluated_expr(&m)?;
    if n.is_negative() || n.is_zero() {
        ctx.div(&ctx.one(), &u)
    } else {
        Ok(u)
    }
}

/// Function-name codec shared by callback views and portable callers.
pub fn function_named(name: &str) -> bela_core::Result<Func> {
    Func::from_name(name).ok_or_else(|| {
        bela_core::Error::InvalidArgument(format!("{name} is not a built-in function"))
    })
}
pub fn function_class_named(name: &str) -> bela_core::Result<FuncClass> {
    if name == "Pow" {
        Ok(FuncClass::Pow)
    } else {
        function_named(name).map(FuncClass::Func)
    }
}
pub fn is_log(expression: &Expr) -> bool {
    matches!(expression.node(), Node::Func(Func::Log, _))
}
