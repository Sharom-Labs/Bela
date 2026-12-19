//! Shared series-expansion operation, including requests that fail to certify.
use std::{collections::HashMap, time::Instant};

use bela_ball::Precision;
use bela_ball_eval::{Ball, Int, evaluate_at};
use bela_core::{Context, Error, Expr, Node};
use bela_result_traces::report::{
    Report,
    evidence::{Detail, Evidence, Level},
};
use bela_series::asymptotic::regime::{
    Family, MAX_DEGREE,
    accuracy::{Bounds, Certificate, Miss, Target, setup_error},
    multiple::Regime,
};

use crate::op::{Lit, Param, Ty, kwonly, pos, posonly};
use crate::{Args, Ctx, Items, Op, Result, Value};

use super::asymptotic_relations::RELATION;

mod joint;
mod regions;
pub mod summation;
mod value;
pub use summation::{
    ACCELERATE, APPROXIMANT, APPROXIMANT_REPORT, GENERALIZED_SUM, LIMIT_ESTIMATE, RADIUS, TRANSFORM,
};
pub use value::{SERIES, WITHOUT_BIG_O};

const PARAMETERS: [Param; 6] = [
    posonly("expression", Ty::Basic),
    pos("regime", Ty::Any),
    kwonly("up_to", Ty::Any, Lit::None),
    kwonly("digits", Ty::Any, Lit::None),
    kwonly("tolerance", Ty::Any, Lit::None),
    kwonly("over", Ty::Any, Lit::None),
];

pub static EXPAND: Op = Op::function(
    "native.series_expansion",
    "sympy_bela.Expression.series_expansion",
    &PARAMETERS,
    Ty::Any,
    |c, a| {
        let outcome = solve(c, a)?;
        if matches!(outcome.result, Value::None) {
            Err(Error::InvalidArgument(format!(
                "{}; see series_expansion.report(...) and series_expansion.suggestions(...)",
                outcome.summary
            ))
            .into())
        } else {
            Ok(outcome.result)
        }
    },
);

pub static REPORT: Op = Op::function(
    "native.series_expansion.report",
    "sympy_bela.Expression.series_expansion.report",
    &PARAMETERS,
    Ty::Any,
    |c, a| {
        let start = Instant::now();
        let outcome = solve(c, a)?;
        let evidence = outcome.level.map(|level| Evidence {
            level,
            scope: "truncation error over the recorded region",
            method: "real ball arithmetic",
            conditions: Box::new([]),
            is_complete: None,
            detail: Detail::None,
            certificate: None,
            elapsed: start.elapsed(),
        });
        let report = Report {
            result: a.expr(c, 0)?,
            steps: Box::new([]),
            elapsed: start.elapsed(),
            evidence,
            work_done: None,
        };
        Ok(bela_native_report::value_result(
            report,
            outcome.result,
            outcome.summary,
        ))
    },
);

pub static SUGGESTIONS: Op = Op::function(
    "native.series_expansion.suggestions",
    "sympy_bela.Expression.series_expansion.suggestions",
    &PARAMETERS,
    Ty::Any,
    |c, a| {
        Ok(Value::Tuple(
            solve(c, a)?
                .suggestions
                .into_iter()
                .map(Value::str)
                .collect(),
        ))
    },
);
crate::register_ops! { EXPAND, REPORT, SUGGESTIONS, WITHOUT_BIG_O, RADIUS, TRANSFORM, ACCELERATE, LIMIT_ESTIMATE, APPROXIMANT, APPROXIMANT_REPORT, GENERALIZED_SUM }

struct Outcome {
    result: Value,
    summary: String,
    level: Option<Level>,
    suggestions: Vec<&'static str>,
}

const MAX_DIGITS: u32 = 300;

fn decimal_target(digits: u32, bits: u32) -> bela_ball_eval::Result<Ball> {
    // Relative significant-digit budget, conservative across mantissas.
    let denominator = Int::from(2) * Int::from(10).pow(digits);
    Ok(Ball::rational(
        1.into(),
        denominator,
        Precision::new(bits)?,
    )?)
}

fn integer(c: &Ctx<'_>, v: &Value, name: &str, min: usize, max: usize) -> Result<Option<usize>> {
    if matches!(v, Value::None) {
        return Ok(None);
    }
    let n = usize::try_from(c.index_big(v, name)?)
        .ok()
        .filter(|n| (min..=max).contains(n))
        .ok_or_else(|| {
            Error::InvalidArgument(format!("{name}= must be between {min} and {max}"))
        })?;
    Ok(Some(n))
}

fn family(c: &Ctx<'_>, e: &Expr, v: &Value) -> Result<Regime> {
    let relations = if let Some(Items::Sequence(xs)) = c.items(v)? {
        xs
    } else if RELATION.get(v).is_some() {
        vec![v.clone()]
    } else {
        let symbol = c.convert(v)?;
        if !matches!(symbol.node(), Node::Symbol(_)) {
            return Err(Error::Type(
                "series_expansion needs a symbol or a held small-ratio regime".into(),
            )
            .into());
        }
        return Ok(Regime::Single(Family::new(
            c.core,
            e,
            &symbol,
            &c.core.one(),
        )?));
    };
    let comparisons = relations
        .iter()
        .map(|item| {
            RELATION.get(item).map(|r| r.comparison()).ok_or_else(|| {
                Error::Type("a regime list must contain held asymptotic relations".into())
            })
        })
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(Regime::from_relations(c.core, e, &comparisons)?)
}

fn solve(c: &Ctx<'_>, a: &Args) -> Result<Outcome> {
    let expression = a.expr(c, 0)?;
    let family = family(c, &expression, &a.value(1))?;
    let degree = integer(c, &a.value(2), "up_to", 0, MAX_DEGREE)?;
    let digits = integer(c, &a.value(3), "digits", 1, MAX_DIGITS as usize)?.map(|n| n as u32);
    let tolerance = a.value(4);
    let region = a.value(5);
    let has_tol = !matches!(tolerance, Value::None);
    let has_region = !matches!(region, Value::None);
    if digits.is_some() && has_tol {
        return Err(
            Error::InvalidArgument("use either digits= or tolerance=, not both".into()).into(),
        );
    }
    let bits = 160 + digits.unwrap_or(0) * 4;
    let target = if let Some(digits) = digits {
        Some(Target {
            relative: true,
            threshold: decimal_target(digits, bits).map_err(setup_error)?,
        })
    } else if has_tol {
        let tolerance = c.convert(&tolerance)?;
        let threshold = evaluate_at(&tolerance, bits).map_err(setup_error)?;
        if !bela_ball_eval::ball_sign(&threshold)
            .is_ok_and(|s| s == bela_ball_eval::Sign::Positive)
        {
            return Err(Error::InvalidArgument(
                "tolerance= needs a strictly positive absolute error".into(),
            )
            .into());
        }
        Some(Target {
            relative: false,
            threshold,
        })
    } else {
        None
    };
    let exact_request = degree.is_some() && target.is_none() && !has_region;
    let count =
        usize::from(degree.is_some()) + usize::from(has_region) + usize::from(target.is_some());
    if !exact_request && count != 2 {
        return Err(Error::InvalidArgument("give up_to= alone for a formal expansion, or any two of up_to=, over=, and digits= or tolerance=".into()).into());
    }
    let family = match family {
        Regime::Single(family) => family,
        Regime::Joint(family) => {
            return joint::solve(
                c,
                &family,
                degree,
                target.as_ref(),
                has_region.then_some(&region),
                bits,
            );
        }
    };
    if !exact_request
        && (bela_series::differential_operator::spectrum::is_held(&family.expression)
            || bela_series::summation::power::factorial_ratio(
                c.core,
                &family.expression,
                &family.parameter,
            )
            .is_some())
    {
        return Ok(Outcome { result: Value::None,
            summary: "this formal series has radius_of_convergence=0; an ordinary truncation cannot be certified as its sum".into(),
            level: Some(Level::Inconclusive),
            suggestions: vec!["use transform('borel') to inspect the Borel series", "consider a Padé approximant or generalized Borel summation instead of an ordinary truncation"],
        });
    }
    let region = has_region
        .then(|| regions::read(c, &family, &region, bits))
        .transpose()?;
    let cx = c.core;
    c.detached(|| match (degree, target.as_ref(), region.as_ref()) {
        (Some(n), None, None) => success(cx, &family, n, Value::None, None, bits),
        (Some(n), None, Some(r)) => {
            let e = family.expand(cx, n)?;
            let cert = Certificate::new(cx, &family, &e, &r.fixed, bits).map_err(setup_error)?;
            match cert.cover(&r.components, None) {
                Ok(bounds) => finish(cx, e, r.description.clone(), Some(bounds), bits),
                Err(miss) => failure_over(miss, None, r),
            }
        }
        (Some(n), Some(t), None) => {
            if cx.free_symbols(&family.expression).iter().any(|x| x != &family.parameter)
                || !cx.free_symbols(&family.scale).is_empty()
            {
                let mut out = failure(Miss::Undecided, None, false);
                out.summary = "cannot infer a certified region without values for fixed parameters".into();
                out.suggestions = vec!["give over= with the small quantity and numerical bindings for the fixed parameters"];
                return Ok(out);
            }
            let e = family.expand(cx, n)?;
            let fixed = HashMap::new();
            let cert = Certificate::new(cx, &family, &e, &fixed, bits).map_err(setup_error)?;
            let facts = bela_core::assume::facts(&family.ratio);
            match cert.discover(
                t,
                facts.positive() == Some(true),
                facts.negative() == Some(true),
            ) {
                Ok((boxes, bounds)) => finish(
                    cx,
                    e,
                    regions::describe_inferred(cx, &family, boxes, bits)?,
                    Some(bounds),
                    bits,
                ),
                Err(miss) => Ok(failure(miss, None, false)),
            }
        }
        (None, Some(t), Some(r)) => choose_degree(cx, &family, t, r, bits),
        _ => unreachable!("checked series request shape"),
    })
}

fn choose_degree(
    c: &Context,
    f: &Family,
    target: &Target,
    region: &regions::Region,
    bits: u32,
) -> Result<Outcome> {
    let mut still_possible = false;
    let mut best: Option<(Bounds, usize)> = None;
    for n in 0..=MAX_DEGREE {
        let e = f.expand(c, n)?;
        let cert = Certificate::new(c, f, &e, &region.fixed, bits).map_err(setup_error)?;
        match cert.cover(&region.components, Some(target)) {
            Ok(bounds) if !still_possible => {
                return finish(c, e, region.description.clone(), Some(bounds), bits);
            }
            Ok(bounds) => {
                // Do not claim the lowest degree unless each smaller cut
                // actually failed the target at a point in the requested set.
                let best = finish(c, e, region.description.clone(), Some(bounds), bits)?;
                let mut out = failure_over(Miss::Undecided, Some(best.summary), region)?;
                out.summary
                    .insert_str(0, "could not certify the minimum degree; ");
                return Ok(out);
            }
            Err(Miss::PossibleZero) => return failure_over(Miss::PossibleZero, None, region),
            Err(Miss::Undecided) => still_possible = true,
            Err(Miss::Witness) => {}
        }
        if let Ok(bounds) = cert.cover(&region.components, None) {
            let metric = |b: &Bounds| {
                if target.relative {
                    b.relative.clone()
                } else {
                    Some(b.absolute.clone())
                }
            };
            if best
                .as_ref()
                .is_none_or(|(old, _)| match (metric(&bounds), metric(old)) {
                    (Some(a), Some(b)) => a.compare(&b).is_ok_and(|o| o.is_lt()),
                    (Some(_), None) => true,
                    _ => false,
                })
            {
                best = Some((bounds, n));
            }
        }
    }
    let best = best
        .map(|(bounds, n)| {
            success(c, f, n, region.description.clone(), Some(bounds), bits).map(|b| b.summary)
        })
        .transpose()?;
    failure_over(Miss::Undecided, best, region)
}

fn failure_over(miss: Miss, best: Option<String>, region: &regions::Region) -> Result<Outcome> {
    let mut out = failure(miss, best, true);
    out.summary.push_str(&format!(
        " (requested over={})",
        region.description.py_str()?
    ));
    Ok(out)
}

fn success(
    c: &Context,
    family: &Family,
    n: usize,
    over: Value,
    bounds: Option<Bounds>,
    bits: u32,
) -> Result<Outcome> {
    finish(c, family.expand(c, n)?, over, bounds, bits)
}

fn finish(
    c: &Context,
    expansion: bela_series::asymptotic::regime::Expansion,
    over: Value,
    bounds: Option<Bounds>,
    bits: u32,
) -> Result<Outcome> {
    let proved = bounds.is_some();
    let result = value::pack(c, expansion, over, bounds, bits)?;
    Ok(Outcome {
        summary: value::describe(&result)?,
        result,
        level: proved.then_some(Level::Proved),
        suggestions: vec![],
    })
}

fn failure(miss: Miss, best: Option<String>, given_region: bool) -> Outcome {
    let (mut summary, suggestions) = if miss == Miss::PossibleZero {
        (
            "cannot certify digits=: the value may be zero; use tolerance=".to_owned(),
            vec![
                "use tolerance= for an absolute error bound",
                "restrict over= to a region where the exact value is separated from zero",
            ],
        )
    } else if given_region {
        (
            "could not certify the requested accuracy on over=".to_owned(),
            vec![
                "narrow over= toward the small-ratio limit",
                "use a less demanding accuracy target",
            ],
        )
    } else {
        (
            "could not find a region meeting the requested accuracy".to_owned(),
            vec!["increase up_to=", "use a less demanding accuracy target"],
        )
    };
    if let Some(best) = best {
        summary.push_str(&format!("; best certified candidate: {best}"));
    }
    Outcome {
        result: Value::None,
        summary,
        level: Some(Level::Inconclusive),
        suggestions,
    }
}
