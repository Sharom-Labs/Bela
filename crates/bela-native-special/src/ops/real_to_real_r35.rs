//! Real/imaginary splitting by the source's live expression protocols.
use crate::object::{attr, slot};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value};

const MODULE: &str = "sympy.functions.special.error_functions";
pub static SPLIT: Op = Op::function(
    "real_to_real_as_real_imag",
    "sympy.functions.special.error_functions.real_to_real_as_real_imag",
    &[
        pos("self", Ty::Any),
        opt("deep", Ty::Any, Lit::Bool(true)),
        varkw("hints"),
    ],
    Ty::Any,
    split,
)
.borrow_objects();
crate::register_ops! { SPLIT }

fn global(c: &Ctx<'_>, name: &str, native: Value) -> Result<Value> {
    match c.host.module_namespace_value(MODULE, name, native.clone()) {
        Ok(value) => Ok(value),
        Err(error)
            if c.host
                .exception_matches(&error, &Value::Class("builtins.NameError".into()))? =>
        {
            c.host.module_namespace_value("builtins", name, native)
        }
        Err(error) => Err(error),
    }
}
fn first(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    slot::get_item(c, &attr::get(c, receiver, "args")?, &Value::int(0))
}
fn expand(
    c: &Ctx<'_>,
    receiver: &Value,
    deep: Value,
    hints: Vec<(String, Value)>,
) -> Result<Value> {
    attr::call_kw(c, receiver, "expand", vec![deep], hints)
}
fn zero(c: &Ctx<'_>) -> Result<Value> {
    if !c.host.exports_containers() {
        return Ok(Value::Expr(c.core.zero()));
    }
    let singleton = global(c, "S", Value::None)?;
    attr::get(c, &singleton, "Zero")
}
fn imaginary(c: &Ctx<'_>) -> Result<Value> {
    global(c, "I", Value::Expr(c.core.imaginary_unit()))
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
fn call_at(c: &Ctx<'_>, receiver: &Value, x: &Value, y: &Value, sign: Arith) -> Result<Value> {
    // LOAD_METHOD/attribute selection precedes evaluation of its argument.
    let function = attr::get(c, receiver, "func")?;
    let imaginary = binary(c, Arith::Mul, &imaginary(c)?, y)?;
    let argument = binary(c, sign, x, &imaginary)?;
    c.host.call_kw_preserving(&function, vec![argument], vec![])
}
fn pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    let iterator = c.host.unpack_iterator(value)?;
    let mut items = Vec::new();
    // UNPACK_SEQUENCE observes at most one surplus item, without a length hint.
    for _ in 0..3 {
        let Some(item) = c.host.next_object(&iterator)? else {
            break;
        };
        items.push(item);
    }
    if items.len() > 2 {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    if items.len() != 2 {
        return Err(bela_core::Error::Unpack {
            expected: 2,
            got: items.len(),
        }
        .into());
    }
    Ok(items)
}
fn split(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let deep = a.value(1);
    let mut hints = a.varkw.clone();
    if c.truthy(&attr::get(c, &first(c, &receiver)?, "is_extended_real")?)? {
        let real = if c.truthy(&deep)? {
            if let Some((_, value)) = hints.iter_mut().find(|(name, _)| name == "complex") {
                *value = Value::Bool(false);
            } else {
                hints.push(("complex".into(), Value::Bool(false)));
            }
            expand(c, &receiver, deep, hints)?
        } else {
            receiver
        };
        return Ok(Value::Tuple(vec![real, zero(c)?]));
    }
    let argument = if c.truthy(&deep)? {
        expand(c, &first(c, &receiver)?, deep, hints)?
    } else {
        first(c, &receiver)?
    };
    let parts = pair(c, &attr::call(c, &argument, "as_real_imag", vec![])?)?;
    let (x, y) = (&parts[0], &parts[1]);
    let left = call_at(c, &receiver, x, y, Arith::Add)?;
    let right = call_at(c, &receiver, x, y, Arith::Sub)?;
    let real =
        crate::raw_ops::true_divide(c, &binary(c, Arith::Add, &left, &right)?, &Value::int(2))?;
    let left = call_at(c, &receiver, x, y, Arith::Add)?;
    let right = call_at(c, &receiver, x, y, Arith::Sub)?;
    let numerator = binary(c, Arith::Sub, &left, &right)?;
    let denominator = binary(c, Arith::Mul, &Value::int(2), &imaginary(c)?)?;
    let imaginary = crate::raw_ops::true_divide(c, &numerator, &denominator)?;
    Ok(Value::Tuple(vec![real, imaginary]))
}
