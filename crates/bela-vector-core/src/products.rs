//! Coordinate-free product rules and concrete reductions.
use super::*;
use bela_core::{Func, Special};

pub fn dot(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    contraction(c, a, b, false)
}

pub fn inner(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    contraction(c, a, b, true)
}

fn contraction(c: &Context, a: &Expr, b: &Expr, conjugate: bool) -> Result<Expr> {
    same_vectors(c, a, b)?;
    let a = transforms::covector_source(a).unwrap_or(a);
    let b = transforms::covector_source(b).unwrap_or(b);
    if let (Some((Head::FrameAxis, [_, f, i])), Some((Head::FrameAxis, [_, g, j]))) =
        (parts(a), parts(b))
        && f == g
        && !conditional(f)
    {
        return Ok(c.int(i64::from(i == j)));
    }
    if let (Some((Head::RotatedVector, [_, r, u])), Some((Head::RotatedVector, [_, s, v]))) =
        (parts(a), parts(b))
        && r == s
        && !conditional(r)
    {
        return contraction(c, u, v, conjugate);
    }
    if let (Some(xs), Some(ys)) = (cartesian(a), cartesian(b)) {
        return coordinate_dot(c, xs, ys, conjugate);
    }
    if concrete_product(a) && concrete_product(b) {
        return coordinate_dot(c, &components(c, a)?, &components(c, b)?, conjugate);
    }
    let conjugate = conjugate && !real(a);
    if a == b
        && let Some((Head::Normalize, [_, source])) = parts(a)
        && (conjugate || real(source))
    {
        return components::guarded(c, &c.one(), &norm(c, source, &c.int(2))?);
    }
    if a == b && unit(a) {
        return Ok(c.one());
    }
    if !conjugate {
        // Canonicalize the scalar triple product, including its sign, without
        // constructing components. Do not rotate a complex Hermitian product.
        if let Some((u, v)) = cross_factors(b) {
            return triple(c, a, u, v);
        }
        if let Some((u, v)) = cross_factors(a) {
            return triple(c, b, u, v);
        }
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        return Ok(make(c, Head::Dot, vec![a.clone(), b.clone()]));
    }
    Ok(make(c, Head::Inner, vec![a.clone(), b.clone()]))
}

fn concrete_product(e: &Expr) -> bool {
    match parts(e) {
        Some((Head::Vector, _)) => true,
        Some((Head::Scale, [_, k, b])) if k.as_number().is_some() => concrete_product(b),
        Some((Head::CrossDual | Head::ExteriorDual, [_, b])) => concrete_product(b),
        Some((Head::Wedge, [_, a, b])) => cartesian(a).is_some() && cartesian(b).is_some(),
        _ => false,
    }
}

fn triple(c: &Context, a: &Expr, b: &Expr, d: &Expr) -> Result<Expr> {
    let mut sorted = [a, b, d];
    let mut odd = false;
    for (i, j) in [(0, 1), (1, 2), (0, 1)] {
        if sorted[i] > sorted[j] {
            sorted.swap(i, j);
            odd = !odd;
        }
    }
    let [a, b, d] = sorted;
    if (a == b || b == d) && ![a, b, d].iter().any(|v| conditional(v)) {
        return Ok(c.zero());
    }
    let v = dual(c, &wedge(c, b, d)?)?;
    let value = make(c, Head::Dot, vec![a.clone(), v]);
    if odd { c.neg(&value) } else { Ok(value) }
}

pub(super) fn coordinate_dot(
    c: &Context,
    xs: &[Expr],
    ys: &[Expr],
    conjugate: bool,
) -> Result<Expr> {
    let terms = xs
        .iter()
        .zip(ys)
        .map(|(x, y)| {
            let x = if conjugate {
                c.func(Func::Conjugate, &[x.clone()])?
            } else {
                x.clone()
            };
            c.mul([x, y.clone()])
        })
        .collect::<Result<Vec<_>>>()?;
    c.add(terms)
}

pub fn wedge(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    let n = same_vectors(c, a, b)?;
    Ok(sized(c, Head::Wedge, n, [a.clone(), b.clone()]))
}

/// Exterior degree in the standard, oriented Euclidean basis.
pub fn grade(e: &Expr) -> Result<usize> {
    match parts(e) {
        Some((Head::Wedge, _)) => Ok(2),
        Some((Head::ExteriorDual, _)) => Ok(dimension(e)? - 2),
        _ => Err(Error::Type("expected an exterior value".into())),
    }
}

pub fn dual(c: &Context, b: &Expr) -> Result<Expr> {
    c.check_owned(b)?;
    match parts(b) {
        Some((Head::Wedge, [_, u, v])) => match dimension(b)? {
            1 => Err(Error::Shape(
                "a Hodge dual of grade 2 needs dimension at least 2".into(),
            )),
            2 => component(c, b, 0),
            3 if u == v && !conditional(u) => filled(c, &c.zero(), 3),
            // Held even when the components are known: an affine map sends a
            // dual by its cofactor matrix, not as an ordinary vector, so
            // `X.cross(Y)` is not interchangeable with `Z`.
            3 => Ok(sized(c, Head::CrossDual, 3, [b.clone()])),
            n => Ok(sized(c, Head::ExteriorDual, n, [b.clone()])),
        },
        // For the dual of a bivector the double-dual sign is
        // (-1)^(2*(n-2)), which is always positive.
        Some((Head::ExteriorDual, [_, source])) => Ok(source.clone()),
        _ => Err(Error::Type(
            "dual expects a bivector or its exterior dual".into(),
        )),
    }
}

fn cross_factors(v: &Expr) -> Option<(&Expr, &Expr)> {
    let (Head::CrossDual, [_, blade]) = parts(v)? else {
        return None;
    };
    let (Head::Wedge, [_, a, b]) = parts(blade)? else {
        return None;
    };
    Some((a, b))
}

pub fn cross(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if same_vectors(c, a, b)? != 3 {
        return Err(Error::Shape(
            "cross requires dimension 3; use u.wedge(v) in other dimensions".into(),
        ));
    }
    if a == b && !conditional(a) {
        return filled(c, &c.zero(), 3);
    }
    if let Some((u, v)) = cross_factors(b) {
        // BAC−CAB, valid also for bilinear complex cross and dot.
        return sub(
            c,
            &scale(c, &dot(c, a, v)?, u)?,
            &scale(c, &dot(c, a, u)?, v)?,
        );
    }
    dual(c, &wedge(c, a, b)?)
}

pub fn norm(c: &Context, v: &Expr, p: &Expr) -> Result<Expr> {
    c.check_owned(v)?;
    scalar(c, p)?;
    let v = transforms::covector_source(v).unwrap_or(v);
    let exterior = matches!(parts(v), Some((Head::Wedge | Head::ExteriorDual, _)));
    if !exterior {
        expect_vector(v)?;
    }
    let two = p == &c.int(2);
    let maximum = matches!(p.node(), Node::Special(Special::Infinity));
    if !two
        && !maximum
        && (ask(p, Fact::Real) != Some(true)
            || ask(&c.sub(p, &c.one())?, Fact::Nonnegative) != Some(true))
    {
        return Err(Error::InvalidArgument(
            "norm requires a real p >= 1 or oo".into(),
        ));
    }
    if two && unit(v) {
        return Ok(c.one());
    }
    if let Some(xs) = cartesian(v) {
        return coordinate_norm(c, xs, p);
    }
    if concrete_product(v) {
        return coordinate_norm(c, &components(c, v)?, p);
    }
    if two && let Some((Head::Normalize, [_, source])) = parts(v) {
        return components::guarded(c, &c.one(), &norm(c, source, p)?);
    }
    if two && !exterior && !conditional(v) {
        // Keep abstract magnitudes scalar rather than expanding them into
        // components; this also preserves the Hermitian convention.
        return c.sqrt(&inner(c, v, v)?);
    }
    Ok(make(c, Head::Norm, vec![v.clone(), p.clone()]))
}

pub(super) fn coordinate_norm(c: &Context, xs: &[Expr], p: &Expr) -> Result<Expr> {
    if xs.is_empty() {
        return Ok(c.zero());
    }
    if p == &c.int(2) {
        return c.sqrt(&coordinate_dot(c, xs, xs, true)?);
    }
    let abs = xs
        .iter()
        .map(|x| c.func(Func::Abs, &[x.clone()]))
        .collect::<Result<Vec<_>>>()?;
    if matches!(p.node(), Node::Special(Special::Infinity)) {
        return c.func(Func::Max, &abs);
    }
    let sum = c.add(
        abs.iter()
            .map(|x| c.pow(x, p))
            .collect::<Result<Vec<_>>>()?,
    )?;
    c.pow(&sum, &c.div(&c.one(), p)?)
}

pub fn distance(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if !(is_point(a) && is_point(b)) {
        return Err(Error::Type("distance expects two points".into()));
    }
    norm(c, &sub(c, a, b)?, &c.int(2))
}
