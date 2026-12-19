//! Source traversal over a mutable table, retaining live recursive overrides.
use crate::object::{attr, compare, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

pub static REPRESENTATIVE: Op = Op::method(
    "CosetTable.coset_representative",
    "sympy.combinatorics.coset_table.CosetTable.coset_representative",
    "CosetTable",
    &[pos("self", Ty::Any), pos("coset", Ty::Any)],
    Ty::Any,
    representative,
)
.borrow_objects();
crate::register_ops! { REPRESENTATIVE, }
fn binary(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    c.host
        .binary_object(op, left, right)?
        .ok_or_else(|| Error::NotImplemented("runtime coset traversal arithmetic".into()).into())
}
fn representative(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let coset = a.value(1);
    let iterator = c.host.iterator(&attr::get(c, &this, "A")?)?;
    while let Some(x) = c.host.next_item(&iterator)? {
        // Even coset zero reads this entry first. Each table/dictionary lookup
        // is live, rather than a snapshot or a cached normalized letter index.
        let row = slot::get_item(c, &attr::get(c, &this, "table")?, &coset)?;
        let column = slot::get_item(c, &attr::get(c, &this, "A_dict")?, &x)?;
        let gamma = slot::get_item(c, &row, &column)?;
        drop(row);
        drop(column);
        if c.truthy(&compare::rich_equal(c, &coset, &Value::int(0))?)? {
            return attr::get(c, &attr::get(c, &this, "fp_group")?, "identity");
        }
        if c.truthy(&c.host.rich_compare("<", &gamma, &coset)?)? {
            let prefix = attr::call(c, &this, "coset_representative", vec![gamma])?;
            let inverse = binary(c, "**", &x, &Value::int(-1))?;
            return binary(c, "*", &prefix, &inverse);
        }
    }
    Ok(Value::None)
}
