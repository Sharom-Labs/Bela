//! Function parameter-count policy; actual inspect objects stay with the host.
use crate::object::{iter, slot};
use crate::op::{Ty, pos};
use crate::{Ctx, Op, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;

crate::register_ops! { EVAL_ARITY_COUNTS, }

/// Read metadata lazily: variadic parameters stop the walk before later fields.
/// The readers let typed adapters retain their own primitive/error codecs.
pub fn eval_arity_counts<P, E>(
    parameters: impl IntoIterator<Item = std::result::Result<P, E>>,
    mut kind: impl FnMut(&P) -> std::result::Result<i64, E>,
    mut required: impl FnMut(&P) -> std::result::Result<bool, E>,
) -> std::result::Result<Option<Vec<usize>>, E> {
    let (mut minimum, mut maximum) = (0, 0);
    for parameter in parameters {
        let parameter = parameter?;
        // inspect.Parameter kinds: positional-only, positional-or-keyword, *args.
        match kind(&parameter)? {
            0 | 1 => {
                maximum += 1;
                if required(&parameter)? {
                    minimum += 1;
                }
            }
            2 => return Ok(None),
            _ => {}
        }
    }
    Ok(Some((minimum..=maximum).collect()))
}

pub static EVAL_ARITY_COUNTS: Op = Op::function(
    "core._eval_arity_counts",
    "sympy_bela._runtime.c1.core.function.eval_arity_counts",
    &[pos("parameters", Ty::Any)],
    Ty::Any,
    |c, a| parameter_counts(c, &a.value(0)),
)
.borrow_objects();

/// Explicit `(kind, required)` input data, not replacement inspect objects.
fn parameter_counts(c: &Ctx<'_>, parameters: &Value) -> Result<Value> {
    let iterator = iter::of(c, parameters)?;
    let parameters = std::iter::from_fn(|| c.host.next_object(&iterator).transpose());
    let counts = eval_arity_counts(
        parameters,
        |parameter| {
            let kind = slot::get_item(c, parameter, &Value::int(0))?;
            c.host
                .index_integer(&kind)?
                .to_big()
                .to_i64()
                .ok_or_else(|| {
                    Error::Overflow("Python int too large to convert to C long".into()).into()
                })
        },
        |parameter| c.truthy(&slot::get_item(c, parameter, &Value::int(1))?),
    )?;
    Ok(match counts {
        None => Value::None,
        Some(counts) => Value::Tuple(
            counts
                .into_iter()
                .map(|n| Value::int_u64(n as u64))
                .collect(),
        ),
    })
}
