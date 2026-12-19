//! `Expr.coeff(x, n=1, right=False, _first=True)` (SymPy 1.14's
//! `sympy/core/expr.py`): the coefficient of `x**n` in the terms of `self`,
//! with SymPy's handling of noncommutative factors (with `right`, the
//! factors to the right of `x`).
//!
//! Step for step SymPy's method: `sympify(x)` (a non-`Basic` gives 0),
//! `as_int(n)`, `x` false or equal to `self`, `x` the number 1, `n == 0`
//! (the terms independent of `x`, through `as_independent`), then the
//! terms whose commutative factors include those of `x**n` and, when both
//! are noncommutative, the search for `x`'s noncommutative factors in the
//! terms' (`incommon`, `find`).

use bela_core::assume::{Fact, ask};
use bela_core::{Expr, Node, Number, Special};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::expr_decompose::{EXPR_AS_INDEPENDENT, args_cnc_of, is_assoc, make_args};
use crate::value::Value;

pub static EXPR_COEFF: Op = Op::method(
    "Expr.coeff",
    "sympy.core.expr.Expr.coeff",
    "Expr",
    &[
        pos("self", Ty::Basic),
        pos("x", Ty::Expr),
        opt("n", Ty::Int, Lit::Int(1)),
        opt("right", Ty::Truthy, Lit::Bool(false)),
        opt("_first", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Expr,
    kernel,
);

fn kernel(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = a.basic(ctx, 0)?;
    // `sympify(None)` is None (not a `Basic`).
    let x = match a.value(1) {
        Value::None => return Ok(Value::Expr(ctx.core.integer(0))),
        v => match ctx.sympify(&v)? {
            Value::Expr(x) => x,
            _ => return Ok(Value::Expr(ctx.core.integer(0))),
        },
    };
    let n = crate::integer_input::as_int(ctx, &a.value(2))?;
    let (right, first) = (a.truthy(ctx, 3)?, a.truthy(ctx, 4)?);
    coeff(ctx, &e, &x, &n.into(), right, first).map(Value::Expr)
}

/// `Add.make_args(e)` (`MatAdd` is an `Add`).
fn terms(e: &Expr) -> Vec<Expr> {
    make_args(e, false)
}

/// `Mul.make_args(e)` (`MatMul` is a `Mul`).
fn factors(e: &Expr) -> Vec<Expr> {
    make_args(e, true)
}

/// `e.is_Add`.
fn is_add(e: &Expr) -> bool {
    is_assoc(e, false)
}

/// `e.is_commutative` is True.
fn commutative(e: &Expr) -> bool {
    ask(e, Fact::Commutative) == Some(true)
}

/// `t.as_coeff_Mul()[0] is S.One`.
fn unit_coefficient(t: &Expr) -> bool {
    let c = match t.node() {
        Node::Mul(_) => bela_core::order::sympy_args(t).into_iter().next(),
        _ => Some(t.clone()),
    };
    match c {
        // A number is its own coefficient (zero's is 1).
        Some(c) if c.as_number().is_some() => {
            matches!(c.as_number(), Some(Number::Integer(i)) if i.is_one()) || c.is_zero()
        }
        // `oo`, `-oo` and `nan` are `Number`s too, their own coefficient
        // (`zoo` is not: its coefficient is 1).
        Some(c)
            if matches!(
                c.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
            ) =>
        {
            false
        }
        _ => true,
    }
}

/// `self.coeff(x, n, right, _first)` with `x` sympified and `n` an int.
pub fn coeff(
    ctx: &Ctx<'_>,
    e: &Expr,
    x: &Expr,
    n: &bela_core::Integer,
    right: bool,
    first: bool,
) -> Result<Expr> {
    let c = ctx.core;
    let zero = || c.integer(0);
    if !ctx.truthy(&Value::Expr(x.clone()))? {
        return Ok(zero());
    }
    if x == e {
        return Ok(c.integer(i64::from(n.is_one())));
    }
    if matches!(x.as_number(), Some(Number::Integer(i)) if i.is_one()) {
        let co2: Vec<Expr> = terms(e).into_iter().filter(unit_coefficient).collect();
        return if co2.is_empty() {
            Ok(zero())
        } else {
            Ok(c.add(co2)?)
        };
    }
    if n.is_zero() {
        if is_add(x) && is_add(e) {
            let co = coeff(ctx, e, x, &bela_core::Integer::from(1), right, true)?;
            if !ctx.truthy(&Value::Expr(co.clone()))? {
                return Ok(zero());
            }
            let mut parts = vec![];
            for t in terms(&co) {
                parts.push(if right {
                    c.mul([x.clone(), t])?
                } else {
                    c.mul([t, x.clone()])?
                });
            }
            return Ok(c.sub(e, &c.add(parts)?)?);
        }
        return independent(ctx, e, x, true).map(|(i, _)| i);
    }
    let x = c.pow(x, &c.integer(n.clone()))?;
    let (self_c, x_c) = (commutative(e), commutative(&x));
    if self_c && !x_c {
        return Ok(zero());
    }
    if first && is_add(e) && !self_c && !x_c {
        // The part that depends on x exactly.
        let xargs = factors(&x);
        let (_, dep) = independent(ctx, e, &x, false)?;
        let kept: Vec<Expr> = terms(&dep)
            .into_iter()
            .filter(|t| {
                let fs = factors(t);
                xargs.iter().all(|xi| fs.contains(xi))
            })
            .collect();
        let d = c.add(kept)?;
        let rv = coeff(ctx, &d, &x, &bela_core::Integer::from(1), right, false)?;
        if !is_add(&rv) || !right {
            return Ok(rv);
        }
        let mut c_parts = vec![];
        let mut nc_parts = vec![];
        for t in bela_core::order::sympy_args(&rv) {
            let (cp, ncp) = args_cnc_of(ctx, &t, false, true, true)?;
            c_parts.push(cp);
            nc_parts.push(ncp);
        }
        if c_parts.iter().any(|p| *p != c_parts[0]) {
            return Ok(rv);
        }
        let mut out = vec![];
        for nc in nc_parts {
            out.push(c.assoc_from_args(None, nc, true, None)?);
        }
        return Ok(c.add(out)?);
    }
    let one_c = self_c || x_c;
    let (xargs, nx) = args_cnc_of(ctx, &x, true, !x_c, true)?;
    let mut co2 = vec![];
    let mut co: Vec<(Vec<Expr>, Vec<Expr>)> = vec![];
    for t in terms(e) {
        let (margs, nc) = args_cnc_of(ctx, &t, true, !self_c, true)?;
        if xargs.len() > margs.len() {
            continue;
        }
        let resid: Vec<Expr> = margs
            .iter()
            .filter(|m| !xargs.contains(m))
            .cloned()
            .collect();
        if resid.len() + xargs.len() == margs.len() {
            if one_c {
                co2.push(c.mul(resid.into_iter().chain(nc))?);
            } else {
                co.push((resid, nc));
            }
        }
    }
    if one_c {
        return if co2.is_empty() {
            Ok(zero())
        } else {
            Ok(c.add(co2)?)
        };
    }
    nc_coeff(ctx, &co, &nx, right)
}

/// `self.as_independent(x)[...]` (`as_Add` given, or by default).
fn independent(ctx: &Ctx<'_>, e: &Expr, x: &Expr, as_add: bool) -> Result<(Expr, Expr)> {
    let keywords = if as_add {
        vec![("as_Add", Value::Bool(true))]
    } else {
        vec![]
    };
    let r = crate::bind::run_op(
        ctx,
        &EXPR_AS_INDEPENDENT,
        vec![Value::Expr(e.clone()), Value::Expr(x.clone())],
        keywords,
    )?;
    match r {
        Value::Tuple(parts) if parts.len() == 2 => {
            Ok((ctx.convert(&parts[0])?, ctx.convert(&parts[1])?))
        }
        _ => unreachable!("as_independent returns a pair"),
    }
}

/// The common leading part of two lists.
fn incommon(l1: &[Expr], l2: &[Expr]) -> Vec<Expr> {
    if l1.is_empty() || l2.is_empty() {
        return vec![];
    }
    let k = l1
        .iter()
        .zip(l2)
        .position(|(a, b)| a != b)
        .unwrap_or(l1.len().min(l2.len()));
    if k < l1.len().min(l2.len()) {
        l1[..k].to_vec()
    } else {
        l1.to_vec()
    }
}

/// Where `sub` appears in `l`: the first occurrence from the left, or with
/// `first` false the last.
fn find(l: &[Expr], sub: &[Expr], first: bool) -> Option<usize> {
    if sub.is_empty() || l.is_empty() || sub.len() > l.len() {
        return None;
    }
    let n = sub.len();
    let hit = |i: usize| (0..n).all(|j| l[i + j] == sub[j]);
    if first {
        (0..=l.len() - n).find(|&i| hit(i))
    } else {
        (0..=l.len() - n).rev().find(|&i| hit(i))
    }
}

/// `Python's seq[a:b]` with its clamping (`b` may be negative).
fn slice(seq: &[Expr], start: usize, stop: Option<isize>) -> Vec<Expr> {
    let len = seq.len() as isize;
    let stop = match stop {
        None => len,
        Some(s) if s < 0 => (s + len).max(0),
        Some(s) => s.min(len),
    } as usize;
    if start >= stop {
        vec![]
    } else {
        seq[start..stop].to_vec()
    }
}

/// The end of `coeff` when both the expression and `x` are
/// noncommutative: `co` holds each matching term's commutative remainder
/// and noncommutative factors, `nx` the noncommutative factors of `x`.
fn nc_coeff(
    ctx: &Ctx<'_>,
    co: &[(Vec<Expr>, Vec<Expr>)],
    nx: &[Expr],
    right: bool,
) -> Result<Expr> {
    let c = ctx.core;
    let mul = |xs: Vec<Expr>| c.mul(xs);
    let Some((_, nc0)) = co.first() else {
        return Ok(c.integer(0));
    };
    if co.iter().all(|(_, n)| n == nc0)
        && let Some(ii) = find(nc0, nx, right)
    {
        if !right {
            let mut parts = vec![];
            for (r, _) in co {
                parts.push(mul(r.clone())?);
            }
            return Ok(c.mul([c.add(parts)?, mul(nc0[..ii].to_vec())?])?);
        }
        return Ok(mul(slice(nc0, ii + nx.len(), None))?);
    }
    let mut beg = nc0.clone();
    for (_, n) in &co[1..] {
        beg = incommon(&beg, n);
    }
    if !beg.is_empty()
        && let Some(ii) = find(&beg, nx, right)
    {
        if !right {
            let mut gcdc = co[0].0.clone();
            for (r, _) in &co[1..] {
                gcdc.retain(|g| r.contains(g));
                if gcdc.is_empty() {
                    break;
                }
            }
            return Ok(mul(gcdc
                .into_iter()
                .chain(beg[..ii].iter().cloned())
                .collect())?);
        }
        let m = ii + nx.len();
        let mut parts = vec![];
        for (r, n) in co {
            parts.push(mul(r.iter().cloned().chain(slice(n, m, None)).collect())?);
        }
        return Ok(c.add(parts)?);
    }
    let rev = |v: &[Expr]| v.iter().rev().cloned().collect::<Vec<_>>();
    let mut end = rev(nc0);
    for (_, n) in &co[1..] {
        end = incommon(&end, &rev(n));
    }
    end.reverse();
    if !end.is_empty()
        && let Some(ii) = find(&end, nx, right)
    {
        if !right {
            // `n[:-len(end) + ii]`
            let stop = ii as isize - end.len() as isize;
            let mut parts = vec![];
            for (r, n) in co {
                parts.push(mul(r
                    .iter()
                    .cloned()
                    .chain(slice(n, 0, Some(stop)))
                    .collect())?);
            }
            return Ok(c.add(parts)?);
        }
        return Ok(mul(slice(&end, ii + nx.len(), None))?);
    }
    // A single match.
    let mut hit = None;
    for (r, n) in co {
        if let Some(ii) = find(n, nx, right) {
            if hit.is_some() {
                return Ok(c.integer(0));
            }
            hit = Some((ii, r, n));
        }
    }
    if let Some((ii, r, n)) = hit {
        if !right {
            return Ok(mul(r
                .iter()
                .cloned()
                .chain(n[..ii].iter().cloned())
                .collect())?);
        }
        return Ok(mul(slice(n, ii + nx.len(), None))?);
    }
    Ok(c.integer(0))
}
