//! Lazily yield the leading quasi-creator positions through live Source protocols.
use crate::object::{attr, base, generator, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.secondquant";
fn creators(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    positions(a, false)
}

pub fn positions(a: &Args, reverse: bool) -> Result<Value> {
    let mut initialized = false;
    Ok(generator::generator(
        vec![a.value(0), Value::None, Value::None],
        move |c, locals| {
            if !initialized {
                let args = attr::get(c, &locals[0], "args")?;
                let first = slot::get_item(c, &args, &Value::int(0))?;
                let ops = attr::get(c, &first, "args")?;
                // LOAD_GLOBAL range precedes evaluating len(ops).
                let range = base::global_value(c, HOME, "range", Value::Builtin("_no_range81"))?;
                let len = base::global_value(c, HOME, "len", Value::Builtin("_no_len81"))?;
                let count = if matches!(len, Value::Builtin("_no_len81")) {
                    Value::int(slot::len(c, &ops)? as i64)
                } else {
                    base::construct(c, &len, vec![ops.clone()], vec![])?
                };
                let range_args = if reverse {
                    let start =
                        crate::raw_ops::binary(c, crate::Arith::Sub, &count, &Value::int(1))?;
                    vec![start, Value::int(-1), Value::int(-1)]
                } else {
                    vec![Value::int(0), count]
                };
                let iterator = if matches!(range, Value::Builtin("_no_range81")) {
                    let mut next = c.index(&range_args[0], "range start")?;
                    let end = c.index(&range_args[1], "range stop")?;
                    let step = if reverse { -1 } else { 1 };
                    generator::builtin(
                        "range_iterator",
                        Box::new(move || {
                            if (step > 0 && next >= end) || (step < 0 && next <= end) {
                                return Ok(None);
                            }
                            let i = next;
                            next += step;
                            Ok(Some(Value::int(i)))
                        }),
                    )
                } else {
                    let values = base::construct(c, &range, range_args, vec![])?;
                    iter::of(c, &values)?
                };
                locals[1] = ops;
                locals[2] = iterator;
                initialized = true;
            }
            let Some(i) = crate::with_iter_host(c.host, || c.host.next_item(&locals[2]))? else {
                return Ok(None);
            };
            let operator = slot::get_item(c, &locals[1], &i)?;
            let flag = if reverse {
                "is_q_annihilator"
            } else {
                "is_q_creator"
            };
            if c.truthy(&attr::get(c, &operator, flag)?)? {
                Ok(Some(i))
            } else {
                Ok(None)
            }
        },
    ))
}
pub static NO_ITER_Q_CREATORS: Op = Op::method(
    "NO.iter_q_creators",
    "sympy.physics.secondquant.NO.iter_q_creators",
    "NO",
    &[pos("self", Ty::Any)],
    Ty::Any,
    creators,
)
.borrow_objects();
crate::register_ops! { NO_ITER_Q_CREATORS }
