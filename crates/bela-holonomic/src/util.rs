//! Expression helpers of the holonomic algorithms.
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_core::{Expr, Node, Number};

use crate::{Result, ctx};

pub fn int(v: i64) -> Expr {
    ctx().integer(v)
}

pub fn add(a: &Expr, b: &Expr) -> Result<Expr> {
    Ok(ctx().add([a.clone(), b.clone()])?)
}

pub fn sub(a: &Expr, b: &Expr) -> Result<Expr> {
    Ok(ctx().sub(a, b)?)
}

pub fn mul(a: &Expr, b: &Expr) -> Result<Expr> {
    Ok(ctx().mul([a.clone(), b.clone()])?)
}

pub fn div(a: &Expr, b: &Expr) -> Result<Expr> {
    Ok(ctx().div(a, b)?)
}

pub fn pow(a: &Expr, b: &Expr) -> Result<Expr> {
    Ok(ctx().pow(a, b)?)
}

/// `factorial(n)` of a machine integer.
pub fn factorial(n: usize) -> Expr {
    let mut f = num_bigint::BigInt::from(1);
    for i in 2..=n {
        f *= i;
    }
    ctx().integer(bela_core::Integer::from(f))
}

/// The machine integer of an `Integer` expression.
pub fn as_i64(e: &Expr) -> Option<i64> {
    match e.node() {
        Node::Number(Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `e.is_Integer`.
pub fn is_integer_atom(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(Number::Integer(_)))
}

/// `e.is_Number`.
pub fn is_number_atom(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(_))
}

/// `nan`.
pub fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(bela_core::Special::NaN))
}

/// `roots(e, x, filter=filter)`: the roots and their multiplicities, in
/// SymPy's insertion order.
pub fn roots(e: &Expr, x: &Expr, filter: Option<&str>) -> Result<Vec<(Expr, usize)>> {
    Ok(ctx().roots(e, std::slice::from_ref(x), filter, false)?)
}

/// `e.is_<fact>` (`None` when unknown), raising what a user class's
/// assumption handler raised.
pub fn fact(e: &Expr, f: bela_core::assume::Fact) -> Result<Option<bool>> {
    let r = bela_core::assume::ask(e, f);
    match bela_core::take_pending_error() {
        Some(err) => Err(err.into()),
        None => Ok(r),
    }
}
