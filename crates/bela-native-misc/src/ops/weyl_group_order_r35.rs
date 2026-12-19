//! Weyl group order with live Cartan-child and factorial protocols.
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_mp::mpf::{self, Rnd};

const MODULE: &str = "sympy.liealgebras.weyl_group";

pub static GROUP_ORDER: Op = Op::method(
    "WeylGroup.group_order",
    "sympy.liealgebras.weyl_group.WeylGroup.group_order",
    "WeylGroup",
    &[pos("self", Ty::Any)],
    Ty::Any,
    group_order,
)
.borrow_objects();
crate::register_ops! { GROUP_ORDER }

fn series(c: &Ctx<'_>, receiver: &Value) -> Result<Value> {
    attr::get(c, &attr::get(c, receiver, "cartan_type")?, "series")
}
fn equal(c: &Ctx<'_>, receiver: &Value, name: &str) -> Result<bool> {
    c.host.eq(&series(c, receiver)?, &Value::str(name))
}
fn binary(c: &Ctx<'_>, op: Arith, a: &Value, b: &Value) -> Result<Value> {
    crate::raw_ops::binary(c, op, a, b)
}
fn factorial(c: &Ctx<'_>, function: &Value, value: Value) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_kw_preserving(function, vec![value], vec![]);
    }
    // C has no mpmath context: use its default 53-bit precision and retain
    // unbounded exponents rather than narrowing large factorials to infinity.
    let argument = c.sympify_expr(&value)?;
    let number = c
        .core
        .as_mpf_val(&argument, 53)
        .ok_or_else(|| bela_core::Error::Type("cannot create mpf from argument".into()))?;
    let result =
        bela_mp::gammazeta::mpf_factorial(&number, 53, Rnd::Nearest).map_err(|e| match e {
            mpf::MpError::Value(message) => bela_core::Error::InvalidArgument(message.into()),
            _ => bela_core::Error::InvalidArgument(format!("{e:?}")),
        })?;
    Ok(Value::Expr(c.core.float_mpf(result, 53, false)))
}
fn function(c: &Ctx<'_>) -> Result<Value> {
    match c.host.module_namespace_value(MODULE, "fac", Value::Builtin("fac")) {
        Ok(value) => Ok(value),
        Err(error) if c.host.exception_matches(
            &error, &Value::Class("builtins.NameError".into()),
        )? => c.host.module_namespace_value("builtins", "fac", Value::Builtin("fac")),
        Err(error) => Err(error),
    }
}
fn power(c: &Ctx<'_>, exponent: &Value) -> Result<Value> {
    let two = Value::int(2);
    if c.host.exports_containers() {
        return c
            .host
            .binary_object("**", &two, exponent)?
            .ok_or_else(|| bela_core::Error::Unsupported("runtime exponentiation".into()).into());
    }
    Ok(Value::Expr(
        c.core.pow(&c.core.int(2), &c.sympify_expr(exponent)?)?,
    ))
}
fn group_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    let child = attr::get(c, &receiver, "cartan_type")?;
    let rank = attr::call(c, &child, "rank", vec![])?;
    let result = if equal(c, &receiver, "A")? {
        let function = function(c)?;
        let argument = binary(c, Arith::Add, &rank, &Value::int(1))?;
        factorial(c, &function, argument)?
    } else if slot::contains(
        c,
        &Value::Tuple(vec![Value::str("B"), Value::str("C")]),
        &series(c, &receiver)?,
    )? {
        let factorial = factorial(c, &function(c)?, rank.clone())?;
        let power = power(c, &rank)?;
        binary(c, Arith::Mul, &factorial, &power)?
    } else if equal(c, &receiver, "D")? {
        let factorial = factorial(c, &function(c)?, rank.clone())?;
        let exponent = binary(c, Arith::Sub, &rank, &Value::int(1))?;
        let power = power(c, &exponent)?;
        binary(c, Arith::Mul, &factorial, &power)?
    } else {
        if equal(c, &receiver, "E")? {
            for (n, order) in [(6, 51840), (7, 2903040), (8, 696729600)] {
                if c.host.eq(&rank, &Value::int(n))? {
                    return Ok(Value::int(order));
                }
            }
        }
        if equal(c, &receiver, "F")? {
            return Ok(Value::int(1152));
        }
        if equal(c, &receiver, "G")? {
            return Ok(Value::int(12));
        }
        return Ok(Value::None);
    };
    if !c.host.exports_containers() {
        // The C scalar carrier is a binary64 for representable mpf values;
        // the expression carrier preserves the same mantissa beyond its range.
        if let Value::Expr(e) = &result {
            if let Some(number) = c.core.as_mpf_val(e, 53) {
                let float = mpf::to_float(&number, Rnd::Nearest);
                if float.is_finite() && (float != 0.0 || number.is_zero()) {
                    return Ok(Value::Float(float));
                }
            }
        }
    }
    Ok(result)
}
