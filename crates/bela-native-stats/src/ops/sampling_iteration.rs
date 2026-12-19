//! Sampling progress and condition/fallback policy. Backend draws, array
//! indexing, shapes and RNG objects belong to the runtime adapter.
use crate::object::attr;
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};

fn method(c: &Ctx<'_>, receiver: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    let function = attr::get(c, receiver, name)?;
    c.host.call_kw_preserving(&function, args, vec![])
}
fn expanded(c: &Ctx<'_>, function: &Value, args: &Value) -> Result<Value> {
    c.host
        .call_kw_preserving(function, c.host.tuple_items(args)?, vec![])
}
fn recoverable(c: &Ctx<'_>, receiver: &Value, error: &crate::NativeError) -> Result<bool> {
    // The source catches builtin exception types, not rebindable module aliases.
    let classes = c.host.borrow_attr(receiver, "_st1_recoverable")?;
    c.host.exception_matches(error, &classes)
}
fn substitute(c: &Ctx<'_>, receiver: &Value, target: &Value, args: &Value) -> Result<Value> {
    let substitutions = method(c, receiver, "_st1_substitutions", vec![args.clone()])?;
    method(c, target, "subs", vec![substitutions])
}
fn satisfies(c: &Ctx<'_>, receiver: &Value, args: &Value) -> Result<bool> {
    let condition = c.host.borrow_attr(receiver, "_st1_condition")?;
    let given = c.host.borrow_attr(receiver, "_st1_given_fn")?;
    if c.host.same_object(&condition, &Value::None) || c.host.same_object(&given, &Value::None) {
        return Ok(true);
    }
    let result = match expanded(c, &given, args) {
        Ok(result) => result,
        Err(error) => {
            if !recoverable(c, receiver, &error)? {
                return Err(error);
            }
            substitute(c, receiver, &condition, args)?
        }
    };
    // The source uses !=, not a type check or the inverse of ==. Preserve
    // independent __ne__ hooks, short circuiting and truth-conversion order.
    if c.host
        .truthy(&c.host.rich_compare("!=", &result, &Value::Bool(true))?)?
        && c.host
            .truthy(&c.host.rich_compare("!=", &result, &Value::Bool(false))?)?
    {
        return Err(bela_core::Error::InvalidArgument(
            "Conditions must not contain free symbols".into(),
        )
        .into());
    }
    c.host.truthy(&result)
}
fn evaluate(c: &Ctx<'_>, receiver: &Value, args: &Value, finite: bool) -> Result<Value> {
    let function = c.host.borrow_attr(receiver, "_st1_func")?;
    match expanded(c, &function, args) {
        Ok(result) => Ok(result),
        Err(error) => {
            if !finite || !recoverable(c, receiver, &error)? {
                return Err(error);
            }
            let expression = c.host.borrow_attr(receiver, "_st1_expr")?;
            substitute(c, receiver, &expression, args)
        }
    }
}
fn below(c: &Ctx<'_>, count: usize, limit: &Value) -> Result<bool> {
    c.host.compare("<", &Value::int_u64(count as u64), limit)
}
fn count(c: &Ctx<'_>, receiver: &Value) -> Result<usize> {
    let value = c.host.borrow_attr(receiver, "_st1_count")?;
    usize::try_from(c.index_big(&value, "sample count")?)
        .map_err(|_| bela_core::Error::Overflow("sample count".into()).into())
}
fn yielded(c: &Ctx<'_>, receiver: &Value, count: usize, value: Value) -> Result<Value> {
    attr::set(
        c,
        receiver,
        "_st1_count",
        Value::int_u64((count + 1) as u64),
    )?;
    Ok(Value::Tuple(vec![Value::Bool(true), value]))
}
fn next(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let limit = c.host.borrow_attr(&receiver, "_st1_numsamples")?;
    if c.host.same_object(&limit, &Value::None) {
        let size = method(c, &receiver, "_st1_size", vec![Value::int(1)])?;
        loop {
            let batch = method(c, &receiver, "_st1_draw", vec![size.clone()])?;
            let args = method(
                c,
                &receiver,
                "_st1_args_at",
                vec![batch.clone(), Value::int(0)],
            )?;
            if satisfies(c, &receiver, &args)? {
                let value = evaluate(c, &receiver, &args, false)?;
                return yielded(c, &receiver, count(c, &receiver)?, value);
            }
        }
    }
    if !c.host.truthy(&attr::get(c, &receiver, "_st1_started")?)? {
        let size = method(c, &receiver, "_st1_size", vec![limit.clone()])?;
        let mut faulty = true;
        let mut batch = Value::None;
        while faulty {
            // Keep the previous batch alive until the replacement draw
            // succeeds, just as the source's assignment to `d` does.
            batch = method(c, &receiver, "_st1_draw", vec![size.clone()])?;
            faulty = false;
            let mut index = 0;
            while below(c, index, &limit)? && !faulty {
                let args = method(
                    c,
                    &receiver,
                    "_st1_args_at",
                    vec![batch.clone(), Value::int_u64(index as u64)],
                )?;
                if !satisfies(c, &receiver, &args)? {
                    faulty = true;
                }
                index += 1;
            }
        }
        attr::set(c, &receiver, "_st1_drawn", batch)?;
        attr::set(c, &receiver, "_st1_started", Value::Bool(true))?;
        attr::set(c, &receiver, "_st1_count", Value::int(0))?;
    }
    let index = count(c, &receiver)?;
    if !below(c, index, &limit)? {
        return Ok(Value::Tuple(vec![Value::Bool(false), Value::None]));
    }
    let batch = c.host.borrow_attr(&receiver, "_st1_drawn")?;
    let args = method(
        c,
        &receiver,
        "_st1_args_at",
        vec![batch, Value::int_u64(index as u64)],
    )?;
    let value = evaluate(c, &receiver, &args, true)?;
    yielded(c, &receiver, index, value)
}

pub static SAMPLE_NEXT: Op = Op::function(
    "_st1_sample_next",
    "sympy_bela._runtime._st1_sample_next",
    &[pos("iterator", Ty::Any)],
    Ty::Any,
    next,
)
.borrow_objects();
crate::register_ops! { SAMPLE_NEXT }
