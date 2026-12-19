//! `TensAdd`: sums of tensor expressions with the same free indices.
#[allow(unused_imports)]
use crate::prelude::*;

use super::expr::{coeff, get_free_indices, nocoeff, rank};
use super::{T, is, is_tens_expr, raw, value_error};
use crate::error::Result;
use crate::expr::{Context, Expr, Node};

/// Python's truth value of an argument (`if x`): numbers when nonzero.
fn truthy(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => !n.is_zero(),
        Node::Special(crate::expr::Special::False) => false,
        _ => true,
    }
}

/// `TensAdd(*args)`: flattened, terms with a zero coefficient dropped, in
/// `default_sort_key` order.
pub fn new(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    let mut flat = vec![];
    for a in args.into_iter().filter(truthy) {
        if matches!(a.node(), Node::Add(_)) {
            flat.extend(crate::order::sympy_args(&a));
        } else if is(&a, T::TensAdd) {
            flat.extend(a.args().iter().cloned());
        } else {
            flat.push(a);
        }
    }
    let mut kept = vec![];
    for a in flat {
        if is_tens_expr(&a) && coeff(&a)?.is_zero() {
            continue;
        }
        kept.push(a);
    }
    kept.sort_by_cached_key(crate::order::sort_key);
    match kept.len() {
        0 => Ok(ctx.zero()),
        1 => Ok(kept.remove(0)),
        _ => Ok(raw(ctx, T::TensAdd, kept)),
    }
}

/// `TensAdd(...).doit(deep)` of a sum just made, which may have become a
/// single term.
pub fn doit_any(e: &Expr, deep: bool) -> Result<Expr> {
    super::expr::doit_with(e, deep)
}

/// The free indices of a term, as a set.
fn free_set(e: &Expr) -> Result<Vec<Expr>> {
    let mut v: Vec<Expr> = vec![];
    if is_tens_expr(e) {
        for i in get_free_indices(e)? {
            if !v.contains(&i) {
                v.push(i);
            }
        }
    }
    Ok(v)
}

fn same_set(a: &[Expr], b: &[Expr]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// `TensAdd.doit(deep)`.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    let ctx = e.context();
    let mut args: Vec<Expr> = if deep {
        e.args()
            .iter()
            .map(super::expr::doit_any)
            .collect::<Result<_>>()?
    } else {
        e.args().to_vec()
    };
    args.retain(|a| !a.is_zero());
    match args.len() {
        0 => return Ok(ctx.zero()),
        1 => return Ok(args.remove(0)),
        _ => {}
    }
    let first = free_set(&args[0])?;
    for a in &args[1..] {
        if !same_set(&free_set(a)?, &first) {
            return Err(value_error("all tensors must have the same indices"));
        }
    }
    let args = collect_terms(&ctx, &args)?;
    match args.len() {
        0 => Ok(ctx.zero()),
        1 => Ok(args.into_iter().next().unwrap()),
        _ => new(&ctx, args),
    }
}

/// `TensAdd._tensAdd_collect_terms(args)`: terms differing in their
/// coefficients collected.
fn collect_terms(ctx: &Context, args: &[Expr]) -> Result<Vec<Expr>> {
    let mut terms: Vec<(Expr, Vec<Expr>)> = vec![];
    let mut scalars = ctx.zero();
    let free = free_set(&args[0])?;
    for a in args {
        if !is_tens_expr(a) {
            if !free.is_empty() {
                return Err(value_error("wrong valence"));
            }
            scalars = ctx.add([scalars, a.clone()])?;
            continue;
        }
        if !same_set(&free, &free_set(a)?) {
            return Err(value_error("wrong valence"));
        }
        let k = nocoeff(a)?;
        let c = coeff(a)?;
        match terms.iter_mut().find(|(t, _)| *t == k) {
            Some((_, v)) => v.push(c),
            None => terms.push((k, vec![c])),
        }
    }
    let mut out = vec![];
    for (t, cs) in terms {
        let c = ctx.add(cs)?;
        if c.is_zero() {
            continue;
        }
        let m = super::mul::new(ctx, vec![c, t])?;
        out.push(super::mul::doit_any(&m, false)?);
    }
    if matches!(scalars.node(), Node::Add(_)) {
        let mut v = crate::order::sympy_args(&scalars);
        v.extend(out);
        return Ok(v);
    }
    if !scalars.is_zero() {
        out.insert(0, scalars);
    }
    Ok(out)
}

/// `TensAdd.substitute_indices(*index_tuples)`.
pub fn substitute_indices(e: &Expr, tuples: &[(Expr, Expr)]) -> Result<Expr> {
    let ctx = e.context();
    let args = e
        .args()
        .iter()
        .map(|a| {
            if is_tens_expr(a) {
                super::canon::substitute_indices(a, tuples)
            } else {
                Ok(a.clone())
            }
        })
        .collect::<Result<Vec<_>>>()?;
    doit_any(&new(&ctx, args)?, false)
}

/// `tensadd.equals(other)`.
pub fn equals(e: &Expr, other: &Expr) -> Result<bool> {
    if is(other, T::TensMul) && coeff(other)?.is_zero() {
        return all_zero_coeff(e.args());
    }
    if is_tens_expr(other) && rank(e)? != rank(other)? {
        return Ok(false);
    }
    if is(other, T::TensAdd) {
        return Ok(same_set(e.args(), other.args()));
    }
    let t = super::expr::sub(e, other)?;
    if !is_tens_expr(&t) {
        return Ok(t.is_zero());
    }
    if is(&t, T::TensMul) {
        return Ok(coeff(&t)?.is_zero());
    }
    all_zero_coeff(t.args())
}

fn all_zero_coeff(args: &[Expr]) -> Result<bool> {
    for a in args {
        if !is_tens_expr(a) || !coeff(a)?.is_zero() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `TensAdd._eval_partial_derivative(s)`.
pub fn eval_partial_derivative(e: &Expr, s: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut out = vec![];
    for a in e.args() {
        if is_tens_expr(a) {
            out.push(super::partial::eval_partial(a, s)?);
        } else if ctx.diff_wrt(s)? {
            out.push(ctx.diff1(a, s)?);
        }
    }
    doit_any(&new(&ctx, out)?, false)
}
