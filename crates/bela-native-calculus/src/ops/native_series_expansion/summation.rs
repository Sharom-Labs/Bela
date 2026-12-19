//! Shared frontends for exact and model-based series operations.
use num_rational::BigRational;
use bela_ball::{Ball, Precision};
use bela_core::{Context, Error, Integer};
use bela_series::summation::{
    extrapolation::{Estimate, Method, estimate},
    laplace::{borel_pade_laplace, rational_laplace},
    pade::{RootBox, approximant},
    power,
    regularize::{self, rational_sum},
};

use super::{
    regions::dyadic,
    value::{SERIES, SeriesExpansion, pack},
};
use crate::op::{Lit, Param, Ty, kwonly, kwonly_required, pos, posonly, varkw};
use crate::{Args, Ctx, Op, Result, Value};

const SELF: [Param; 1] = [posonly("self", Ty::Any)];
const METHOD: [Param; 2] = [SELF[0], kwonly_required("method", Ty::Str)];
const BITS: u32 = 160;

fn series(v: &Value) -> Result<&SeriesExpansion> {
    SERIES
        .get(v)
        .ok_or_else(|| Error::Type("this operation requires a SeriesExpansion".into()).into())
}

pub static RADIUS: Op = Op::method(
    "SeriesExpansion.radius_of_convergence",
    "sympy_bela.ext.native.SeriesExpansion.radius_of_convergence",
    "SeriesExpansion",
    &SELF,
    Ty::Expr,
    |c, a| Ok(Value::Expr(series(&a.value(0))?.expansion.radius(c.core)?)),
);

pub static TRANSFORM: Op = Op::method(
    "SeriesExpansion.transform",
    "sympy_bela.SeriesExpansion.transform",
    "SeriesExpansion",
    &[
        SELF[0],
        pos("kind", Ty::Str),
        kwonly("inverse", Ty::Any, Lit::Bool(false)),
        varkw("options"),
    ],
    Ty::Any,
    |c, a| {
        if let Some((key, _)) = a.varkw.first() {
            return Err(Error::InvalidArgument(format!(
                "invalid transform keyword {key}; valid keywords: inverse"
            ))
            .into());
        }
        if c.string_value(&a.value(1)).as_deref() != Some("borel") {
            return Err(Error::InvalidArgument(
                "SeriesExpansion transform kind must be borel".into(),
            )
            .into());
        }
        let input = a.value(0);
        let expansion = &series(&input)?.expansion;
        let Value::Bool(inverse) = a.value(2) else {
            return Err(Error::Type("inverse= must be a bool".into()).into());
        };
        let result = if inverse {
            expansion.inverse_borel(c.core)?
        } else {
            expansion.borel(c.core)?
        };
        pack(c.core, result, Value::None, None, BITS)
    },
);

pub static ACCELERATE: Op = Op::method(
    "SeriesExpansion.accelerate_convergence",
    "sympy_bela.ext.native.SeriesExpansion.accelerate_convergence",
    "SeriesExpansion",
    &METHOD,
    Ty::Any,
    |c, a| {
        let (method, terms) = inputs(c, a)?;
        let p = Precision::new(BITS).map_err(numeric_error)?;
        let minimum = if method == Method::Levin { 6 } else { 5 };
        let mut out = Vec::new();
        for n in minimum..=terms.len() {
            if let Ok(e) = estimate(&terms[..n], method, p) {
                out.push(encode(c.core, e)?);
            }
        }
        if out.is_empty() {
            return Err(Error::Unsupported(
                "no stable extrapolant for these partial sums and this method".into(),
            )
            .into());
        }
        Ok(Value::Tuple(out))
    },
);

pub static LIMIT_ESTIMATE: Op = Op::method(
    "SeriesExpansion.limit_estimate",
    "sympy_bela.ext.native.SeriesExpansion.limit_estimate",
    "SeriesExpansion",
    &METHOD,
    Ty::Any,
    |c, a| {
        let (method, terms) = inputs(c, a)?;
        let p = Precision::new(BITS).map_err(numeric_error)?;
        encode(c.core, estimate(&terms, method, p).map_err(numeric_error)?)
    },
);

fn numeric_error(e: impl std::fmt::Display) -> Error {
    Error::Unsupported(format!("could not compute a series limit estimate: {e}"))
}

fn inputs(c: &Ctx<'_>, a: &Args) -> Result<(Method, Vec<Ball>)> {
    let method = match c.string_value(&a.value(1)).as_deref() {
        Some("shanks") => Method::Shanks,
        Some("richardson") => Method::Richardson,
        Some("levin") => Method::Levin,
        Some("euler") => Method::Euler,
        _ => {
            return Err(Error::InvalidArgument(
                "method= must be shanks, richardson, levin or euler".into(),
            )
            .into());
        }
    };
    let v = a.value(0);
    let s = series(&v)?;
    let e = &s.expansion;
    e.require_univariate()?;
    let ratio = match &s.over {
        Value::Expr(at)
            if c.core.free_symbols(at).is_empty() && bela_core::build::logic::is_expr(at) =>
        {
            c.core.div(at, &e.scale)?
        }
        _ => e.ratio.clone(),
    };
    let at = bela_ball_eval::evaluate_at(&ratio,BITS).map_err(|_| Error::InvalidArgument("a limit estimate needs a numerical small ratio; use a fixed quantity or select a point with over=".into()))?;
    if let Ok(radius) = e.radius(c.core)
        && let Ok(radius) = bela_ball_eval::evaluate_at(&radius, BITS)
    {
        let lo = at.abs().and_then(|b| b.bounds()).map_err(numeric_error)?.0;
        let hi = radius.bounds().map_err(numeric_error)?.1;
        let order = lo.compare(&hi).map_err(numeric_error)?;
        // A nonpolynomial rational Taylor series cannot converge at its
        // convergence circle: the nearest poles contribute terms that do
        // not tend to zero (or grow). This is not true of arbitrary germs.
        let rational_boundary = order.is_eq()
            && e.germ.as_ref().is_some_and(|g| {
                power::rational_model(c.core, g, &e.parameter)
                    .is_ok_and(|m| m.denominator.len() > 1)
            });
        if order.is_gt() || rational_boundary {
            return Err(Error::Unsupported("the series does not converge at this point: use transform('borel'), a Padé approximant, or generalized summation".into()).into());
        }
    }
    let c = c.core;
    let p = Precision::new(BITS).map_err(numeric_error)?;
    let a = power::coefficients(c, &e.polynomial, &e.parameter, e.up_to)?;
    let mut terms = Vec::with_capacity(a.len());
    let mut sum = Ball::integer(0).map_err(numeric_error)?;
    let mut power = Ball::integer(1).map_err(numeric_error)?;
    for a in a {
        let a = bela_ball_eval::evaluate_at(&a, BITS).map_err(numeric_error)?;
        sum = sum
            .add(&a.mul(&power, p).map_err(numeric_error)?, p)
            .map_err(numeric_error)?;
        terms.push(sum.clone());
        power = power.mul(&at, p).map_err(numeric_error)?;
    }
    Ok((method, terms))
}

fn encode(c: &Context, e: Estimate) -> Result<Value> {
    Ok(record(vec![
        ("kind", Value::str("estimate")),
        ("accelerated", Value::Bool(e.accelerated)),
        ("value", Value::Expr(dyadic(c, e.value.midpoint())?)),
        ("error", Value::Expr(dyadic(c, &e.error)?)),
        ("rounding", Value::Expr(dyadic(c, e.value.radius())?)),
    ]))
}

fn record(fields: Vec<(&str, Value)>) -> Value {
    Value::Dict(
        fields
            .into_iter()
            .map(|(k, v)| (Value::str(k), v))
            .collect(),
    )
}

fn rational(c: &Context, a: &BigRational) -> Result<Value> {
    Ok(Value::Expr(c.rational(
        Integer::from_big(a.numer().clone()),
        Integer::from_big(a.denom().clone()),
    )?))
}

fn rational_terms(c: &Context, e: &SeriesExpansion) -> Result<Vec<BigRational>> {
    let e = &e.expansion;
    e.require_univariate()?;
    power::coefficients(c, &e.polynomial, &e.parameter, e.up_to)?
        .iter()
        .map(|a| {
            power::exact_rational(a).ok_or_else(|| {
                Error::Unsupported("Padé needs exact rational coefficients".into()).into()
            })
        })
        .collect()
}

fn root(c: &Context, r: RootBox) -> Result<Value> {
    let pair = |(a, b)| {
        Ok::<_, crate::NativeError>(Value::Tuple(vec![rational(c, &a)?, rational(c, &b)?]))
    };
    Ok(record(vec![
        ("real", pair(r.real)?),
        ("imag", pair(r.imag)?),
        ("multiplicity", Value::int_u64(r.multiplicity as u64)),
    ]))
}

const NUMERATOR: Param = kwonly("numerator_degree", Ty::Int, Lit::None);
const DENOMINATOR: Param = kwonly("denominator_degree", Ty::Int, Lit::None);
const APPROXIMANT_PARAMS: [Param; 4] = [METHOD[0], METHOD[1], NUMERATOR, DENOMINATOR];

fn degrees(c: &Ctx<'_>, a: &Args, first: usize, order: usize) -> Result<(usize, usize)> {
    let m = super::integer(c, &a.value(first), "numerator_degree", 0, 32)?;
    let n = super::integer(c, &a.value(first + 1), "denominator_degree", 0, 16)?;
    let balanced = (order / 2).min(16);
    let m = m.unwrap_or_else(|| n.map_or(balanced, |n| n.min(order.saturating_sub(n))));
    let n = n.unwrap_or_else(|| m.min(16).min(order.saturating_sub(m)));
    if m + n > order {
        return Err(Error::InvalidArgument("Padé needs m+n+1 known coefficients".into()).into());
    }
    Ok((m, n))
}

fn pade_input(
    c: &Ctx<'_>,
    a: &Args,
    s: &SeriesExpansion,
) -> Result<bela_series::summation::pade::Pade> {
    if c.string_value(&a.value(1)).as_deref() != Some("pade") {
        return Err(Error::InvalidArgument("only method=pade is supported".into()).into());
    }
    let (m, n) = degrees(c, a, 2, s.expansion.up_to)?;
    Ok(approximant(&rational_terms(c.core, s)?, m, n)?)
}

fn rational_function(
    c: &Context,
    model: &bela_series::summation::pade::Pade,
    x: &bela_core::Expr,
) -> Result<Value> {
    let poly = |a: &[BigRational]| {
        let a = a
            .iter()
            .map(|q| {
                c.rational(
                    Integer::from_big(q.numer().clone()),
                    Integer::from_big(q.denom().clone()),
                )
            })
            .collect::<bela_core::Result<Vec<_>>>()?;
        power::polynomial(c, &a, x)
    };
    Ok(Value::Expr(c.div(
        &poly(&model.numerator)?,
        &poly(&model.denominator)?,
    )?))
}

pub static APPROXIMANT: Op = Op::method(
    "SeriesExpansion.approximant",
    "sympy_bela.SeriesExpansion.approximant",
    "SeriesExpansion",
    &APPROXIMANT_PARAMS,
    Ty::Expr,
    |c, a| {
        let v = a.value(0);
        let s = series(&v)?;
        let model = pade_input(c, a, s)?;
        rational_function(c.core, &model, &s.expansion.ratio)
    },
);

pub static APPROXIMANT_REPORT: Op = Op::function(
    "SeriesExpansion.approximant.report",
    "sympy_bela.SeriesExpansion.approximant.report",
    &APPROXIMANT_PARAMS,
    Ty::Any,
    |c, a| {
        let v = a.value(0);
        let s = series(&v)?;
        let model = pade_input(c, a, s)?;
        let report = model.analyze(&BigRational::new(1.into(), 100_000_000.into()))?;
        let roots = |r: Vec<_>| {
            Ok::<_, crate::NativeError>(Value::Tuple(
                r.into_iter()
                    .map(|r| root(c.core, r))
                    .collect::<Result<_>>()?,
            ))
        };
        let pairs = |p: Vec<(usize, usize)>| {
            Value::Tuple(
                p.into_iter()
                    .map(|(i, j)| {
                        Value::Tuple(vec![Value::int_u64(i as u64), Value::int_u64(j as u64)])
                    })
                    .collect(),
            )
        };
        Ok(record(vec![
            (
                "value",
                rational_function(c.core, &model, &s.expansion.ratio)?,
            ),
            ("poles", roots(report.poles)?),
            ("zeros", roots(report.zeros)?),
            ("cancelled", roots(report.cancelled)?),
            ("doublets", pairs(report.doublets)),
            ("unresolved", pairs(report.unresolved)),
        ]))
    },
);

fn selected_point(c: &Ctx<'_>, a: &Args, s: &SeriesExpansion) -> Result<BigRational> {
    let e = &s.expansion;
    let point = if !matches!(a.value(4), Value::None) {
        a.expr(c, 4)?
    } else if let Value::Expr(at) = &s.over
        && power::exact_rational(at).is_some()
    {
        c.core.div(at, &e.scale)?
    } else {
        e.ratio.clone()
    };
    power::exact_rational(&point).ok_or_else(|| Error::InvalidArgument(
        "summation needs an exact rational expansion point; give at= in the dimensionless ratio".into()
    ).into())
}

fn integral_record(c: &Context, ball: Ball, kind: &str) -> Result<Value> {
    Ok(record(vec![
        ("kind", Value::str(kind)),
        ("value", Value::Expr(dyadic(c, ball.midpoint())?)),
        (
            "rounding_and_quadrature",
            Value::Expr(dyadic(c, ball.radius())?),
        ),
    ]))
}

pub static GENERALIZED_SUM: Op = Op::method(
    "SeriesExpansion.generalized_sum",
    "sympy_bela.SeriesExpansion.generalized_sum",
    "SeriesExpansion",
    &[
        METHOD[0],
        METHOD[1],
        NUMERATOR,
        DENOMINATOR,
        kwonly("at", Ty::Basic, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        let method = c.string_value(&a.value(1)).unwrap_or_default();
        let v = a.value(0);
        let s = series(&v)?;
        s.expansion.require_univariate()?;
        let at = selected_point(c, a, s)?;
        let pade = matches!(method.as_str(), "pade" | "borel_pade");
        let regularization = match method.as_str() {
            "abel" => Some(regularize::Method::Abel),
            "cesaro" => Some(regularize::Method::Cesaro),
            "euler" => Some(regularize::Method::Euler),
            "pade" | "borel" | "borel_pade" => None,
            _ => {
                return Err(Error::InvalidArgument(
                    "method= must be pade, borel_pade, borel, abel, cesaro or euler".into(),
                )
                .into());
            }
        };
        let degree = if pade {
            Some(degrees(c, a, 2, s.expansion.up_to)?)
        } else {
            if !matches!((a.value(2), a.value(3)), (Value::None, Value::None)) {
                return Err(Error::InvalidArgument(
                    "degrees apply only to pade or borel_pade".into(),
                )
                .into());
            }
            None
        };
        // The complete source, not a finite model, determines any ordinary sum.
        if let Some(answer) = ordinary_value(c.core, s, &at)? {
            return Ok(answer);
        }
        if let Some(method) = regularization {
            let e = &s.expansion;
            let germ = e.germ.as_ref().ok_or_else(|| {
                Error::Unsupported(
                    "this regularization needs a complete rational generating function".into(),
                )
            })?;
            let model = power::rational_model(c.core, germ, &e.parameter)?;
            return rational(
                c.core,
                &rational_sum(&model.numerator, &model.denominator, &at, method)?,
            );
        }
        match (method.as_str(), degree) {
            ("pade", Some((m, n))) => {
                use num_traits::Zero;
                let model = approximant(&rational_terms(c.core, s)?, m, n)?;
                let at_point = |a: &[BigRational]| {
                    a.iter().rev().fold(BigRational::zero(), |s, b| s * &at + b)
                };
                let q = at_point(&model.denominator);
                if q.is_zero() {
                    return Err(Error::Unsupported(
                        "the Padé model has a pole at the evaluation point".into(),
                    )
                    .into());
                }
                Ok(record(vec![
                    ("kind", Value::str("Padé model estimate")),
                    (
                        "value",
                        rational(c.core, &(at_point(&model.numerator) / q))?,
                    ),
                ]))
            }
            ("borel_pade", Some((m, n))) => {
                let ball = borel_pade_laplace(c.core, &rational_terms(c.core, s)?, &at, m, n, 48)?;
                integral_record(c.core, ball, "Borel–Padé model integral")
            }
            ("borel", None) => {
                let e = s.expansion.borel(c.core)?;
                let germ = e.germ.as_ref().ok_or_else(|| Error::Unsupported(
                    "exact Borel summation needs a known complete transform; use method=borel_pade for a model estimate".into()
                ))?;
                let model = power::rational_model(c.core, germ, &e.parameter)?;
                let ball = rational_laplace(c.core, model, &at, 48)?;
                integral_record(c.core, ball, "Borel sum enclosure")
            }
            _ => unreachable!("validated summation method"),
        }
    },
);

fn ordinary_value(
    c: &Context,
    series: &SeriesExpansion,
    at: &BigRational,
) -> Result<Option<Value>> {
    let e = &series.expansion;
    let point = c.rational(
        Integer::from_big(at.numer().clone()),
        Integer::from_big(at.denom().clone()),
    )?;
    if num_traits::Zero::is_zero(at) {
        let a = power::coefficients(c, &e.polynomial, &e.parameter, e.up_to)?;
        return Ok(Some(Value::Expr(a[0].clone())));
    }
    let Some(germ) = &e.germ else {
        return Ok(None);
    };
    // A removable hole in the source is not a pole of its Taylor sum.
    // Evaluate the reduced rational germ once its ordinary convergence is
    // proved, rather than substituting into a possible 0/0 spelling.
    if let Ok(model) = power::rational_model(c, germ, &e.parameter) {
        return rational_sum(
            &model.numerator,
            &model.denominator,
            at,
            regularize::Method::Ordinary,
        )
        .ok()
        .map(|sum| rational(c, &sum))
        .transpose();
    }
    let Ok(radius) = e.radius(c) else {
        return Ok(None);
    };
    if radius != c.oo() {
        let inside = || -> bela_ball_eval::Result<bool> {
            let lower = bela_ball_eval::evaluate_at(&radius, BITS)?.bounds()?.0;
            let upper = bela_ball_eval::evaluate_at(&point, BITS)?
                .abs()?
                .bounds()?
                .1;
            Ok(upper.compare(&lower)?.is_lt())
        };
        if !inside().unwrap_or(false) {
            return Ok(None);
        }
    }
    Ok(Some(Value::Expr(
        c.replace_free(germ, &[(e.parameter.clone(), point)])?,
    )))
}
