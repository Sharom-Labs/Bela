//! Read the existing over= mapping for an independent joint box, then use
//! the Rust joint Taylor and interval certificates for the series request.
use std::collections::{HashMap, HashSet};

use bela_ball::{Ball, Dyadic, Precision};
use bela_ball_eval::evaluate_bound_at;
use bela_core::assume::facts;
use bela_core::{Context, Error, Expr, Node};
use bela_series::asymptotic::regime::{
    accuracy::{Component, Miss, Target, setup_error},
    multiple::{Multiple, accuracy::Certificate},
};

use super::{
    Outcome, failure, finish,
    regions::{ball_error, describe_region, dyadic, interval_boxes},
};
use crate::{Ctx, Items, Result, Value};

const MAX_BOXES: usize = 64;

struct Region {
    pieces: Vec<Vec<Component>>,
    fixed: HashMap<Expr, Ball>,
    description: Value,
}

fn combined_boxes(components: Vec<Vec<Component>>) -> Result<Vec<Vec<Component>>> {
    let mut pieces = vec![vec![]];
    for axis in components {
        if axis.is_empty() || axis.len() * pieces.len() > MAX_BOXES {
            return Err(Error::Unsupported(
                "joint over= has an empty axis or too many component boxes".into(),
            )
            .into());
        }
        pieces = pieces
            .into_iter()
            .flat_map(|prefix| {
                axis.iter().map(move |a| {
                    let mut part = prefix.clone();
                    part.push(a.clone());
                    part
                })
            })
            .collect();
    }
    Ok(pieces)
}

fn nonzero_scale(scale: &Ball) -> Result<()> {
    if scale
        .abs()
        .map_err(ball_error)?
        .bounds()
        .map_err(ball_error)?
        .0
        .is_zero()
    {
        return Err(Error::InvalidArgument("a reference in joint over= may be zero".into()).into());
    }
    Ok(())
}

fn read(c: &Ctx<'_>, f: &Multiple, over: &Value, bits: u32) -> Result<Region> {
    let Some(Items::Mapping(items)) = c.items(over)? else {
        return Err(Error::Unsupported("joint over= needs a mapping with a separate domain for each small quantity or ratio; a coupled region is not yet certified".into()).into());
    };
    let p = Precision::new(bits).map_err(ball_error)?;
    let one = Ball::integer(1).map_err(ball_error)?;
    let mut keys = HashSet::new();
    let mut saved = Vec::new();
    let mut domains = vec![None; f.axes.len()];
    let mut fixed = HashMap::new();
    for (k, v) in items {
        let key = c.convert(&k)?;
        if !keys.insert(key.clone()) {
            return Err(Error::InvalidArgument("a joint over= key is repeated".into()).into());
        }
        let val = describe_region(c, &v)?;
        if let Some(i) = f.axes.iter().position(|a| a.small == key || a.ratio == key) {
            if domains[i]
                .replace((val.clone(), f.axes[i].small != key))
                .is_some()
            {
                return Err(Error::InvalidArgument(
                    "specify each small quantity or its ratio only once in over=".into(),
                )
                .into());
            }
        } else if matches!(key.node(), Node::Symbol(_)) {
            let mut parts = Vec::new();
            interval_boxes(c.core, &val, &HashMap::new(), &one, p, &mut parts)?;
            let mut hull: Option<(Dyadic, Dyadic)> = None;
            for part in parts {
                let (lo, hi) = part.interval.bounds().map_err(ball_error)?;
                hull = Some(match hull {
                    Some((a, b)) => (
                        if lo.compare(&a).map_err(ball_error)?.is_lt() {
                            lo
                        } else {
                            a
                        },
                        if hi.compare(&b).map_err(ball_error)?.is_gt() {
                            hi
                        } else {
                            b
                        },
                    ),
                    None => (lo, hi),
                });
            }
            let (lo, hi) = hull.ok_or_else(|| {
                Error::InvalidArgument("a fixed binding in joint over= is empty".into())
            })?;
            fixed.insert(key.clone(), Ball::from_bounds(lo, hi).map_err(ball_error)?);
        } else {
            return Err(Error::InvalidArgument(
                "joint over= keys must be small quantities, their ratios or fixed symbols".into(),
            )
            .into());
        }
        saved.push((Value::Expr(key), Value::Expr(val)));
    }
    let mut axes = Vec::new();
    for (a, domain) in f.axes.iter().zip(domains) {
        let (mut domain, ratio) = domain.ok_or_else(|| {
            Error::InvalidArgument("joint over= must specify every small quantity or ratio".into())
        })?;
        let coordinate = if ratio { &a.ratio } else { &a.small };
        if bela_core::build::logic::is_boolean(&domain)
            && c.core.free_symbols(&domain).iter().all(|x| x == coordinate)
            && matches!(coordinate.node(), Node::Symbol(_))
        {
            domain = c.core.as_set(&domain)?;
        }
        let scale = evaluate_bound_at(&a.scale, &fixed, bits).map_err(setup_error)?;
        nonzero_scale(&scale)?;
        let mut parts = Vec::new();
        interval_boxes(c.core, &domain, &fixed, &one, p, &mut parts)?;
        if ratio {
            // Bind the original small quantity, not a canonicalized DAG.
            // The outward product also covers any correlation with a fixed
            // parameter used as scale, without asserting independence.
            for part in &mut parts {
                part.interval = part.interval.mul(&scale, p).map_err(ball_error)?;
                for v in &mut part.samples {
                    *v = v.mul(&scale, p).map_err(ball_error)?;
                }
            }
        }
        axes.push(parts);
    }
    Ok(Region {
        pieces: combined_boxes(axes)?,
        fixed,
        description: Value::Dict(saved),
    })
}

pub(super) fn solve(
    c: &Ctx<'_>,
    f: &Multiple,
    degree: Option<usize>,
    target: Option<&Target>,
    over: Option<&Value>,
    bits: u32,
) -> Result<Outcome> {
    let region = over.map(|v| read(c, f, v, bits)).transpose()?;
    let cx = c.core;
    c.detached(|| match (degree, target, region.as_ref()) {
        (Some(n), None, None) => finish(cx, f.expand(cx, n)?, Value::None, None, bits),
        (Some(n), None, Some(r)) => {
            let e = f.expand(cx, n)?;
            let cert = Certificate::new(cx, f, &e, &r.fixed, bits).map_err(setup_error)?;
            match cert.cover(&r.pieces, None) {
                Ok(b) => finish(cx, e, r.description.clone(), Some(b), bits),
                Err(miss) => Ok(failure(miss, None, true)),
            }
        }
        (Some(n), Some(t), None) => discover(cx, f, n, t, bits),
        (None, Some(t), Some(r)) => {
            let mut inconclusive = false;
            for n in 0..=f.max_degree() {
                let e = f.expand(cx, n)?;
                let cert = Certificate::new(cx, f, &e, &r.fixed, bits).map_err(setup_error)?;
                match cert.cover(&r.pieces, Some(t)) {
                    Ok(b) if !inconclusive => {
                        return finish(cx, e, r.description.clone(), Some(b), bits);
                    }
                    Ok(b) => {
                        let best = finish(cx, e, r.description.clone(), Some(b), bits)?;
                        let mut out = failure(Miss::Undecided, Some(best.summary), true);
                        out.summary
                            .insert_str(0, "could not certify the minimum degree; ");
                        return Ok(out);
                    }
                    Err(Miss::PossibleZero) => return Ok(failure(Miss::PossibleZero, None, true)),
                    Err(Miss::Undecided) => inconclusive = true,
                    Err(Miss::Witness) => {}
                }
            }
            Ok(failure(Miss::Undecided, None, true))
        }
        _ => unreachable!("validated series request shape"),
    })
}

fn discover(c: &Context, f: &Multiple, n: usize, target: &Target, bits: u32) -> Result<Outcome> {
    let fixed = HashMap::new();
    if c.free_symbols(f.source())
        .iter()
        .any(|x| f.axes.iter().all(|a| a.small != *x))
        || f.axes.iter().any(|a| !c.free_symbols(&a.scale).is_empty())
    {
        let mut out = failure(Miss::Undecided, None, false);
        out.summary = "cannot infer a joint region without values for the fixed parameters".into();
        out.suggestions = vec![
            "give over= with a separate domain per small quantity and numerical values for the fixed parameters",
        ];
        return Ok(out);
    }
    let e = f.expand(c, n)?;
    let cert = Certificate::new(c, f, &e, &fixed, bits).map_err(setup_error)?;
    let scales = f
        .axes
        .iter()
        .map(|a| {
            let scale = evaluate_bound_at(&a.scale, &fixed, bits).map_err(setup_error)?;
            nonzero_scale(&scale)?;
            Ok(scale)
        })
        .collect::<Result<Vec<_>>>()?;
    let p = Precision::new(bits).map_err(ball_error)?;
    let zero = Dyadic::integer(0).map_err(ball_error)?;
    let mut miss = Miss::Undecided;
    for exp in std::iter::successors(Some(0i64), |&ex| Some((2 * ex).max(1)))
        .take_while(|&ex| ex <= i64::from(bits) * 2)
    {
        let mut mapping = Vec::new();
        let mut pieces = Vec::new();
        for (a, scale) in f.axes.iter().zip(&scales) {
            let signs = facts(&a.ratio);
            let lo = if signs.positive() == Some(true) {
                zero.clone()
            } else {
                Dyadic::new((-1).into(), -exp).map_err(ball_error)?
            };
            let hi = if signs.negative() == Some(true) {
                zero.clone()
            } else {
                Dyadic::new(1.into(), -exp).map_err(ball_error)?
            };
            let domain = c.interval(&dyadic(c, &lo)?, &dyadic(c, &hi)?, false, false)?;
            mapping.push((Value::Expr(a.ratio.clone()), Value::Expr(domain)));
            let interval = Ball::from_bounds(lo, hi)
                .map_err(ball_error)?
                .mul(scale, p)
                .map_err(ball_error)?;
            pieces.push(Component {
                interval,
                samples: vec![],
            });
        }
        match cert.cover(&[pieces], Some(target)) {
            Ok(b) => return finish(c, e, Value::Dict(mapping), Some(b), bits),
            Err(Miss::PossibleZero) => miss = Miss::PossibleZero,
            Err(_) => {}
        }
    }
    Ok(failure(miss, None, false))
}
