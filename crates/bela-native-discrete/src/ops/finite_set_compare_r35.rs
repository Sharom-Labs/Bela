//! FiniteSet's comparison is two live hashes, not Basic's structural order.
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};

pub static COMPARE: Op = Op::method(
    "FiniteSet.compare",
    "sympy.sets.sets.FiniteSet.compare",
    "FiniteSet",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    compare,
)
.borrow_objects();
crate::register_ops! { COMPARE }

fn hash(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.exports_containers() {
        let function = c
            .host
            .module_value("sympy.sets.sets", "hash", Value::Builtin("hash"))?;
        return c.host.call_kw_preserving(&function, vec![value], vec![]);
    }
    Ok(Value::int(c.host.hash_value(&value)?))
}
fn compare(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = hash(c, a.value(0))?;
    let right = hash(c, a.value(1))?;
    crate::raw_ops::binary(c, Arith::Sub, &left, &right)
}
