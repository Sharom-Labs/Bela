//! Oscillator energies with genuine HBar metadata and live module constants.
#[allow(unused_imports)]
use bela_physics::prelude::*;
use crate::{Args, Ctx, Op, Result, Ty, Value, op::pos};
use bela_core::Error;
use bela_physics::quantum::QRole;
use bela_physics::quantum::registry;

fn scalar(c: &Ctx<'_>, value: &Value) -> Result<Option<bela_core::Expr>> {
    if let Some(expression) = c.host.native_expression(value)? {
        return Ok((!expression.has_impure_opaque() && !matches!(expression.node(), bela_core::Node::Symbol(symbol) if symbol.subclass().is_some())).then_some(expression));
    }
    let value = c
        .host
        .primitive_value(value)?
        .unwrap_or_else(|| value.clone());
    Ok(match value {
        Value::Int(integer) => Some(c.core.integer(integer)),
        Value::Float(_) => Some(c.sympify_expr(&value)?),
        _ => None,
    })
}

// Only unusual/caller-supplied operands take the primitive runtime protocol.
// In particular, do not sympify strings or call __sympy__ on a numeric proxy:
// the source expression is hbar * omega * (n + S.Half), in that order.
fn arithmetic(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<Value> {
    if let Some(result) = c.host.binary_operator(op, left, right)? {
        return Ok(result);
    }
    let left = left.clone();
    let right = right.clone();
    let ltype = c.host.type_name(&left);
    let rtype = c.host.type_name(&right);
    if op == "*" && matches!(&right, Value::Str(_) | Value::List(_) | Value::Tuple(_)) {
        return Err(Error::Type(format!(
            "can't multiply sequence by non-int of type '{ltype}'"
        ))
        .into());
    }
    if op == "+" && matches!(&left, Value::Str(_)) {
        return Err(
            Error::Type(format!("can only concatenate str (not \"{rtype}\") to str")).into(),
        );
    }
    if matches!(&left, Value::None | Value::Bool(_))
        || matches!(&right, Value::None | Value::Bool(_))
    {
        return Err(Error::Type(format!(
            "unsupported operand type(s) for {op}: '{ltype}' and '{rtype}'"
        ))
        .into());
    }
    let left = c.sympify_expr(&left)?;
    let right = c.sympify_expr(&right)?;
    Ok(Value::Expr(match op {
        "+" => c.core.add([left, right])?,
        "*" => c.core.mul([left, right])?,
        "/" => c.core.div(&left, &right)?,
        "**" => c.core.pow(&left, &right)?,
        _ => return Err(Error::Unsupported(format!("oscillator arithmetic {op}")).into()),
    }))
}

fn energy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = registry::builtin(QRole::HBar).expect("canonical HBar metadata");
    let canonical = c.core.opaque(&class, &[])?;
    let hbar = c.host.module_value(
        "sympy.physics.qho_1d",
        "hbar",
        Value::Expr(canonical.clone()),
    )?;
    let n = a.value(0);
    let omega = a.value(1);
    if let Some(n) = scalar(c, &n)?
        && let Some(omega) = scalar(c, &omega)?
        && let Some(hbar) = c.host.native_expression(&hbar)?
        && (hbar == canonical || scalar(c, &Value::Expr(hbar.clone()))?.is_some())
    {
        return Ok(Value::Expr(c.core.qho_e_n(&n, &omega, &hbar)?));
    }
    let product = arithmetic(c, "*", &hbar, &omega)?;
    let level = arithmetic(c, "+", &n, &Value::Expr(c.core.rational(1, 2)?))?;
    arithmetic(c, "*", &product, &level)
}

fn wavefunction(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let n = c.sympify_expr(&a.value(0))?;
    let x = c.sympify_expr(&a.value(1))?;
    let m = c.sympify_expr(&a.value(2))?;
    let omega = c.sympify_expr(&a.value(3))?;
    let class = registry::builtin(QRole::HBar).expect("canonical HBar metadata");
    let canonical = c.core.opaque(&class, &[])?;
    let hbar = c.host.module_value(
        "sympy.physics.qho_1d",
        "hbar",
        Value::Expr(canonical.clone()),
    )?;
    let values = [n, x, m, omega].map(Value::Expr);
    let mut ordinary = true;
    for value in &values {
        if scalar(c, value)?.is_none() {
            ordinary = false;
            break;
        }
    }
    if ordinary
        && let Some(hbar) = c.host.native_expression(&hbar)?
        && (hbar == canonical || scalar(c, &Value::Expr(hbar.clone()))?.is_some())
    {
        let args = values
            .iter()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(
            c.core
                .qho_psi_n(&args[0], &args[1], &args[2], &args[3], &hbar)?,
        ));
    }
    wave_callbacks(c, values, hbar)
}

fn wave_callbacks(c: &Ctx<'_>, [n, x, m, omega]: [Value; 4], hbar: Value) -> Result<Value> {
    use bela_core::Func;
    let function = |name, values: &[Value]| -> Result<Value> {
        let args = values
            .iter()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.func(name, &args)?))
    };
    let sqrt =
        |value: Value| -> Result<Value> { Ok(Value::Expr(c.core.sqrt(&c.sympify_expr(&value)?)?)) };
    let nu = arithmetic(c, "/", &arithmetic(c, "*", &m, &omega)?, &hbar)?;
    let pi = Value::Expr(c.core.special(bela_core::Special::Pi));
    let base = arithmetic(
        c,
        "**",
        &arithmetic(c, "/", &nu, &pi)?,
        &Value::Expr(c.core.rational(1, 4)?),
    )?;
    let power = arithmetic(c, "**", &Value::int(2), &n)?;
    let factorial = function(Func::Factorial, std::slice::from_ref(&n))?;
    let normalization = sqrt(arithmetic(
        c,
        "/",
        &Value::int(1),
        &arithmetic(c, "*", &power, &factorial)?,
    )?)?;
    let coefficient = arithmetic(c, "*", &base, &normalization)?;
    let negative = if let Some(value) = c.host.unary_operator("-", &nu)? {
        value
    } else {
        Value::Expr(c.core.neg(&c.sympify_expr(&nu)?)?)
    };
    let square = arithmetic(c, "**", &x, &Value::int(2))?;
    let exponent = arithmetic(
        c,
        "/",
        &arithmetic(c, "*", &negative, &square)?,
        &Value::int(2),
    )?;
    let exponential = function(Func::Exp, &[exponent])?;
    let left = arithmetic(c, "*", &coefficient, &exponential)?;
    let argument = arithmetic(c, "*", &sqrt(nu)?, &x)?;
    let hermite = function(Func::Hermite, &[n, argument])?;
    arithmetic(c, "*", &left, &hermite)
}

pub static WAVEFUNCTION: Op = Op::function(
    "psi_n",
    "sympy.physics.qho_1d.psi_n",
    &[
        pos("n", Ty::Any),
        pos("x", Ty::Any),
        pos("m", Ty::Any),
        pos("omega", Ty::Any),
    ],
    Ty::Any,
    wavefunction,
);

pub static ENERGY: Op = Op::function(
    "E_n",
    "sympy.physics.qho_1d.E_n",
    &[pos("n", Ty::Any), pos("omega", Ty::Any)],
    Ty::Any,
    energy,
);
