//! `e.numeric(digits=n)`: certified significant digits (ball arithmetic at
//! rising precision), proved zeros as 0, and a bound, never invented digits,
//! for a value that cannot be told apart from zero.
use crate::bind::Args;
use crate::op::{BindPolicy, Lit, Op, Ty, kwonly, posonly};
use crate::{Ctx, Result, Value};
use bela_ball_eval::{Ball, Failure, MAX_DIGITS, Numeric, numeric_or_enclosure, precision_cap};
use bela_core::{Compound, Context, Error, Expr, Node};
use bela_series::differential_operator::spectrum;
use std::collections::HashSet;

mod complex;
mod value;
pub use value::{
    NUMERIC_VALUE, NUMERIC_VALUE_ATTRIBUTES, NumericValue, ROOT_DIGITS, not_certified,
};

pub static NUMERIC: Op = Op::function(
    "native.numeric",
    "sympy_bela.Expression.numeric",
    &[
        posonly("e", Ty::Any),
        kwonly("digits", Ty::Int, Lit::Int(15)),
    ],
    Ty::Any,
    run,
)
.positional_overflow_hint("did you mean digits={}?")
.bind_policy(BindPolicy {
    diagnostic_name: Some("numeric"),
});
crate::register_ops! { NUMERIC }

fn invalid(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

fn expression(c: &Context, v: &Value) -> bela_core::Result<Expr> {
    match v {
        // Defined functions (haversine, formula functions) are evaluated
        // through their definitions, in their numerically stable forms.
        Value::Expr(e) if e.context().ptr_eq(c) => c.unfold_all_definitions(e),
        Value::Expr(_) => Err(Error::ContextMismatch),
        Value::Int(n) => Ok(c.integer(n.clone())),
        _ => Err(Error::Type("numeric() needs an expression".into())),
    }
}

// A symbol not bound by an enclosing held integral, sum or product.
fn free_symbol(e: &Expr, bound: &mut Vec<Expr>, seen: &mut HashSet<Expr>) -> Option<Expr> {
    // Shared subtrees are visited once per binding scope.
    if !seen.insert(e.clone()) {
        return None;
    }
    match e.node() {
        Node::Symbol(_) => (!bound.contains(e)).then(|| e.clone()),
        // The polynomial's generator is bound by the algebraic root.
        Node::Compound(Compound::CRootOf, _) => None,
        Node::Compound(
            Compound::Integral
            | Compound::NonElementaryIntegral
            | Compound::Sum
            | Compound::Product,
            args,
        ) if args.len() == 2
            && let Node::Compound(Compound::Tuple, limits) = args[1].node()
            && limits.len() == 3 =>
        {
            limits[1..]
                .iter()
                .find_map(|x| free_symbol(x, bound, seen))
                .or_else(|| {
                    bound.push(limits[0].clone());
                    let found = free_symbol(&args[0], bound, &mut HashSet::new());
                    bound.pop();
                    found
                })
        }
        _ => e.args().iter().find_map(|x| free_symbol(x, bound, seen)),
    }
}

/// Why ball arithmetic stopped, in words (never the internal error name).
fn ball_reason(e: bela_ball::Error) -> &'static str {
    use bela_ball::Error as E;
    match e {
        E::DivisionByZero => "a divisor's enclosure contains zero",
        E::NegativeSquareRoot => "a square root's argument is not provably nonnegative",
        // Real powers b**e are evaluated as exp(e*log(b)), so this also
        // covers a base that reaches 0, as in x**x near x = 0.
        E::NonPositiveLogarithm => {
            "a logarithm's argument (or a real power's base) is not provably positive"
        }
        E::OutsideRealBranch => "a function's argument is not provably inside its real domain",
        E::ExponentOverflow => "an intermediate value exceeds the exponent range",
        E::ResourceLimit => "the evaluation exceeds its resource limit",
        E::InvalidPrecision | E::NegativeRadius => "ball arithmetic failed",
    }
}

fn failure(digits: u32, error: Failure, ball: Option<Ball>) -> crate::NativeError {
    let message = match error {
        Failure::Unsupported(what) => format!("cannot certify digits: unsupported {what}"),
        Failure::NodeBudget => {
            "cannot certify digits: the expression exceeds the node budget".into()
        }
        Failure::RoundingDisagreement => format!(
            "cannot certify {digits} digits within {} bits of working precision",
            precision_cap(digits)
        ),
        Failure::Ball(e) => format!("cannot certify digits: {}", ball_reason(e)),
        Failure::DecimalBudget => "cannot certify digits: the value is too large or too small \
                                   to write out (its decimal exponent is past 200000)"
            .into(),
        Failure::ZeroNotExcluded => {
            "cannot certify digits: the value was not told apart from zero".into()
        }
        Failure::InvalidOptions => format!("cannot certify {digits} digits: out of range"),
    };
    // The digits that were certified (or a bound), when there is an enclosure.
    let partial = ball.and_then(|ball| NumericValue::partial(ball, digits).ok());
    let message = match &partial {
        Some(partial) => format!("{message}; certified so far: {}", partial.text()),
        None => message,
    };
    value::not_certified(message, partial.map(NumericValue::value))
}

/// An exact zero, shown by an identity-preserving rewrite.
fn proved_zero(c: &Context, e: &Expr) -> bool {
    c.expand(e)
        .is_ok_and(|x| x.as_number().is_some_and(|n| n.is_zero()))
}

pub fn evaluate(c: &Context, e: &Expr, digits: u32) -> crate::Result<Value> {
    if let Some(x) = free_symbol(e, &mut vec![], &mut HashSet::new()) {
        return Err(invalid(format!(
            "numeric() needs a number, but {x} is a free symbol; substitute a value first"
        ))
        .into());
    }
    // How the value was certified, in the shape of `find_root`'s evidence.
    let evidence = |proof: &str| {
        Some(Value::Dict(vec![
            (Value::str("method"), Value::str("ball_arithmetic")),
            (Value::str("proof"), Value::str(proof)),
            (Value::str("certified"), Value::Bool(true)),
        ]))
    };
    if spectrum::is_held(e) {
        let ball = spectrum::ground_enclosure(e, digits)
            .map_err(|e| value::not_certified(e.to_string(), None))?;
        if ball.is_exact() && ball.midpoint().is_zero() {
            return Ok(NumericValue::shown(
                ball,
                digits,
                0,
                "0".into(),
                evidence("rayleigh_ritz_temple"),
            )
            .value());
        }
        if let Some(decimal) = bela_ball_eval::certified_decimal(&ball, digits)
            && decimal.digits == digits
        {
            let text = bela_ball_eval::decimal_text(&decimal);
            return Ok(NumericValue::shown(
                ball,
                digits,
                digits,
                text,
                evidence("rayleigh_ritz_temple"),
            )
            .value());
        }
        let partial = NumericValue::partial(ball, digits)?.value();
        return Err(value::not_certified(
            format!("cannot certify {digits} digits with the quartic trial-space budget"),
            Some(partial),
        ));
    }
    let result = match numeric_or_enclosure(e, digits) {
        Ok(result) => result,
        Err((error, ball)) => {
            if matches!(error, Failure::Unsupported(_))
                && let Ok(result) = complex::evaluate(e, digits, evidence("rectangle"))
            {
                return Ok(result);
            }
            return Err(failure(digits, error, ball));
        }
    };
    let result = match result {
        Numeric::Bound { .. } if proved_zero(c, e) => Numeric::Zero,
        result => result,
    };
    let text = result.text();
    Ok(match result {
        Numeric::Digits { decimal, ball } => {
            NumericValue::shown(ball, digits, decimal.digits, text, evidence("enclosure"))
        }
        Numeric::Zero => NumericValue::shown(
            Ball::integer(0).expect("zero"),
            digits,
            0,
            text,
            evidence("exact_zero"),
        ),
        Numeric::Bound { ball, .. } => {
            NumericValue::shown(ball, digits, 0, text, evidence("bound"))
        }
    }
    .value())
}

fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = expression(c.core, &a.value(0))?;
    let digits = u32::try_from(a.int(c, 1)?)
        .ok()
        .filter(|d| (1..=MAX_DIGITS).contains(d))
        .ok_or_else(|| invalid(format!("digits must be between 1 and {MAX_DIGITS}")))?;
    c.detached(|| evaluate(c.core, &e, digits))
}
