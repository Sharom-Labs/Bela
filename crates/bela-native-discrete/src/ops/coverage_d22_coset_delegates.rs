//! Compatibility-dialect delegates over the existing Rust coset algorithms.
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

pub static SCAN_FILL: Op = Op::method(
    "CosetTable.scan_and_fill",
    "sympy.combinatorics.coset_table.CosetTable.scan_and_fill",
    "CosetTable",
    &[
        pos("self", Ty::Any),
        pos("alpha", Ty::Any),
        pos("word", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        attr::call_kw(
            c,
            &a.value(0),
            "scan",
            vec![a.value(1), a.value(2)],
            vec![("fill".into(), Value::Bool(true))],
        )?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static MODIFIED_ENUM: Op = Op::function(
    "modified_coset_enumeration_r",
    "sympy.combinatorics.coset_table.modified_coset_enumeration_r",
    &[
        pos("fp_grp", Ty::Any),
        pos("Y", Ty::Any),
        opt("max_cosets", Ty::Any, Lit::None),
        opt("draft", Ty::Any, Lit::None),
        opt("incomplete", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    enumeration,
)
.borrow_objects();
fn enumeration(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let target = c.host.module_value(
        "sympy.combinatorics.coset_table",
        "coset_enumeration_r",
        Value::Builtin("coset_enumeration_r"),
    )?;
    base::construct(
        c,
        &target,
        vec![a.value(0), a.value(1)],
        vec![
            ("max_cosets".into(), a.value(2)),
            ("draft".into(), a.value(3)),
            ("incomplete".into(), a.value(4)),
            ("modified".into(), Value::Bool(true)),
        ],
    )
}
crate::register_ops! { SCAN_FILL, MODIFIED_ENUM, }
