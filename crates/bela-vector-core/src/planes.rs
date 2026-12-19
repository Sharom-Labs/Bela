//! Oriented affine hyperplanes. A normal is a covector so mapping the
//! plane transports its defining linear equation, not just a direction.
use super::*;

fn data(value: &Expr) -> Result<(&Expr, &Expr, &Expr)> {
    match parts(value) {
        Some((Head::Plane, [p, n, guard])) => Ok((p, n, guard)),
        _ => Err(Error::Type("expected a plane".into())),
    }
}

fn point_dimension(c: &Context, p: &Expr) -> Result<usize> {
    c.check_owned(p)?;
    if !is_point(p) {
        return Err(Error::Type("expected an affine point".into()));
    }
    dimension(p)
}

fn conditions(c: &Context, spatial: &Expr, checks: &mut Vec<Expr>) -> Result<()> {
    checks.extend(holes(c, spatial)?);
    if !real(spatial) {
        checks.extend(rotation::real_conditions(c, &components(c, spatial)?)?);
    }
    Ok(())
}

pub fn plane(c: &Context, p: &Expr, n: &Expr) -> Result<Expr> {
    rebuild(c, p, n, &c.boolean(true))
}

pub(super) fn rebuild(c: &Context, p: &Expr, n: &Expr, guard: &Expr) -> Result<Expr> {
    c.check_owned(n)?;
    same_dimension(point_dimension(c, p)?, expect_vector(n)?)?;
    frames::check_pair(p, n)?;
    let n = transforms::covector(c, n)?;
    let mut checks = vec![
        guard.clone(),
        rotation::nonzero(c, &norm(c, &n, &c.int(2))?)?,
    ];
    conditions(c, p, &mut checks)?;
    conditions(c, &n, &mut checks)?;
    let guard = c.and_or(true, checks)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "plane requires a real point and a real, nonzero normal".into(),
        ));
    }
    Ok(make(c, Head::Plane, vec![p.clone(), n, guard]))
}

pub fn through(c: &Context, a: &Expr, b: &Expr, p: &Expr) -> Result<Expr> {
    for x in [a, b, p] {
        same_dimension(3, point_dimension(c, x)?)?;
    }
    plane(c, a, &cross(c, &sub(c, b, a)?, &sub(c, p, a)?)?)
}

pub fn normal(c: &Context, value: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (_, n, guard) = data(value)?;
    transforms::guard_spatial(c, n, guard)
}

pub fn signed_distance(c: &Context, value: &Expr, q: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (p, n, guard) = data(value)?;
    point_dimension(c, q)?;
    let mut checks = vec![guard.clone()];
    conditions(c, q, &mut checks)?;
    let numerator = dot(c, n, &sub(c, q, p)?)?;
    let denominator = norm(c, n, &c.int(2))?;
    rotation::guard_value(
        c,
        &c.div(&numerator, &denominator)?,
        &c.and_or(true, checks)?,
    )
}

pub(super) fn map(
    c: &Context,
    value: &Expr,
    apply: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    let (p, n, guard) = data(value)?;
    rebuild(c, &apply(p)?, &apply(n)?, guard)
}

pub(super) fn contains(c: &Context, value: &Expr, q: &Expr) -> Result<Option<bool>> {
    let (p, n, guard) = data(value)?;
    if !is_point(q) || dimension(q)? != dimension(p)? {
        return Ok(Some(false));
    }
    if *guard != c.boolean(true) || conditional(q) || !real(q) {
        return Ok(None);
    }
    let offset = dot(c, n, &sub(c, q, p)?)?;
    let p = rotation::predicate(c, Compound::Equality, &offset, &c.zero())?;
    Ok(match p.node() {
        Node::Special(bela_core::Special::True) => Some(true),
        Node::Special(bela_core::Special::False) => Some(false),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
