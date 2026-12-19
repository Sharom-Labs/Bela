//! A forward ray in affine space. Keep its original direction magnitude so
//! that parameter and distance can be distinct coordinates along the ray.
use super::*;

pub enum Heading<'a> {
    Direction(&'a Expr),
    Toward(&'a Expr),
}

pub fn ray(c: &Context, origin: &Expr, heading: Heading<'_>) -> Result<Expr> {
    c.check_owned(origin)?;
    if !is_point(origin) {
        return Err(Error::Type("ray origin must be an affine point".into()));
    }
    let direction = match heading {
        Heading::Direction(d) => d.clone(),
        Heading::Toward(p) if is_point(p) => sub(c, p, origin)?,
        Heading::Toward(_) => return Err(Error::Type("toward must be an affine point".into())),
    };
    c.check_owned(&direction)?;
    same_dimension(dimension(origin)?, expect_vector(&direction)?)?;
    if transforms::is_covector(&direction) {
        return Err(Error::Type(
            "ray direction must be a vector, not a covector".into(),
        ));
    }
    frames::check_pair(origin, &direction)?;
    let mut conditions = vec![];
    for spatial in [origin, &direction] {
        conditions.extend(holes(c, spatial)?);
        if !real(spatial) {
            conditions.extend(rotation::real_conditions(c, &components(c, spatial)?)?);
        }
    }
    let length = norm(c, &direction, &c.int(2))?;
    conditions.push(rotation::nonzero(c, &length)?);
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "ray requires a real origin and a real, nonzero direction".into(),
        ));
    }
    guarded_ray(c, origin, &direction, guard)
}

fn guarded_ray(c: &Context, origin: &Expr, direction: &Expr, guard: Expr) -> Result<Expr> {
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "ray domain condition is false".into(),
        ));
    }
    Ok(make(
        c,
        Head::Ray,
        vec![origin.clone(), direction.clone(), guard],
    ))
}

pub(super) fn data(value: &Expr) -> Result<(&Expr, &Expr, &Expr)> {
    match parts(value) {
        Some((Head::Ray, [origin, direction, guard])) => Ok((origin, direction, guard)),
        _ => Err(Error::Type("expected a ray".into())),
    }
}

pub(super) fn rebuild(c: &Context, origin: &Expr, direction: &Expr, guard: &Expr) -> Result<Expr> {
    let new = ray(c, origin, Heading::Direction(direction))?;
    let (_, _, condition) = data(&new)?;
    guarded_ray(
        c,
        origin,
        direction,
        c.and_or(true, vec![guard.clone(), condition.clone()])?,
    )
}

pub fn origin(c: &Context, value: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (p, _, guard) = data(value)?;
    transforms::guard_spatial(c, p, guard)
}

pub fn direction(c: &Context, value: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (_, d, guard) = data(value)?;
    transforms::guard_spatial(c, d, guard)
}

pub fn at_parameter(c: &Context, value: &Expr, t: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (p, d, guard) = data(value)?;
    let mut conditions = rotation::real_conditions(c, std::slice::from_ref(t))?;
    conditions.push(guard.clone());
    let guard = c.and_or(true, conditions)?;
    transforms::guard_spatial(c, &add(c, p, &scale(c, t, d)?)?, &guard)
}

pub fn at_distance(c: &Context, value: &Expr, s: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (p, d, guard) = data(value)?;
    let mut conditions = rotation::real_conditions(c, std::slice::from_ref(s))?;
    conditions.push(guard.clone());
    conditions.push(rotation::predicate(c, Compound::GreaterThan, s, &c.zero())?);
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "ray distance must be nonnegative and real".into(),
        ));
    }
    transforms::guard_spatial(c, &add(c, p, &scale(c, s, &normalize(c, d)?)?)?, &guard)
}

pub fn normalized(c: &Context, value: &Expr) -> Result<Expr> {
    c.check_owned(value)?;
    let (p, d, guard) = data(value)?;
    if direction_is_unit(c, value)? == Some(true) {
        return Ok(value.clone());
    }
    guarded_ray(c, p, &normalize(c, d)?, guard.clone())
}

/// Whether the original (not normalized) direction has length one.
pub fn direction_is_unit(c: &Context, value: &Expr) -> Result<Option<bool>> {
    c.check_owned(value)?;
    let (_, direction, _) = data(value)?;
    if matches!(parts(direction), Some((Head::Normalize, _))) {
        return Ok(Some(true));
    }
    let length = norm(c, direction, &c.int(2))?;
    let p = rotation::predicate(c, Compound::Equality, &length, &c.one())?;
    Ok(match p.node() {
        Node::Special(bela_core::Special::True) => Some(true),
        Node::Special(bela_core::Special::False) => Some(false),
        _ => None,
    })
}

pub(super) fn map(
    c: &Context,
    value: &Expr,
    apply: impl Fn(&Expr) -> Result<Expr>,
) -> Result<Expr> {
    let (p, d, guard) = data(value)?;
    rebuild(c, &apply(p)?, &apply(d)?, guard)
}

pub(super) fn contains(c: &Context, value: &Expr, item: &Expr) -> Result<Option<bool>> {
    let (p, d, guard) = data(value)?;
    if !is_point(item) || dimension(item)? != dimension(p)? {
        return Ok(Some(false));
    }
    if *guard != c.boolean(true) || conditional(item) {
        return Ok(None);
    }
    let delta = sub(c, item, p)?;
    let length_sq = dot(c, d, d)?;
    if rotation::nonzero(c, &length_sq)? != c.boolean(true) {
        return Ok(None);
    }
    let t = c.div(&dot(c, &delta, d)?, &length_sq)?;
    let parallel = sub(c, &delta, &scale(c, &t, d)?)?;
    let mut conditions = vec![rotation::predicate(
        c,
        Compound::GreaterThan,
        &t,
        &c.zero(),
    )?];
    for x in components(c, &parallel)? {
        conditions.push(rotation::predicate(c, Compound::Equality, &x, &c.zero())?);
    }
    Ok(match c.and_or(true, conditions)?.node() {
        Node::Special(bela_core::Special::True) => Some(true),
        Node::Special(bela_core::Special::False) => Some(false),
        _ => None,
    })
}

#[cfg(test)]
mod tests;
