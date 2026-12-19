//! Shared-table operations of `sympy.polys.rings` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `imul_num(p, c)`
pub static POLYELEMENT_IMUL_NUM: Op = Op::method(
    "PolyElement.imul_num",
    "sympy.polys.rings.PolyElement.imul_num",
    "PolyElement",
    &[pos("p", Ty::Any), pos("c", Ty::Any)],
    Ty::Any,
    polyelement_imul_num,
)
.borrow_objects();

fn polyelement_imul_num(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let p = super::sparse_add22::owner(c, a.value(0))?;
    let coefficient = a.value(1);
    let ring = attr::get(c, &p, "ring")?;
    if slot::contains(c, &attr::get(c, &ring, "_gens_set")?, &p)? {
        return crate::raw_ops::binary(c, crate::Arith::Mul, &p, &coefficient);
    }
    if !c.truthy(&coefficient)? {
        attr::call(c, &p, "clear", vec![])?;
        return Ok(Value::None);
    }
    let iterator = iter::of(c, &p)?;
    while let Some(key) = c.host.next_object(&iterator)? {
        let value = slot::get_item(c, &p, &key)?;
        let value = if let Some(value) = c.host.inplace_operator("*", &value, &coefficient)? {
            value
        } else {
            crate::raw_ops::binary(c, crate::Arith::Mul, &value, &coefficient)?
        };
        slot::set_item(c, &p, key, value)?;
    }
    Ok(p)
}

crate::register_ops! {
    POLYELEMENT_IMUL_NUM,
}
