//! Live helper calls and Source's sequence-index protocols.
use crate::object::{attr, base, compare, copy, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;
const HOME: &str = "sympy.physics.quantum.qasm";
fn index(c: &Ctx<'_>, labels: &Value, target: Value) -> Result<Value> {
    if !c.host.exports_containers() {
        match labels {
            Value::List(_) => {
                return attr::call(
                    c,
                    &copy::adopt_snapshot(c, labels.clone())?,
                    "index",
                    vec![target],
                );
            }
            Value::Tuple(items) => {
                for (i, item) in items.iter().enumerate() {
                    if compare::equal(c, item, &target)? {
                        return Ok(Value::int(i as i64));
                    }
                }
                return Err(Error::InvalidArgument("tuple.index(x): x not in tuple".into()).into());
            }
            Value::Str(text) => {
                let Value::Str(needle) = target else {
                    let prefix = if c.host.cpython_minor() < 13 {
                        ""
                    } else {
                        "index() argument 1 "
                    };
                    return Err(Error::Type(format!(
                        "{prefix}must be str, not {}",
                        c.host.type_name(&target)
                    ))
                    .into());
                };
                return text
                    .find(needle.as_ref())
                    .map(|byte| Value::int(text[..byte].chars().count() as i64))
                    .ok_or_else(|| Error::InvalidArgument("substring not found".into()).into());
            }
            _ => {}
        }
    }
    attr::call(c, labels, "index", vec![target])
}
fn get(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let labels = a.value(1);
    let len = base::global_value(c, HOME, "len", Value::Builtin("_qasm_len79"))?;
    let nq = if matches!(len, Value::Builtin("_qasm_len79")) {
        Value::int(slot::len(c, &labels)? as i64)
    } else {
        base::construct(c, &len, vec![labels.clone()], vec![])?
    };
    let flip = base::global_value(c, HOME, "flip_index", Value::Builtin("_qasm_flip79"))?;
    let i = index(c, &labels, a.value(0))?;
    if matches!(flip, Value::Builtin("_qasm_flip79")) {
        let op = &super::qasm_flip79::FLIP_INDEX;
        return op.run(
            c,
            &crate::bind(op, vec![i, nq], Vec::<(String, Value)>::new())?,
        );
    }
    base::construct(c, &flip, vec![i, nq], vec![])
}
pub static GET_INDEX: Op = Op::function(
    "get_index",
    "sympy.physics.quantum.qasm.get_index",
    &[pos("target", Ty::Any), pos("labels", Ty::Any)],
    Ty::Any,
    get,
)
.borrow_objects();
crate::register_ops! { GET_INDEX }
