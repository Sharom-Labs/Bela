//! Floats are opt-in in the native API (design document, "Floats are
//! opt-in"): a bare binary float entering a native symbolic expression is a
//! `TypeError`, with no special case for integer-valued floats. A bare
//! binary complex (Python's `1.5j`) is two floats and follows the same rule. Parameters
//! whose input is numeric by nature (search starts, tolerances, interval
//! endpoints, plot ranges) keep taking floats. Explicit `Float(...)` values are
//! expressions, not bare floats, and pass. The SymPy dialect's operations are
//! not gated.

use bela_core::{Context, Error, Expr, Special};

use super::Args;
use crate::context::host::Host;
use crate::error::Result;
use crate::op::Op;
use crate::value::Value;

/// The native operations' parameters that take floats: inputs that are
/// numeric by nature, and the explicit conversions (which word their
/// own errors for floats they refuse).
const FLOAT_PARAMETERS: &[(&str, &[&str])] = &[
    ("native.find_root", &["start", "tolerance", "over"]),
    ("native.numeric_solution", &["over", "tolerance"]),
    ("native.Float", &["value"]),
    ("native.Rational.from_float", &["x"]),
    ("native.Rational", &["text"]),
    ("native.exact", &["value"]),
    // Plotting samples numerically: the range takes floats (the plotted
    // expression does not).
    ("native.plot", &["over"]),
    ("native.Function.plot", &["over"]),
];

/// An operation of the native API (as opposed to the SymPy dialect).
pub fn is_native(op: &Op) -> bool {
    matches!(op.sympy, "sympy_bela.solve" | "sympy_bela.lcm")
        // The first three special-module endpoints shipped with their own
        // float behavior. Keep it separate from admission for new endpoints.
        || (op.sympy.starts_with("sympy_bela.special.")
            && !matches!(op.name, "native.gamma_function" | "native.beta_function" | "native.zeta_function"))
        || op.sympy.starts_with("sympy_bela.Expression.")
        || op.sympy.starts_with("sympy_bela.ext.native.")
}

/// The parameter takes binary floats (see [`FLOAT_PARAMETERS`]).
pub fn takes_floats(op: &Op, parameter: &str) -> bool {
    FLOAT_PARAMETERS
        .iter()
        .any(|(name, params)| *name == op.name && params.contains(&parameter))
}

/// The error for a bare float `x` entering a native expression.
pub fn bare_float_error(x: f64) -> Error {
    let text = float_text(x);
    if x.is_infinite() {
        let sign = if x < 0.0 { "-" } else { "" };
        return Error::Type(format!(
            "a bare float ({text}) cannot enter a native expression: use \
             {sign}Expression.parse(\"infinity\") for the exact infinity"
        ));
    }
    if x.is_nan() {
        return Error::Type(
            "a bare float (nan) cannot enter a native expression: it is not a number".into(),
        );
    }
    Error::Type(format!(
        "a bare float ({text}) cannot enter a native expression: use exact(\"{text}\") \
         for the exact decimal, or Float({text}) for deliberate float arithmetic"
    ))
}

/// A binary complex is admitted as exact only on the integer grid on
/// which binary64 represents every value.
pub fn exact_complex(c: &Context, re: f64, im: f64) -> bela_core::Result<Expr> {
    const LIMIT: f64 = (1_u64 << 53) as f64;
    let exact = |x: f64| x.abs() <= LIMIT && x.fract() == 0.0;
    if !exact(re) || !exact(im) {
        return Err(bare_complex_error(re, im));
    }
    c.add([
        c.integer(re as i64),
        c.mul([c.integer(im as i64), c.special(Special::ImaginaryUnit)])?,
    ])
}

/// The error for a binary complex outside the native exact integer grid.
pub fn bare_complex_error(re: f64, im: f64) -> Error {
    if !(re.is_finite() && im.is_finite()) {
        return Error::Type(format!(
            "a bare complex ({}) cannot enter a native expression: its parts must be finite. \
             For finite values use exact(\"0.5*I\") or Float(0.5j)",
            complex_text(re, im)
        ));
    }
    let source = if re == 0.0 {
        format!("{}*I", float_text(im))
    } else {
        let sign = if im.is_sign_negative() { '-' } else { '+' };
        format!("{} {sign} {}*I", float_text(re), float_text(im.abs()))
    };
    let literal = complex_text(re, im);
    let argument = literal
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(&literal);
    Error::Type(format!(
        "use exact(\"{source}\") for an exact number or Float({argument}) for deliberate \
         float arithmetic: a bare complex {literal} needs integer parts within ±2**53"
    ))
}

/// Python's `repr` of a complex.
fn complex_text(re: f64, im: f64) -> String {
    let part = |x: f64| {
        let text = float_text(x);
        text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
    };
    if re == 0.0 && !re.is_sign_negative() {
        return format!("{}j", part(im));
    }
    let sign = if im.is_sign_negative() { "-" } else { "+" };
    format!("({}{sign}{}j)", part(re), part(im.abs()))
}

/// Python's `repr` of a float (shortest round trip).
fn float_text(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf" } else { "-inf" }.into();
    }
    let text = format!("{x:?}");
    // Rust writes `1e16`, Python `1e+16`.
    match text.split_once('e') {
        Some((mantissa, exponent)) if !exponent.starts_with('-') => {
            format!("{mantissa}e+{exponent}")
        }
        _ => text,
    }
}

/// The first bare float or complex inside `value` (through containers),
/// as the error it raises in a native expression. The host tells which of
/// its objects are binary complex numbers.
fn find_bare_number(value: &Value, host: &dyn Host) -> Option<Error> {
    match value {
        Value::Float(x) => Some(bare_float_error(*x)),
        Value::List(items) | Value::Tuple(items) | Value::Set(items) | Value::FrozenSet(items) => {
            items.iter().find_map(|v| find_bare_number(v, host))
        }
        Value::Dict(items) => items
            .iter()
            .find_map(|(k, v)| find_bare_number(k, host).or_else(|| find_bare_number(v, host))),
        Value::Foreign(_) => match host.primitive_complex(value) {
            Ok(Some((re, im))) => Some(bare_complex_error(re, im)),
            _ => None,
        },
        _ => None,
    }
}

/// Reject a bare float or complex in any argument of a native operation,
/// except in the parameters that take numbers by nature.
pub(crate) fn check(op: &Op, args: &Args, host: &dyn Host) -> Result<()> {
    for (param, slot) in op.params.iter().zip(args.slots.iter()) {
        if let Some(value) = slot
            && !takes_floats(op, param.name)
            && let Some(error) = find_bare_number(value, host)
        {
            return Err(error.into());
        }
    }
    let rest = args.varargs.iter().chain(args.varkw.iter().map(|(_, v)| v));
    for value in rest {
        if let Some(error) = find_bare_number(value, host) {
            return Err(error.into());
        }
    }
    Ok(())
}
