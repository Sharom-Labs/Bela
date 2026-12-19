//! Shared-table operations of `sympy.polys.galoistools` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{base, iter};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `gf_trunc(f, p)`
pub static GF_TRUNC: Op = Op::function(
    "gf_trunc",
    "sympy.polys.galoistools.gf_trunc",
    &[pos("f", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    gf_trunc,
)
.borrow_objects();

fn gf_trunc(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let strip = base::global_value(
        c,
        "sympy.polys.galoistools",
        "gf_strip",
        Value::Builtin("gf_strip"),
    )?;
    let iterator = iter::of(c, &a.value(0))?;
    let mut residues = vec![];
    while let Some(coefficient) = c.host.next_object(&iterator)? {
        residues.push(crate::raw_ops::remainder(c, &coefficient, &a.value(1))?);
    }
    let residues = Value::List(residues);
    base::construct(c, &strip, vec![residues], vec![])
}

/// `gf_from_int_poly(f, p)`
pub static GF_FROM_INT_POLY: Op = Op::function(
    "gf_from_int_poly",
    "sympy.polys.galoistools.gf_from_int_poly",
    &[pos("f", Ty::Any), pos("p", Ty::Any)],
    Ty::Any,
    gf_from_int_poly,
)
.borrow_objects();

fn gf_from_int_poly(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.polys.galoistools",
        "gf_trunc",
        Value::Builtin("gf_trunc"),
    )?;
    base::construct(c, &function, vec![a.value(0), a.value(1)], vec![])
}

crate::register_ops! {
    GF_TRUNC,
    GF_FROM_INT_POLY,
}
