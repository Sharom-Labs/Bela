//! Opt-in rigorous numerics. No dispatch into SymPy's evalf/N.
use crate::op::{Lit, Op, Ty, kwonly, opt, pos};
use crate::{Ctx, Result, Value};
use bela_ball_eval::{Dyadic, Evaluation, Options, certified_sign, certify};
use bela_core::{Error, Integer};

fn u32_argument(c: &Ctx<'_>, a: &crate::bind::Args, index: usize) -> Result<u32> {
    u32::try_from(a.int(c, index)?)
        .map_err(|_| Error::InvalidArgument("expected a nonnegative bounded integer".into()).into())
}
fn dyadic(x: &Dyadic) -> Value {
    Value::Tuple(vec![
        Value::Int(Integer::from_big(x.coefficient().clone())),
        Value::int(x.exponent()),
    ])
}
fn dict(fields: Vec<(&str, Value)>) -> Value {
    Value::Dict(
        fields
            .into_iter()
            .map(|(key, value)| (Value::str(key), value))
            .collect(),
    )
}
fn encode(e: Evaluation, oriented: bool) -> Result<Value> {
    let sign = if oriented {
        e.sign
    } else {
        e.sign.without_orientation()
    };
    let ball = if let Some(ref b) = e.ball {
        let (lower, upper) = b.bounds().map_err(|error| {
            Error::InvalidArgument(format!("cannot encode certified ball: {error}"))
        })?;
        dict(vec![
            ("midpoint", dyadic(b.midpoint())),
            ("radius", dyadic(b.radius())),
            ("lower", dyadic(&lower)),
            ("upper", dyadic(&upper)),
        ])
    } else {
        Value::None
    };
    let decimal = if let Some(ref d) = e.decimal {
        dict(vec![
            (
                "significand",
                Value::Int(Integer::from_big(d.significand.clone())),
            ),
            ("exponent", Value::int(d.exponent)),
            ("digits", Value::int(i64::from(d.digits))),
        ])
    } else {
        Value::None
    };
    Ok(dict(vec![
        (
            "status",
            Value::str(if e.failure.is_none() {
                "certified"
            } else {
                "cannot_certify"
            }),
        ),
        ("ball", ball),
        ("decimal", decimal),
        ("sign", Value::str(sign.name())),
        ("working_bits", Value::int(i64::from(e.working_bits))),
        ("attempts", Value::int(i64::from(e.attempts))),
        (
            "reason",
            e.failure
                .map_or(Value::None, |reason| Value::str(&reason.to_string())),
        ),
    ]))
}

pub static CERTIFIED_EVAL: Op = Op::function(
    "certified_eval",
    "sympy_bela.ext.certified_eval",
    &[
        pos("expr", Ty::Expr),
        opt("n", Ty::Int, Lit::Int(15)),
        kwonly("max_bits", Ty::Int, Lit::Int(4096)),
    ],
    Ty::Any,
    |c, a| {
        let expression = a.expr(c, 0)?;
        let options = Options {
            digits: u32_argument(c, a, 1)?,
            max_bits: u32_argument(c, a, 2)?,
        };
        let result = certify(&expression, options)
            .map_err(|error| Error::InvalidArgument(error.to_string()))?;
        encode(result, true)
    },
);
pub static CERTIFIED_SIGN: Op = Op::function(
    "certified_sign",
    "sympy_bela.ext.certified_sign",
    &[
        pos("expr", Ty::Expr),
        kwonly("max_bits", Ty::Int, Lit::Int(4096)),
        kwonly("oriented", Ty::Truthy, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        let expression = a.expr(c, 0)?;
        let result = certified_sign(&expression, u32_argument(c, a, 1)?)
            .map_err(|error| Error::InvalidArgument(error.to_string()))?;
        encode(result, c.truthy(&a.value(2))?)
    },
);
crate::register_ops! { CERTIFIED_EVAL,CERTIFIED_SIGN }
