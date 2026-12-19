//! The source modified-representative wrapper over the shared coset owner.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
pub static MODIFIED_REP: Op = Op::method(
    "CosetTable.modified_rep",
    "sympy.combinatorics.coset_table.CosetTable.modified_rep",
    "CosetTable",
    &[pos("self", Ty::Any), pos("k", Ty::Any)],
    Ty::Any,
    modified_rep,
)
.borrow_objects();
crate::register_ops! { MODIFIED_REP, }
fn modified_rep(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let native = if c.host.exports_containers() {
        false
    } else {
        c.host.shared_object(&this)?.is_some_and(|object| {
            object
                .typed::<bela_combinatorics::coset_table::CosetTable>()
                .is_some()
        })
    };
    if native {
        let op = &crate::ops::combinatorics::coset::COSET_REP;
        op.run(
            c,
            &crate::bind(
                op,
                vec![this, a.value(1)],
                [("modified", Value::Bool(true))],
            )?,
        )?;
    } else {
        attr::call_kw(
            c,
            &this,
            "rep",
            vec![a.value(1)],
            vec![("modified".into(), Value::Bool(true))],
        )?;
    }
    // No return in the source, even if an override returns a useful value.
    Ok(Value::None)
}
