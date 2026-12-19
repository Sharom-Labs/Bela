//! Shared-table operations of `sympy.polys.polytools` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;

/// `LM(f, order=None)`
pub static POLY_LM: Op = Op::method(
    "Poly.LM",
    "sympy.polys.polytools.Poly.LM",
    "Poly",
    &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    poly_lm,
)
.borrow_objects();

fn poly_lm(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    selected(c, a, false, false)
}

/// `LT(f, order=None)`
pub static POLY_LT: Op = Op::method(
    "Poly.LT",
    "sympy.polys.polytools.Poly.LT",
    "Poly",
    &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    poly_lt,
)
.borrow_objects();

fn poly_lt(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    selected(c, a, true, false)
}

/// `EM(f, order=None)`
pub static POLY_EM: Op = Op::method(
    "Poly.EM",
    "sympy.polys.polytools.Poly.EM",
    "Poly",
    &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    poly_em,
)
.borrow_objects();

fn poly_em(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    selected(c, a, false, true)
}

/// `ET(f, order=None)`
pub static POLY_ET: Op = Op::method(
    "Poly.ET",
    "sympy.polys.polytools.Poly.ET",
    "Poly",
    &[pos("f", Ty::Any), opt("order", Ty::Any, Lit::None)],
    Ty::Any,
    poly_et,
)
.borrow_objects();

fn poly_et(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    selected(c, a, true, true)
}

fn monomial_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.polys.polytools",
        "Monomial",
        Value::ClassIdentity(super::monomial_object9::CLASS.identity()),
    )
}
fn selected(c: &Ctx<'_>, a: &Args, term: bool, last: bool) -> Result<Value> {
    // Source resolves Monomial before monoms(), but after unpacking terms().
    let early_class = if term { None } else { Some(monomial_class(c)?) };
    let sequence = attr::call(
        c,
        &a.value(0),
        if term { "terms" } else { "monoms" },
        vec![a.value(1)],
    )?;
    let item = slot::get_item(c, &sequence, &Value::int(if last { -1 } else { 0 }))?;
    let (monom, coefficient) = if term {
        let pair = unpack_pair(c, &item)?;
        (pair[0].clone(), Some(pair[1].clone()))
    } else {
        (item, None)
    };
    let class = match early_class {
        Some(class) => class,
        None => monomial_class(c)?,
    };
    let gens = attr::get(c, &a.value(0), "gens")?;
    let result = base::construct(c, &class, vec![monom, gens], vec![])?;
    Ok(match coefficient {
        Some(coefficient) => Value::Tuple(vec![result, coefficient]),
        None => result,
    })
}
fn unpack_pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if let Some(items) = c.host.exact_unpack_items(value)? {
        return if items.len() == 2 {
            Ok(items)
        } else {
            Err(Error::Unpack {
                expected: 2,
                got: items.len(),
            }
            .into())
        };
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut items = vec![];
    for _ in 0..3 {
        match c.host.next_object(&iterator)? {
            Some(item) => items.push(item),
            None => break,
        }
    }
    match items.len() {
        2 => Ok(items),
        3 => Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into()),
        n => Err(Error::Unpack {
            expected: 2,
            got: n,
        }
        .into()),
    }
}

crate::register_ops! {
    POLY_LM,
    POLY_LT,
    POLY_EM,
    POLY_ET,
}
