//! Optics on real directions in a common Euclidean frame.
use super::*;
use rotation::{nonzero, real_conditions};

struct Incidence {
    direction: Vec<Expr>,
    normal: Vec<Expr>,
    along: Expr,
    guard: Expr,
}

impl Incidence {
    fn new(c: &Context, d: &Expr, n: &Expr) -> Result<Self> {
        same_vectors(c, d, n)?;
        if transforms::is_covector(d) {
            return Err(Error::Type(
                "incident direction must be a vector, not a covector".into(),
            ));
        }
        // Components express both operands in world coordinates, also when
        // a plane supplies its normal as a covector.
        let direction = components(c, d)?;
        let normal = components(c, n)?;
        let mut conditions = Vec::new();
        for (value, xs) in [(d, &direction), (n, &normal)] {
            conditions.extend(holes(c, value)?);
            conditions.extend(real_conditions(c, xs)?);
            conditions.push(nonzero(c, &rotation::norm_squared(c, xs)?)?);
        }
        let guard = c.and_or(true, conditions)?;
        if guard == c.boolean(false) {
            return Err(Error::InvalidArgument(
                "optics requires a real, nonzero direction and normal".into(),
            ));
        }
        let length = c.sqrt(&rotation::norm_squared(c, &normal)?)?;
        let normal = normal
            .iter()
            .map(|x| c.div(x, &length))
            .collect::<Result<Vec<_>>>()?;
        let along = products::coordinate_dot(c, &direction, &normal, false)?;
        Ok(Self {
            direction,
            normal,
            along,
            guard,
        })
    }

    fn tangent(&self, c: &Context) -> Result<Vec<Expr>> {
        self.direction
            .iter()
            .zip(&self.normal)
            .map(|(d, n)| c.sub(d, &c.mul([self.along.clone(), n.clone()])?))
            .collect()
    }
}

pub fn reflect(c: &Context, d: &Expr, n: &Expr) -> Result<Expr> {
    let incident = Incidence::new(c, d, n)?;
    // Reversing the normal reverses the projection coefficient too, so
    // reflection does not need to choose the sign explicitly.
    let doubled = c.mul([c.int(2), incident.along])?;
    let xs = incident
        .direction
        .iter()
        .zip(incident.normal)
        .map(|(d, n)| c.sub(d, &c.mul([doubled.clone(), n])?))
        .collect::<Result<_>>()?;
    transforms::guard_spatial(c, &vector(c, xs)?, &incident.guard)
}

pub enum Refraction {
    Transmitted(Expr),
    TotalInternalReflection,
}

pub fn refract(c: &Context, d: &Expr, n: &Expr, from: &Expr, to: &Expr) -> Result<Refraction> {
    let incident = Incidence::new(c, d, n)?;
    let mut conditions = vec![incident.guard.clone()];
    for index in [from, to] {
        conditions.extend(holes(c, index)?);
        conditions.extend(real_conditions(c, std::slice::from_ref(index))?);
        if ask(index, Fact::Real) == Some(false) {
            return Err(Error::InvalidArgument(
                "refractive indices must be positive real numbers".into(),
            ));
        }
        conditions.push(c.relational(Compound::StrictGreaterThan, index, &c.zero())?);
    }
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "refractive indices must be positive real numbers".into(),
        ));
    }
    if from == to || rotation::predicate(c, Compound::Equality, from, to)? == c.boolean(true) {
        return Ok(Refraction::Transmitted(transforms::guard_spatial(
            c, d, &guard,
        )?));
    }
    let ratio = c.div(from, to)?;
    let tangent = incident
        .tangent(c)?
        .into_iter()
        .map(|x| c.mul([ratio.clone(), x]))
        .collect::<Result<Vec<_>>>()?;
    // Snell's law scales the tangent by from/to. Complete it to the
    // original direction's length in the outgoing half-space.
    let radicand = c.sub(
        &rotation::norm_squared(c, &incident.direction)?,
        &rotation::norm_squared(c, &tangent)?,
    )?;
    let transmit = c.relational(Compound::GreaterThan, &radicand, &c.zero())?;
    if transmit == c.boolean(false) {
        return Ok(Refraction::TotalInternalReflection);
    }
    let root = c.sqrt(&radicand)?;
    // Flip the supplied normal if it points along the incident ray.
    // At grazing incidence the supplied normal breaks the orientation tie.
    let flip = c.relational(Compound::StrictGreaterThan, &incident.along, &c.zero())?;
    let along = c.piecewise(
        vec![(root.clone(), flip), (c.neg(&root)?, c.boolean(true))],
        true,
    );
    let xs = tangent
        .into_iter()
        .zip(incident.normal)
        .map(|(t, n)| c.add([t, c.mul([along.clone(), n])?]))
        .collect::<Result<_>>()?;
    let guard = c.and_or(true, vec![guard, transmit])?;
    Ok(Refraction::Transmitted(transforms::guard_spatial(
        c,
        &vector(c, xs)?,
        &guard,
    )?))
}
