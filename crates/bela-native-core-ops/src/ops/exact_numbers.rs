//! Exact and explicit-float numbers of the native API (design document,
//! "Floats are opt-in"): `exact(value)` converts to exact form,
//! `Float(0.1)` / `Float("0.1", digits=30)` opt into floats, and
//! `Rational.from_float(x)` gives a float's exact binary value.
use num_bigint::BigInt;
use bela_core::{Context, Error, Expr, Integer, Node, Number};
use bela_mp::mpf::{self, Rnd};

use crate::op::{Lit, Op, Ty, kwonly, posonly};
use crate::{Ctx, Result, Value};

/// The most significant digits `Float(..., digits=n)` takes.
const MAX_FLOAT_DIGITS: i64 = 100_000;

fn type_error(message: impl Into<String>) -> crate::NativeError {
    Error::Type(message.into()).into()
}

fn value_error(message: impl Into<String>) -> crate::NativeError {
    Error::InvalidArgument(message.into()).into()
}

/// The error for a float given to `exact` (or a float inside its input).
fn float_given(what: &str) -> crate::NativeError {
    type_error(format!(
        "exact() does not take floats ({what}): a float's decimal digits are already lost; \
         use Rational.from_float(x) for its exact binary value, \
         sympy_bela.recognition.recognize(x) for the simple number it approximates, \
         or pass the decimal as a string, exact(\"0.1\")"
    ))
}

fn rational(c: &Context, p: BigInt, q: BigInt) -> Result<Expr> {
    Ok(c.rational(Integer::from_big(p), Integer::from_big(q))?)
}

/// The exact binary value of a finite float.
fn binary_value(c: &Context, x: f64) -> Result<Expr> {
    if !x.is_finite() {
        return Err(value_error(format!("cannot convert {x} to a rational")));
    }
    let (p, q) = mpf::to_rational(&mpf::from_float(x, 53, Rnd::Nearest))
        .map_err(|e| value_error(format!("{e:?}")))?;
    rational(c, p, q)
}

pub static EXACT: Op = Op::function(
    "native.exact",
    "sympy_bela.ext.native.exact",
    &[posonly("value", Ty::Any)],
    Ty::Any,
    run_exact,
);

/// The text of a Python string argument (which may arrive as a host object).
fn text_of(c: &Ctx<'_>, value: &Value) -> Option<String> {
    match value {
        Value::Str(s) => Some(s.to_string()),
        Value::Int(_) | Value::Float(_) | Value::Bool(_) | Value::Expr(_) | Value::None => None,
        other => c.host.str_arg(other),
    }
}

fn require_exact_number(e: &Expr) -> Result<()> {
    if bela_core::traverse::has_float(e) {
        return Err(float_given("the expression holds a Float"));
    }
    if bela_core::traverse::has_where(e, |part| match part.node() {
        Node::Number(_) | Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => false,
        Node::Apply(..) if bela_core::native_roots::NativeRoot::is_root_application(part) => false,
        Node::Special(special) => {
            !(special.is_number_class()
                || special.f64_value().is_some()
                || matches!(
                    special,
                    bela_core::Special::ImaginaryUnit | bela_core::Special::ComplexInfinity
                ))
        }
        _ => true,
    }) {
        return Err(type_error(
            "exact() takes numbers only; use Expression.parse(text) for variables and symbolic math",
        ));
    }
    Ok(())
}

fn run_exact(c: &Ctx<'_>, args: &crate::Args) -> Result<Value> {
    let value = args.value(0);
    let value = text_of(c, &value).map_or(value, |t| Value::str(&t));
    match &value {
        Value::Int(n) => Ok(Value::Expr(c.core.integer(n.clone()))),
        Value::Bool(_) => Err(type_error(
            "exact() takes a number, string or expression, not a bool",
        )),
        Value::Float(x) => Err(float_given(&format!("got {}", Value::Float(*x).py_repr()?))),
        Value::Str(text) => {
            let syntax = bela_parsing::sympy::parse_held_with_scripts(
                c.core,
                text,
                bela_assumptions_typed::native_symbol,
                bela_assumptions_typed::declare_scripted_symbol,
            )
            .map_err(|e| value_error(format!("invalid math input: {e}")))?;
            // Validate before evaluation so a variable cannot sneak in through
            // e.g. a cancellation that would remove it from the final value.
            require_exact_number(&syntax)?;
            for part in bela_core::traverse::post_order(std::slice::from_ref(&syntax)) {
                if let Node::Pow([base, exponent]) = part.node()
                    && bela_core::assume::ask(
                        &c.core.doit(exponent)?,
                        bela_core::assume::Fact::Negative,
                    ) == Some(true)
                    && c.core.doit(base)?.is_zero()
                {
                    return Err(Error::ZeroDivision("division by zero in exact()".into()).into());
                }
            }
            let e = c.core.doit(&syntax)?;
            require_exact_number(&e)?;
            Ok(Value::Expr(e))
        }
        Value::Expr(e) => {
            require_exact_number(e)?;
            Ok(value)
        }
        // A Fraction is exact as it is, and a finite Decimal is a terminating
        // binary-free decimal: both convert through their integer ratio.
        _ => match c.host.type_name(&value).as_str() {
            name @ ("Fraction" | "Decimal") => {
                let ratio = c
                    .host
                    .call_method(&value, "as_integer_ratio", vec![], vec![])
                    .map_err(|_| value_error(format!("exact() takes only a finite {name}")))?;
                let Value::Tuple(parts) = ratio else {
                    return Err(type_error(format!(
                        "{name}.as_integer_ratio() returned no pair"
                    )));
                };
                let [p, q] = parts.as_slice() else {
                    return Err(type_error(format!(
                        "{name}.as_integer_ratio() returned no pair"
                    )));
                };
                let (p, q) = (c.index_big(p, "numerator")?, c.index_big(q, "denominator")?);
                Ok(Value::Expr(rational(c.core, p, q)?))
            }
            name => Err(type_error(format!(
                "exact() takes an int, Fraction, Decimal, string or exact expression, not {name}"
            ))),
        },
    }
}

pub static FLOAT: Op = Op::function(
    "native.Float",
    "sympy_bela.ext.native.Float",
    &[
        posonly("value", Ty::Any),
        kwonly("digits", Ty::Any, Lit::None),
    ],
    Ty::Expr,
    run_float,
);

fn run_float(c: &Ctx<'_>, args: &crate::Args) -> Result<Value> {
    let digits = match args.value(1) {
        Value::None => None,
        Value::Int(n) => Some(
            n.to_i64()
                .filter(|d| (1..=MAX_FLOAT_DIGITS).contains(d))
                .ok_or_else(|| {
                    value_error(format!("digits must be between 1 and {MAX_FLOAT_DIGITS}"))
                })?,
        ),
        _ => return Err(type_error("digits= takes an int")),
    };
    let value = args.value(0);
    let value = text_of(c, &value).map_or(value, |t| Value::str(&t));
    if matches!(value, Value::Foreign(_))
        && let Some((re, im)) = c.host.primitive_complex(&value)?
    {
        return bela_native_solvers::ops::numeric::NumericValue::from_binary_complex(
            re,
            im,
            u32::try_from(digits.unwrap_or(15)).expect("validated Float digits"),
        );
    }
    // The binary value of a float is 53 bits; numbers default to 15 digits.
    let prec = digits.map_or(53, mpf::dps_to_prec);
    let number = match &value {
        Value::Str(text) => {
            let e =
                bela_parsing::sympy::float_literal(c.core, text.trim(), digits).map_err(|_| {
                    value_error(format!("Float() takes a decimal string, not {text:?}"))
                })?;
            return Ok(Value::Expr(e));
        }
        Value::Float(x) if x.is_finite() => {
            return Ok(Value::Expr(c.core.float_mpf(
                mpf::from_float(*x, prec, Rnd::Nearest),
                prec,
                false,
            )));
        }
        Value::Float(x) => {
            return Err(value_error(format!(
                "Float() takes a finite number, not {x}"
            )));
        }
        Value::Int(n) => Number::Integer(n.clone()),
        Value::Expr(e) => e
            .as_number()
            .cloned()
            .ok_or_else(|| type_error("Float() takes a number or a decimal string"))?,
        _ => return Err(type_error("Float() takes a number or a decimal string")),
    };
    Ok(Value::Expr(c.core.float_mpf(
        number.to_mpf(prec),
        prec,
        false,
    )))
}

pub static RATIONAL_FROM_FLOAT: Op = Op::function(
    "native.Rational.from_float",
    "sympy_bela.ext.native.Rational.from_float",
    &[posonly("x", Ty::Any)],
    Ty::Expr,
    |c, args| match args.value(0) {
        Value::Float(x) => Ok(Value::Expr(binary_value(c.core, x)?)),
        Value::Int(n) => Ok(Value::Expr(c.core.integer(n))),
        Value::Expr(e) => match e.as_number() {
            Some(Number::Float(f)) => {
                let (p, q) = mpf::to_rational(&Number::Float(f.clone()).to_mpf(f.prec()))
                    .map_err(|e| value_error(format!("{e:?}")))?;
                Ok(Value::Expr(rational(c.core, p, q)?))
            }
            Some(_) => Ok(Value::Expr(e)),
            None => Err(type_error("Rational.from_float() takes a float")),
        },
        _ => Err(type_error("Rational.from_float() takes a float")),
    },
);

crate::register_ops! { EXACT, FLOAT, RATIONAL_FROM_FLOAT }
