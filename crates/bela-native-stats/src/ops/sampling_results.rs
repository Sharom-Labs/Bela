//! Aggregation of already-drawn samples; no backend or RNG execution.
use crate::object::{attr, base, dict};
use crate::op::pos;
use crate::raw_ops::{binary, true_divide};
use crate::{Args, Arith, Ctx, Op, Result, Ty, Value};

fn finish(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let kind = c.string(&a.value(0), "kind")?;
    let samples = c.host.tuple_items(&a.value(1))?;
    let limit = a.value(2);
    if kind == "density" {
        let mut result = if c.host.exports_containers() {
            c.host.dictionary(vec![])?
        } else {
            Value::Shared(dict::new(dict::Flavor::Dict).object())
        };
        for sample in samples {
            let existing = if let Some(state) = dict::of(&result) {
                let value = dict::get(c, &state, &sample, Value::NotImplemented)?;
                (!matches!(value, Value::NotImplemented)).then_some(value)
            } else {
                c.host.mapping_get(&result, &sample)?.ok_or_else(|| {
                    bela_core::Error::Unsupported("sampling density mapping lookup".into())
                })?
            };
            let count = match existing {
                Some(value) => binary(c, Arith::Add, &value, &Value::int(1))?,
                None => Value::int(1),
            };
            if let Some(state) = dict::of(&result) {
                dict::set_item(c, &state, sample, count)?;
            } else {
                c.host
                    .set_item_object(c, &mut result, &sample, count)?;
            }
        }
        return Ok(result);
    }
    let total = match kind.as_str() {
        "probability" => {
            let mut count = 0u64;
            for sample in samples {
                if c.host.truthy(&sample)? {
                    count += 1;
                }
            }
            base::call_global(
                c,
                "sympy.core",
                "S",
                vec![Value::int_u64(count)],
                vec![],
                |c, args| Ok(Value::Expr(c.sympify_expr(&args[0])?)),
            )?
        }
        "expectation" => base::call_global(c, "sympy.core", "Add", samples, vec![], |c, args| {
            c.host.add(c.core, args)
        })?,
        _ => return Err(bela_core::Error::InvalidArgument(format!("no sampling result {kind}")).into()),
    };
    let result = true_divide(c, &total, &limit)?;
    if c.host.strict_bool(&a.value(3), "evalf")? {
        attr::call(c, &result, "evalf", vec![])
    } else {
        Ok(result)
    }
}
pub static SAMPLING_RESULT: Op = Op::function(
    "_st1_sampling_result",
    "sympy_bela._runtime._st1_sampling_result",
    &[
        pos("kind", Ty::Str),
        pos("samples", Ty::Any),
        pos("numsamples", Ty::Any),
        pos("evalf", Ty::Any),
    ],
    Ty::Any,
    finish,
)
.borrow_objects();
crate::register_ops! { SAMPLING_RESULT }
