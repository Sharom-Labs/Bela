use std::collections::HashMap;

use bela_ball::Precision;
use bela_ball_eval::{Ball, Dyadic, evaluate_bound_at};
use bela_core::{Compound, Context, Error, Expr, Integer, Node};
use bela_series::asymptotic::regime::{
    Family,
    accuracy::{Component, setup_error},
};

use crate::{Ctx, Items, Result, Value};

pub struct Region {
    pub components: Vec<Component>,
    pub fixed: HashMap<Expr, Ball>,
    pub description: Value,
}

pub(super) fn ball_error(e: bela_ball::Error) -> Error {
    setup_error(e.into())
}

pub fn dyadic(c: &Context, x: &Dyadic) -> Result<Expr> {
    let e = x.exponent();
    if e.unsigned_abs() > u64::from(bela_ball_eval::MAX_PRECISION) {
        return Err(Error::Unsupported(
            "certified endpoint exceeds the exact output exponent budget".into(),
        )
        .into());
    }
    let n = x.coefficient();
    Ok(if e >= 0 {
        c.integer(Integer::from_big(n << e as usize))
    } else {
        c.rational(
            Integer::from_big(n.clone()),
            Integer::from_big(bela_ball_eval::Int::from(1) << (-e) as usize),
        )?
    })
}

pub(super) fn interval_boxes(
    c: &Context,
    e: &Expr,
    fixed: &HashMap<Expr, Ball>,
    scale: &Ball,
    p: Precision,
    out: &mut Vec<Component>,
) -> Result<()> {
    if out.len() >= 64 {
        return Err(
            Error::Unsupported("over= has too many region components to certify".into()).into(),
        );
    }
    let number = |x: &Expr| evaluate_bound_at(x, fixed, p.bits()).map_err(setup_error);
    let div = |b: Ball| b.div(scale, p).map_err(ball_error);
    match e.node() {
        Node::Compound(Compound::Interval | Compound::Tuple, args) if args.len() >= 2 => {
            let (a, b) = (&args[0], &args[1]);
            let (lo, hi) = (number(a)?, number(b)?);
            let (a_out, a_in) = lo.bounds().map_err(ball_error)?;
            let (b_in, b_out) = hi.bounds().map_err(ball_error)?;
            // Overlapping endpoint enclosures do not prove the interval order.
            if a != b && a_in.compare(&b_in).map_err(ball_error)?.is_gt() {
                return Err(Error::InvalidArgument(
                    "over= needs endpoints in increasing order".into(),
                )
                .into());
            }
            let outer = Ball::from_bounds(a_out, b_out).map_err(ball_error)?;
            let mut samples = Vec::new();
            if args.get(2).is_none_or(|x| *x == c.boolean(false)) {
                samples.push(div(lo)?);
            }
            if args.get(3).is_none_or(|x| *x == c.boolean(false)) {
                samples.push(div(hi)?);
            }
            if a_in.compare(&b_in).map_err(ball_error)?.is_lt() {
                samples.push(div(Ball::exact(
                    Ball::from_bounds(a_in, b_in)
                        .map_err(ball_error)?
                        .midpoint()
                        .clone(),
                ))?);
            }
            out.push(Component {
                interval: div(outer)?,
                samples,
            });
        }
        Node::Compound(Compound::FiniteSet | Compound::Union, args) => {
            for part in args.iter() {
                interval_boxes(c, part, fixed, scale, p, out)?;
            }
        }
        Node::Compound(kind, _) if kind.is_set() => {
            // For a more complicated bounded set, certify its outer hull.
            // The hull endpoints need not belong to the set, so they cannot
            // serve as counterexamples when searching for the lowest degree.
            let lo = number(&c.set_inf(e)?)?.bounds().map_err(ball_error)?.0;
            let hi = number(&c.set_sup(e)?)?.bounds().map_err(ball_error)?.1;
            out.push(Component {
                interval: div(Ball::from_bounds(lo, hi).map_err(ball_error)?)?,
                samples: vec![],
            });
        }
        _ => {
            let point = div(number(e)?)?;
            out.push(Component {
                interval: point.clone(),
                samples: vec![point],
            });
        }
    }
    Ok(())
}

pub(super) fn describe_region(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    match c.items(v)? {
        Some(Items::Sequence(xs)) if xs.len() == 2 => {
            let a = c.convert(&xs[0])?;
            let b = c.convert(&xs[1])?;
            Ok(c.core.interval(&a, &b, false, false)?)
        }
        Some(Items::Sequence(_)) => Err(Error::InvalidArgument(
            "over= needs a pair of endpoints or a set of points".into(),
        )
        .into()),
        Some(Items::Set(xs)) => Ok(c.core.finite_set(
            xs.iter().map(|x| c.convert(x)).collect::<Result<_>>()?,
            true,
        )?),
        _ => c.convert(v),
    }
}

pub fn read(c: &Ctx<'_>, f: &Family, v: &Value, bits: u32) -> Result<Region> {
    let mut fixed = HashMap::new();
    let (domain, ratio, description) = if let Some(Items::Mapping(items)) = c.items(v)? {
        let mut domain = None;
        let mut saved = Vec::new();
        for (k, v) in items {
            let key = c.convert(&k)?;
            let val = describe_region(c, &v)?;
            if key == f.small || key == f.ratio {
                if domain.replace((val.clone(), key == f.ratio)).is_some() {
                    return Err(Error::InvalidArgument(
                        "over= specifies the small quantity twice".into(),
                    )
                    .into());
                }
            } else if matches!(key.node(), Node::Symbol(_)) && !fixed.contains_key(&key) {
                let enclosures = if let Node::Compound(Compound::Interval, endpoints) = val.node() {
                    let lo = evaluate_bound_at(&endpoints[0], &HashMap::new(), bits)
                        .map_err(setup_error)?
                        .bounds()
                        .map_err(ball_error)?
                        .0;
                    let hi = evaluate_bound_at(&endpoints[1], &HashMap::new(), bits)
                        .map_err(setup_error)?
                        .bounds()
                        .map_err(ball_error)?
                        .1;
                    Ball::from_bounds(lo, hi).map_err(ball_error)?
                } else {
                    evaluate_bound_at(&val, &HashMap::new(), bits).map_err(setup_error)?
                };
                fixed.insert(key.clone(), enclosures);
            } else {
                return Err(Error::InvalidArgument(
                    "over= keys must be the ratio, small quantity or fixed symbols".into(),
                )
                .into());
            }
            saved.push((Value::Expr(key), Value::Expr(val)));
        }
        let (domain, ratio) = domain.ok_or_else(|| {
            Error::InvalidArgument("over= must include the small quantity or ratio".into())
        })?;
        (domain, ratio, Value::Dict(saved))
    } else {
        let domain = describe_region(c, v)?;
        (domain.clone(), false, Value::Expr(domain))
    };
    let coordinate = if ratio { &f.ratio } else { &f.small };
    let domain = if bela_core::build::logic::is_boolean(&domain)
        && c.core.free_symbols(&domain).iter().all(|x| x == coordinate)
        && matches!(coordinate.node(), Node::Symbol(_))
    {
        c.core.as_set(&domain)?
    } else {
        domain
    };
    let scale = if ratio {
        Ball::integer(1).map_err(ball_error)?
    } else {
        evaluate_bound_at(&f.scale, &fixed, bits).map_err(setup_error)?
    };
    let mut components = Vec::new();
    interval_boxes(
        c.core,
        &domain,
        &fixed,
        &scale,
        Precision::new(bits).map_err(ball_error)?,
        &mut components,
    )?;
    // Witnesses must not claim a failure for a varying fixed parameter just
    // from the outward hull of that parameter. The residual enclosure at a
    // witness is valid for the whole hull, so a separated lower bound still
    // proves failure for admissible values of the fixed parameter.
    Ok(Region {
        components,
        fixed,
        description,
    })
}

pub fn describe_inferred(c: &Context, f: &Family, boxes: Vec<Ball>, bits: u32) -> Result<Value> {
    let scale = evaluate_bound_at(&f.scale, &HashMap::new(), bits).map_err(setup_error)?;
    let flip = scale
        .bounds()
        .map_err(ball_error)?
        .1
        .compare(&Dyadic::integer(0).map_err(ball_error)?)
        .map_err(ball_error)?
        .is_lt();
    if scale
        .abs()
        .map_err(ball_error)?
        .bounds()
        .map_err(ball_error)?
        .0
        .is_zero()
    {
        return Err(Error::InvalidArgument("the reference scale may be zero".into()).into());
    }
    let mut set = None;
    for b in boxes {
        let (mut a, mut z) = b.bounds().map_err(ball_error)?;
        if flip {
            std::mem::swap(&mut a, &mut z);
        }
        let a = c.mul([dyadic(c, &a)?, f.scale.clone()])?;
        let z = c.mul([dyadic(c, &z)?, f.scale.clone()])?;
        let piece = c.interval(&a, &z, false, false)?;
        set = Some(match set {
            Some(old) => c.union2(&old, &piece)?,
            None => piece,
        });
    }
    Ok(set.map_or(Value::None, Value::Expr))
}
