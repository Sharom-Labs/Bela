//! Invertible scales with an optional fixed point. A scale changes points
//! around that point, but changes directions and covectors only linearly.
use super::*;
use bela_core::{matrix_data::Matrix, matrix_node::from_matrix};

pub enum Factors<'a> {
    Uniform(&'a Expr),
    PerAxis(&'a [Expr]),
}

fn validate_factors(c: &Context, factors: &[Expr]) -> Result<Vec<Expr>> {
    let mut conditions = rotation::real_conditions(c, factors)?;
    for factor in factors {
        let condition = rotation::nonzero(c, factor)?;
        if condition == c.boolean(false) {
            return Err(Error::InvalidArgument(
                "scaling factors must be nonzero".into(),
            ));
        }
        conditions.push(condition);
    }
    Ok(conditions)
}

fn fixed_point(c: &Context, about: Option<&Expr>, n: usize) -> Result<(Vec<Expr>, Vec<Expr>)> {
    match about {
        Some(p) if is_point(p) => {
            same_dimension(n, dimension(p)?)?;
            let xs = components(c, p)?;
            let mut conditions = rotation::real_conditions(c, &xs)?;
            conditions.extend(holes(c, p)?);
            Ok((xs, conditions))
        }
        Some(_) => Err(Error::Type("about must be an affine point".into())),
        None => Ok((vec![c.zero(); n], vec![])),
    }
}

fn all_one(c: &Context, factors: &[Expr]) -> Result<bool> {
    for factor in factors {
        if rotation::predicate(c, Compound::Equality, factor, &c.one())? != c.boolean(true) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn finish(
    c: &Context,
    m: &Matrix,
    about: Option<&Expr>,
    identity: bool,
    mut conditions: Vec<Expr>,
) -> Result<Expr> {
    let n = m.rows;
    let (origin, checks) = fixed_point(c, about, n)?;
    conditions.extend(checks);
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "scaling requires finite real factors and a real fixed point".into(),
        ));
    }
    if identity {
        return transforms::guard_transform(c, &rotation::identity(c, n)?, &guard);
    }
    let translation = m
        .data
        .chunks_exact(n)
        .zip(&origin)
        .map(|(row, p)| c.sub(p, &products::coordinate_dot(c, row, &origin, false)?))
        .collect::<Result<Vec<_>>>()?;
    let shift = vector(c, translation)?;
    // Invertibility is already proved under the factor conditions. Do not
    // expand and re-check a symbolic determinant after a basis change.
    transforms::guard_transform(
        c,
        &sized(c, Head::Affine, n, [from_matrix(c, m), shift]),
        &guard,
    )
}

pub fn scaling(
    c: &Context,
    factors: Factors<'_>,
    frame: Option<&Expr>,
    about: Option<&Expr>,
) -> Result<Expr> {
    if let Some(f) = frame {
        c.check_owned(f)?;
        if !frames::is_frame(f) {
            return Err(Error::Type("frame must be a Frame".into()));
        }
    }
    let (factors, per_axis) = match factors {
        Factors::Uniform(k) => (std::slice::from_ref(k), false),
        Factors::PerAxis(ks) => {
            same_dimension(3, ks.len())?;
            (ks, true)
        }
    };
    let mut conditions = validate_factors(c, factors)?;
    if let Some(f) = frame {
        conditions.extend(holes(c, f)?);
    }
    let n = if per_axis {
        3
    } else {
        about.map_or(Ok(3), |p| {
            if is_point(p) {
                dimension(p)
            } else {
                Err(Error::Type("about must be an affine point".into()))
            }
        })?
    };
    let mut m = rotation::identity_matrix(c, n)?;
    let identity = all_one(c, factors)?;
    if !identity {
        for j in 0..n {
            m.data[j * n + j] = factors[if per_axis { j } else { 0 }].clone();
        }
        if per_axis && let Some(frame) = frame {
            let pose = frames::pose_in(c, frame, &frames::world(c))?;
            let rotation = transforms::rotation(c, &pose)?;
            let axes = crate::rotation::to_matrix(c, &rotation)?;
            m = rotation::matmul(c, &rotation::matmul(c, &axes, &m)?, &axes.transpose())?;
        }
    }
    finish(c, &m, about, identity, conditions)
}

pub fn along(c: &Context, direction: &Expr, k: &Expr, about: Option<&Expr>) -> Result<Expr> {
    c.check_owned(direction)?;
    let n = expect_vector(direction)?;
    let xs = components(c, direction)?;
    let mut conditions = validate_factors(c, std::slice::from_ref(k))?;
    conditions.extend(rotation::real_conditions(c, &xs)?);
    conditions.extend(holes(c, direction)?);
    let squared = if unit(direction) {
        c.one()
    } else {
        rotation::norm_squared(c, &xs)?
    };
    let nonzero = rotation::nonzero(c, &squared)?;
    if nonzero == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "scaling direction must be nonzero".into(),
        ));
    }
    conditions.push(nonzero);
    let mut m = rotation::identity_matrix(c, n)?;
    let identity = all_one(c, std::slice::from_ref(k))?;
    if !identity {
        let delta = c.div(&c.sub(k, &c.one())?, &squared)?;
        for (i, x) in xs.iter().enumerate() {
            for (j, y) in xs.iter().enumerate() {
                let ix = n * i + j;
                let correction = c.mul([delta.clone(), x.clone(), y.clone()])?;
                m.data[ix] = c.add([m.data[ix].clone(), correction])?;
            }
        }
    }
    finish(c, &m, about, identity, conditions)
}
