//! Shared-table operations of `sympy.polys.matrices.sdm` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, copy, dict, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `unop_dict(A, f)`
pub static UNOP_DICT: Op = Op::function(
    "unop_dict",
    "sympy.polys.matrices.sdm.unop_dict",
    &[pos("A", Ty::Any), pos("f", Ty::Any)],
    Ty::Any,
    unop_dict,
)
.borrow_objects();

fn unop_dict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let input = copy::adopt_snapshot(c, a.value(0))?;
    let output = Value::Shared(dict::new(dict::Flavor::Dict).object());
    let rows = iter::of(c, &attr::call(c, &input, "items", vec![])?)?;
    // Source locals i, Ai, Bi, j, Aij, Bij stay bound between iterations.
    let mut bindings = [
        Value::None,
        Value::None,
        Value::None,
        Value::None,
        Value::None,
        Value::None,
    ];
    while let Some(row) = c.host.next_object(&rows)? {
        let [index, values] = super::ddm_object10::unpack_shape(c, &row)?;
        drop(row);
        bindings[0] = index;
        bindings[1] = values;
        bindings[2] = Value::Shared(dict::new(dict::Flavor::Dict).object());
        let entries = iter::of(c, &attr::call(c, &bindings[1], "items", vec![])?)?;
        while let Some(entry) = c.host.next_object(&entries)? {
            let [column, value] = super::ddm_object10::unpack_shape(c, &entry)?;
            drop(entry);
            bindings[3] = column;
            bindings[4] = value;
            bindings[5] = if c.host.exports_containers() {
                c.host.call_object(&a.value(1), vec![bindings[4].clone()])?
            } else {
                c.call_value(&a.value(1), vec![bindings[4].clone()])?
            };
            if c.truthy(&bindings[5])? {
                slot::set_item(c, &bindings[2], bindings[3].clone(), bindings[5].clone())?;
            }
        }
        if c.truthy(&bindings[2])? {
            slot::set_item(c, &output, bindings[0].clone(), bindings[2].clone())?;
        }
    }
    Ok(output)
}

crate::register_ops! {
    UNOP_DICT,
}
