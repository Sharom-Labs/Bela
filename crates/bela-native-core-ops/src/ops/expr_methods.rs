//! `Expr`'s and `Basic`'s own methods that are one engine operation (or
//! another table operation) of the receiver: the series methods
//! (`lseries`, `nseries`, `aseries`), `as_coeff_exponent`,
//! `is_meromorphic`, the decompositions (`as_numer_denom`, `as_base_exp`,
//! `as_real_imag`, `as_terms`, `as_coefficient`, `extract_*`,
//! `could_extract_minus_sign`), `cancel`/`together`, and `Basic`'s
//! `simplify`, `count_ops` and `compare`.

use bela_core::{Error, Expr, Node};

use crate::bind::{Args, bind};
use crate::context::Ctx;
use crate::error::{NativeError, Result};
use crate::op::{Lit, Op, Param, Ty, opt, pos, varargs, varkw};
use crate::value::Value;

static SIMPLIFY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("simplify");

const SELF: Param = pos("self", Ty::Basic);

macro_rules! method {
    ($stat:ident, $name:literal, $class:literal, $home:literal, $params:expr, $kernel:expr) => {
        pub static $stat: Op = Op::method($name, $home, $class, $params, Ty::Any, $kernel);
    };
}

method!(
    EXPR_LSERIES,
    "Expr.lseries",
    "Expr",
    "sympy.core.expr.Expr.lseries",
    &[
        SELF,
        opt("x", Ty::Expr, Lit::None),
        opt("x0", Ty::Expr, Lit::Int(0)),
        opt("dir", Ty::Str, Lit::Str("+")),
        opt("logx", Ty::Expr, Lit::None),
        opt("cdir", Ty::Expr, Lit::Int(0))
    ],
    lseries
);
method!(
    EXPR_NSERIES,
    "Expr.nseries",
    "Expr",
    "sympy.core.expr.Expr.nseries",
    &[
        SELF,
        opt("x", Ty::Expr, Lit::None),
        opt("x0", Ty::Expr, Lit::Int(0)),
        opt("n", Ty::Int, Lit::Int(6)),
        opt("dir", Ty::Str, Lit::Str("+")),
        opt("logx", Ty::Expr, Lit::None),
        opt("cdir", Ty::Expr, Lit::Int(0))
    ],
    nseries
);
method!(
    EXPR_ASERIES,
    "Expr.aseries",
    "Expr",
    "sympy.core.expr.Expr.aseries",
    &[
        SELF,
        opt("x", Ty::Expr, Lit::None),
        opt("n", Ty::Int, Lit::Int(6)),
        opt("bound", Ty::Int, Lit::Int(0)),
        opt("hir", Ty::Truthy, Lit::Bool(false))
    ],
    aseries
);
method!(
    EXPR_AS_COEFF_EXPONENT,
    "Expr.as_coeff_exponent",
    "Expr",
    "sympy.core.expr.Expr.as_coeff_exponent",
    &[SELF, pos("x", Ty::Expr)],
    as_coeff_exponent
);
method!(
    EXPR_IS_MEROMORPHIC,
    "Expr.is_meromorphic",
    "Expr",
    "sympy.core.expr.Expr.is_meromorphic",
    &[SELF, pos("x", Ty::Expr), pos("a", Ty::Expr)],
    is_meromorphic
);
method!(
    EXPR_AS_TERMS,
    "Expr.as_terms",
    "Expr",
    "sympy.core.expr.Expr.as_terms",
    &[SELF],
    as_terms
);
method!(
    EXPR_AS_COEFFICIENT,
    "Expr.as_coefficient",
    "Expr",
    "sympy.core.expr.Expr.as_coefficient",
    &[SELF, pos("expr", Ty::Expr)],
    as_coefficient
);
method!(
    EXPR_EXTRACT_MULTIPLICATIVELY,
    "Expr.extract_multiplicatively",
    "Expr",
    "sympy.core.expr.Expr.extract_multiplicatively",
    &[SELF, pos("c", Ty::Expr)],
    extract_multiplicatively
);
method!(
    EXPR_EXTRACT_BRANCH_FACTOR,
    "Expr.extract_branch_factor",
    "Expr",
    "sympy.core.expr.Expr.extract_branch_factor",
    &[SELF, opt("allow_half", Ty::Truthy, Lit::Bool(false))],
    extract_branch_factor
);
method!(
    EXPR_AS_NUMER_DENOM,
    "Expr.as_numer_denom",
    "Expr",
    "sympy.core.expr.Expr.as_numer_denom",
    &[SELF],
    |c, a| pair(c.core.numer_denom(&recv(c, a)?)?)
);
method!(
    EXPR_AS_BASE_EXP,
    "Expr.as_base_exp",
    "Expr",
    "sympy.core.expr.Expr.as_base_exp",
    &[SELF],
    |c, a| pair(c.core.base_exp(&recv(c, a)?)?)
);
method!(
    EXPR_COULD_EXTRACT_MINUS_SIGN,
    "Expr.could_extract_minus_sign",
    "Expr",
    "sympy.core.expr.Expr.could_extract_minus_sign",
    &[SELF],
    |c, a| Ok(Value::Bool(c.core.has_minus_sign(&recv(c, a)?)?))
);
method!(
    EXPR_AS_REAL_IMAG,
    "Expr.as_real_imag",
    "Expr",
    "sympy.core.expr.Expr.as_real_imag",
    &[
        SELF,
        opt("deep", Ty::Truthy, Lit::Bool(true)),
        varkw("hints")
    ],
    as_real_imag
);
method!(
    EXPR_CANCEL,
    "Expr.cancel",
    "Expr",
    "sympy.core.expr.Expr.cancel",
    &[SELF, varargs("gens", Ty::Any), varkw("args")],
    |c, a| forward(c, a, &crate::ops::polys::CANCEL)
);
method!(
    EXPR_TOGETHER,
    "Expr.together",
    "Expr",
    "sympy.core.expr.Expr.together",
    &[SELF, varargs("args", Ty::Any), varkw("kwargs")],
    |c, a| forward(c, a, &crate::ops::polys::TOGETHER)
);
method!(
    BASIC_SIMPLIFY,
    "Basic.simplify",
    "Basic",
    "sympy.core.basic.Basic.simplify",
    &[SELF, varkw("kwargs")],
    |c, a| forward(c, a, &SIMPLIFY)
);
method!(
    BASIC_COUNT_OPS,
    "Basic.count_ops",
    "Basic",
    "sympy.core.basic.Basic.count_ops",
    &[SELF, opt("visual", Ty::Truthy, Lit::None)],
    count_ops
);
method!(
    BASIC_COMPARE,
    "Basic.compare",
    "Basic",
    "sympy.core.basic.Basic.compare",
    &[SELF, pos("other", Ty::Expr)],
    compare
);

fn recv(ctx: &Ctx<'_>, a: &Args) -> Result<Expr> {
    a.basic(ctx, 0)
}

fn pair((a, b): (Expr, Expr)) -> Result<Value> {
    Ok(Value::Tuple(vec![Value::Expr(a), Value::Expr(b)]))
}

fn long(ctx: &Ctx<'_>, v: &Value) -> Result<i64> {
    ctx.host.int(v)?.to_i64().ok_or_else(|| {
        NativeError::Core(Error::Overflow(
            "Python int too large to convert to C long".into(),
        ))
    })
}

/// `sympify(v)`, None staying None.
fn opt_sympify(ctx: &Ctx<'_>, v: &Value) -> Result<Option<Expr>> {
    match v {
        Value::None => Ok(None),
        v => ctx.sympify_expr(v).map(Some),
    }
}

/// `op(self, *varargs, **varkw)`.
pub fn forward(ctx: &Ctx<'_>, a: &Args, op: &'static Op) -> Result<Value> {
    let mut positional = vec![a.value(0)];
    positional.extend(a.varargs.iter().cloned());
    op.run(ctx, &bind(op, positional, a.varkw.clone())?)
}

/// `e.lseries(x=None, x0=0, dir='+', logx=None, cdir=0)`: the terms one at
/// a time.
fn lseries(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let x = opt_sympify(ctx, &a.value(1))?;
    let x0 = ctx.sympify_expr(&a.value(2))?;
    let dir = ctx.string(&a.value(3), "dir")?;
    let logx = opt_sympify(ctx, &a.value(4))?;
    let cdir = ctx.sympify_expr(&a.value(5))?;
    let mut terms = ctx
        .core
        .lseries(&e, x.as_ref(), &x0, &dir, logx.as_ref(), &cdir)?;
    Ok(Value::iter(move || Ok(terms.next_term()?.map(Value::Expr))))
}

/// `e.nseries(x=None, x0=0, n=6, dir='+', logx=None, cdir=0)`.
fn nseries(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let x = opt_sympify(ctx, &a.value(1))?;
    let x0 = ctx.sympify_expr(&a.value(2))?;
    let n = long(ctx, &a.value(3))?;
    let dir = ctx.string(&a.value(4), "dir")?;
    let logx = opt_sympify(ctx, &a.value(5))?;
    let cdir = ctx.sympify_expr(&a.value(6))?;
    let c = ctx.core;
    let r = ctx.detached(|| c.nseries(&e, x.as_ref(), &x0, n, &dir, logx.as_ref(), &cdir))?;
    Ok(Value::Expr(r))
}

/// `e.aseries(x=None, n=6, bound=0, hir=False)`.
fn aseries(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let x = ctx.sympify_expr(&a.value(1))?;
    let (n, bound) = (long(ctx, &a.value(2))?, long(ctx, &a.value(3))?);
    let hir = ctx.truthy(&a.value(4))?;
    let c = ctx.core;
    Ok(Value::Expr(
        ctx.detached(|| c.aseries(&e, &x, n, bound, hir))?,
    ))
}

fn as_coeff_exponent(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, x) = (recv(ctx, a)?, a.expr(ctx, 1)?);
    let c = ctx.core;
    pair(ctx.detached(|| c.as_coeff_exponent(&e, &x))?)
}

/// `e.is_meromorphic(x, a)`: None when undecided.
fn is_meromorphic(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let x = a.expr(ctx, 1)?;
    // `x.is_symbol`: symbols, `Indexed`, or a host class saying so.
    use bela_core::indexed::{Kind, kind};
    let symbol = matches!(x.node(), Node::Symbol(_))
        || matches!(kind(&x), Some(Kind::Indexed))
        || ctx.host.flag(&Value::Expr(x.clone()), "is_symbol");
    if !symbol {
        return Err(NativeError::Core(Error::Type(format!(
            "{} should be of symbol type",
            bela_core::display::to_str_checked(&x)?
        ))));
    }
    let at = a.expr(ctx, 2)?;
    let c = ctx.core;
    Ok(ctx
        .detached(|| c.is_meromorphic(&e, &x, &at))?
        .map_or(Value::None, Value::Bool))
}

/// `e.as_terms()`: `([(term, ((re, im), monom, ncpart)), ...], gens)`.
fn as_terms(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (terms, gens) = bela_core::order::as_terms(&recv(ctx, a)?);
    let items = terms
        .into_iter()
        .map(|t| {
            let data = Value::Tuple(vec![
                Value::Tuple(vec![Value::Float(t.coeff.re), Value::Float(t.coeff.im)]),
                Value::Tuple(t.monom.into_iter().map(Value::Int).collect()),
                Value::Tuple(t.ncpart.into_iter().map(Value::Expr).collect()),
            ]);
            Value::Tuple(vec![Value::Expr(t.term), data])
        })
        .collect();
    Ok(Value::Tuple(vec![
        Value::List(items),
        Value::List(gens.into_iter().map(Value::Expr).collect()),
    ]))
}

/// `e.as_coefficient(expr)`: `e/expr` when `expr` divides out of `e`
/// leaving no `expr`, else None.
fn as_coefficient(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, x) = (recv(ctx, a)?, a.expr(ctx, 1)?);
    let c = ctx.core;
    match c.extract_multiplicatively(&e, &x) {
        Some(r) if !r.is_zero() && !c.has_pattern(&r, &x)? => Ok(Value::Expr(r)),
        _ => Ok(Value::None),
    }
}

fn extract_multiplicatively(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, x) = (recv(ctx, a)?, a.expr(ctx, 1)?);
    Ok(ctx
        .core
        .extract_multiplicatively(&e, &x)
        .map_or(Value::None, Value::Expr))
}

fn extract_branch_factor(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let allow_half = ctx.truthy(&a.value(1))?;
    pair(ctx.core.branch_factor(&e, allow_half)?)
}

/// `e.as_real_imag(deep=True, **hints)`: None when `hints['ignore']` is
/// `e` (the other hints are not read).
pub fn as_real_imag(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    if let Some(ig) = crate::context::options::option(&a.varkw, "ignore")
        && matches!(ig, Value::Expr(i) if *i == e)
    {
        return Ok(Value::None);
    }
    let deep = ctx.truthy(&a.value(1))?;
    let c = ctx.core;
    pair(ctx.detached(|| c.as_real_imag_deep(&e, deep))?)
}

/// `count_ops(self, visual)`.
fn count_ops(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let c = ctx.core;
    let ops = c.count_ops_visual(&e);
    if !ctx.truthy(&a.value(1))? {
        return Ok(Value::Int(bela_core::Integer::from(
            ops.into_iter()
                .map(|(_, n)| n)
                .sum::<num_bigint::BigInt>(),
        )));
    }
    let terms = ops
        .into_iter()
        .map(|(name, n)| c.mul([c.symbol(&name), c.integer(n)]))
        .collect::<bela_core::Result<Vec<Expr>>>()?;
    Ok(Value::Expr(c.add(terms)?))
}

/// `self.compare(other)`: -1, 0 or 1 in SymPy's canonical order.
fn compare(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (e, o) = (recv(ctx, a)?, a.expr(ctx, 1)?);
    let r = bela_core::order::compare(&e, &o);
    if let Some(error) = bela_core::take_pending_error() {
        return Err(NativeError::Core(error));
    }
    Ok(Value::int(match r {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }))
}

method!(
    BASIC_IS_HYPERGEOMETRIC,
    "Basic.is_hypergeometric",
    "Basic",
    "sympy.core.basic.Basic.is_hypergeometric",
    &[SELF, pos("k", Ty::Basic)],
    is_hypergeometric
);

/// `self.is_hypergeometric(k)`: whether the term ratio is a rational
/// function of `k` (`hypersimp(self, k) is not None`); None for a term
/// with a `Piecewise`.
fn is_hypergeometric(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = recv(ctx, a)?;
    let piecewise = bela_core::traverse::post_order(std::slice::from_ref(&e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(bela_core::Func::Piecewise, _)));
    if piecewise {
        return Ok(Value::None);
    }
    let k = a.basic(ctx, 1)?;
    let c = ctx.core;
    Ok(Value::Bool(ctx.detached(|| c.hypersimp(&e, &k))?.is_some()))
}

method!(
    BASIC_COULD_EXTRACT_MINUS_SIGN,
    "Basic.could_extract_minus_sign",
    "Basic",
    "sympy.core.basic.Basic.could_extract_minus_sign",
    &[SELF],
    |_, _| Ok(Value::Bool(false))
);
