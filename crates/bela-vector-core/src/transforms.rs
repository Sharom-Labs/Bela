//! Affine maps act differently on points, directions and covectors. Rigid
//! values retain their rotation/translation form, including abstract poses.
use super::*;
use rotation::{
    determinant, identity_matrix, matmul, nonzero, norm_squared, predicate, real_conditions,
};
use bela_core::{matrix_data::Matrix, matrix_node::from_matrix};
use bela_matrix::{DetMethod, prelude::DetContext};

mod application;
mod numeric;
#[cfg(test)]
mod tests;
pub use application::{Applier, apply_all};
pub use numeric::{NumericKernel, numeric_kernel};

pub fn se(c: &Context, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    Ok(sized(c, Head::SE, n, []))
}

pub fn is_rigid(t: &Expr) -> bool {
    rotation::is_rotation(t)
        || matches!(
            parts(t),
            Some((
                Head::Rigid | Head::RigidSymbol | Head::RigidInverse | Head::RigidGuard,
                _
            ))
        )
}

pub fn is_transform(t: &Expr) -> bool {
    is_rigid(t)
        || matches!(
            parts(t),
            Some((Head::Affine | Head::Reflection | Head::AffineGuard, _))
        )
}

/// Whether a transform applies to `x`: a vector, point, covector, exterior
/// value, ray or plane.
pub fn is_applicable(x: &Expr) -> bool {
    matches!(parts(x), Some((Head::Ray | Head::Plane, _))) || dimension(x).is_ok()
}

/// The error for `x * T`: transforms apply on the left.
pub fn left_application(t: &Expr) -> Error {
    let name = if rotation::is_rotation(t) { "R" } else { "T" };
    Error::Type(format!(
        "bela applies transforms on the left: write {name} * v. \
         A row-vector chain v * A * B becomes B * A * v"
    ))
}

pub fn transform_dimension(t: &Expr) -> Result<usize> {
    if !is_transform(t) {
        return Err(Error::Type(
            "expected a transform; use T(v) to apply it".into(),
        ));
    }
    parts(t)
        .and_then(|(_, a)| a.first())
        .and_then(as_usize)
        .ok_or_else(|| Error::Shape("invalid transform dimension".into()))
}

pub(super) fn guard_transform(c: &Context, t: &Expr, p: &Expr) -> Result<Expr> {
    if rotation::is_rotation(t) {
        return rotation::guard_value(c, t, p);
    }
    match p.node() {
        Node::Special(bela_core::Special::True) => Ok(t.clone()),
        Node::Special(bela_core::Special::False) => Err(Error::InvalidArgument(
            "transform domain condition is false".into(),
        )),
        _ => Ok(sized(
            c,
            if is_rigid(t) {
                Head::RigidGuard
            } else {
                Head::AffineGuard
            },
            transform_dimension(t)?,
            [t.clone(), p.clone()],
        )),
    }
}

fn validate(c: &Context, t: Expr, conditions: Vec<Expr>, message: &str) -> Result<Expr> {
    let p = c.and_or(true, conditions)?;
    if p == c.boolean(false) {
        return Err(Error::InvalidArgument(message.into()));
    }
    guard_transform(c, &t, &p)
}

pub fn rigid(c: &Context, r: &Expr, translation: &Expr) -> Result<Expr> {
    c.check_owned(r)?;
    c.check_owned(translation)?;
    let n = same_dimension(
        rotation::rotation_dimension(r)?,
        expect_vector(translation)?,
    )?;
    if is_covector(translation) {
        return Err(Error::Type(
            "a translation requires a vector, not a covector".into(),
        ));
    }
    let conditions = if real(translation) {
        vec![]
    } else {
        real_conditions(c, &components(c, translation)?)?
    };
    let t = sized(c, Head::Rigid, n, [r.clone(), translation.clone()]);
    validate(c, t, conditions, "translation must be real")
}

pub fn rigid_identity(c: &Context, n: usize) -> Result<Expr> {
    rigid(c, &rotation::identity(c, n)?, &filled(c, &c.zero(), n)?)
}

fn rigid_minimal(c: &Context, r: &Expr, t: &Expr) -> Result<Expr> {
    // Keep the type of an explicitly constructed rigid value. Only
    // composition (and internal affine reduction) chooses its smallest kind.
    if !conditional(t) && cartesian(t).is_some_and(|xs| xs.iter().all(Expr::is_zero)) {
        Ok(r.clone())
    } else {
        rigid(c, r, t)
    }
}

pub fn translated(c: &Context, t: &Expr) -> Result<Expr> {
    rigid(c, &rotation::identity(c, expect_vector(t)?)?, t)
}

pub fn affine(c: &Context, m: &Matrix, t: &Expr) -> Result<Expr> {
    c.check_owned(t)?;
    let n = same_dimension(same_dimension(m.rows, m.cols)?, expect_vector(t)?)?;
    valid_dimension(n)?;
    if is_covector(t) {
        return Err(Error::Type(
            "a translation requires a vector, not a covector".into(),
        ));
    }
    let mut conditions = real_conditions(c, &m.data)?;
    if !real(t) {
        conditions.extend(real_conditions(c, &components(c, t)?)?);
    }
    conditions.push(nonzero(c, &determinant(c, m)?)?);
    validate(
        c,
        sized(c, Head::Affine, n, [from_matrix(c, m), t.clone()]),
        conditions,
        "an affine transform requires a real invertible linear map and real translation",
    )
}

pub fn reflection(c: &Context, n: &Expr) -> Result<Expr> {
    c.check_owned(n)?;
    let size = expect_vector(n)?;
    let xs = components(c, n)?;
    let mut conditions = real_conditions(c, &xs)?;
    if !unit(n) {
        conditions.push(nonzero(c, &norm_squared(c, &xs)?)?);
    }
    validate(
        c,
        sized(c, Head::Reflection, size, [n.clone()]),
        conditions,
        "a reflection requires a nonzero real normal",
    )
}

// A declared pose exposes a rotation and a translation without expanding the
// pose into independent matrix variables. Substitution reprojects both parts.
pub fn rotation(c: &Context, t: &Expr) -> Result<Expr> {
    c.check_owned(t)?;
    if rotation::is_rotation(t) {
        return Ok(t.clone());
    }
    match parts(t) {
        Some((Head::Rigid, [_, r, _])) => Ok(r.clone()),
        Some((Head::RigidSymbol, [n, ..])) => {
            Ok(make(c, Head::PoseRotation, vec![n.clone(), t.clone()]))
        }
        Some((Head::RigidInverse, [_, source])) => rotation::inverse(c, &rotation(c, source)?),
        Some((Head::RigidGuard, [_, source, p])) => {
            rotation::guard_value(c, &rotation(c, source)?, p)
        }
        _ => Err(Error::Type("expected a rigid transform".into())),
    }
}

pub fn translation(c: &Context, t: &Expr) -> Result<Expr> {
    c.check_owned(t)?;
    c.check_owned(t)?;
    if rotation::is_rotation(t) || matches!(parts(t), Some((Head::Reflection, _))) {
        let n = transform_dimension(t)?;
        let xs = vec![c.zero(); n.min(components::MAX_ENTRIES)];
        same_dimension(xs.len(), n)?;
        return guarded_vector(c, xs, &c.and_or(true, holes(c, t)?)?);
    }
    match parts(t) {
        Some((Head::Rigid | Head::Affine, [_, _, shift])) => Ok(shift.clone()),
        Some((Head::RigidSymbol, [n, ..])) => {
            Ok(make(c, Head::PoseTranslation, vec![n.clone(), t.clone()]))
        }
        Some((Head::RigidInverse, [_, source])) => {
            let r = rotation::inverse(c, &rotation(c, source)?)?;
            scale(
                c,
                &c.int(-1),
                &rotation::apply(c, &r, &translation(c, source)?)?,
            )
        }
        Some((Head::RigidGuard | Head::AffineGuard, [_, source, p])) => {
            guarded_vector(c, components(c, &translation(c, source)?)?, p)
        }
        _ => Err(Error::Type("expected a transform".into())),
    }
}

fn guarded_vector(c: &Context, xs: Vec<Expr>, p: &Expr) -> Result<Expr> {
    vector(
        c,
        xs.iter()
            .map(|x| rotation::guard_value(c, x, p))
            .collect::<Result<_>>()?,
    )
}

pub fn linear(c: &Context, t: &Expr) -> Result<Matrix> {
    c.check_owned(t)?;
    if is_rigid(t) {
        return rotation::to_matrix(c, &rotation(c, t)?);
    }
    match parts(t) {
        Some((Head::Affine, [_, m, _])) => rotation::to_matrix_node(m),
        Some((Head::AffineGuard, [_, t, p])) => {
            let mut m = linear(c, t)?;
            for x in &mut m.data {
                *x = rotation::guard_value(c, x, p)?;
            }
            Ok(m)
        }
        Some((Head::Reflection, [_, n])) => {
            let xs = components(c, n)?;
            let length = if unit(n) {
                c.one()
            } else {
                norm_squared(c, &xs)?
            };
            let mut m = identity_matrix(c, xs.len())?;
            for (i, x) in xs.iter().enumerate() {
                for (j, y) in xs.iter().enumerate() {
                    let k = m.cols * i + j;
                    m.data[k] = c.sub(
                        &m.data[k],
                        &c.div(&c.mul([c.int(2), x.clone(), y.clone()])?, &length)?,
                    )?;
                }
            }
            Ok(m)
        }
        _ => Err(Error::Type("expected an affine transform".into())),
    }
}

pub fn homogeneous_matrix(c: &Context, t: &Expr) -> Result<Matrix> {
    let m = linear(c, t)?;
    let shift = components(c, &translation(c, t)?)?;
    let n = m
        .rows
        .checked_add(1)
        .ok_or_else(|| Error::Overflow("transform matrix is too large".into()))?;
    let mut out = identity_matrix(c, n)?;
    for (i, (row, x)) in m.data.chunks_exact(m.cols).zip(shift).enumerate() {
        out.data[i * n..i * n + m.cols].clone_from_slice(row);
        out.data[i * n + m.cols] = x;
    }
    Ok(out)
}

fn bare(t: &Expr) -> &Expr {
    match parts(t) {
        Some((Head::AffineGuard | Head::RigidGuard | Head::RotationGuard, [_, value, _])) => {
            bare(value)
        }
        _ => t,
    }
}

fn retain(c: &Context, t: Expr, sources: &[&Expr]) -> Result<Expr> {
    let mut conditions = Vec::new();
    for source in sources {
        conditions.extend(holes(c, source)?);
    }
    validate(c, t, conditions, "transform domain condition is false")
}

fn minimal(c: &Context, m: &Matrix, shift: &Expr) -> Result<Expr> {
    if let Ok(r) = rotation::matrix(c, m)
        && !conditional(&r)
    {
        return rigid_minimal(c, &r, shift);
    }
    affine(c, m, shift)
}

pub fn compose(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    c.check_owned(a)?;
    c.check_owned(b)?;
    if is_transform(a) && !is_transform(b) {
        return Err(Error::Type(
            "compose needs two transforms; T * x applies a transform to x".into(),
        ));
    }
    let n = same_dimension(transform_dimension(a)?, transform_dimension(b)?)?;
    let (x, y) = (bare(a), bare(b));
    let result = match (parts(x), parts(y)) {
        (Some((Head::RotationIdentity, _)), _) if is_rigid(y) => y.clone(),
        (_, Some((Head::RotationIdentity, _))) if is_rigid(x) => x.clone(),
        (Some((Head::RigidInverse, [_, source])), _) if source == y => rotation::identity(c, n)?,
        (_, Some((Head::RigidInverse, [_, source]))) if source == x => rotation::identity(c, n)?,
        (Some((Head::Reflection, [_, n2])), Some((Head::Reflection, [_, n1]))) => {
            if n1 == n2 {
                rotation::identity(c, n)?
            } else if n == 3 {
                from_reflections(c, n1, n2)?
            } else {
                let m = matmul(c, &linear(c, x)?, &linear(c, y)?)?;
                // A pair of reflections is proper orthogonal in any dimension.
                sized(c, Head::RotationMatrix, n, [from_matrix(c, &m)])
            }
        }
        _ if rotation::is_rotation(x) && rotation::is_rotation(y) => rotation::compose(c, x, y)?,
        _ if is_rigid(x) && is_rigid(y) => {
            let rx = rotation(c, x)?;
            let r = rotation::compose(c, &rx, &rotation(c, y)?)?;
            let shift = add(
                c,
                &rotation::apply(c, &rx, &translation(c, y)?)?,
                &translation(c, x)?,
            )?;
            rigid_minimal(c, &r, &shift)?
        }
        _ => {
            let m = linear(c, x)?;
            let shift = add(
                c,
                &components::transform(c, &m, &translation(c, y)?)?,
                &translation(c, x)?,
            )?;
            minimal(c, &matmul(c, &m, &linear(c, y)?)?, &shift)?
        }
    };
    retain(c, result, &[a, b])
}

fn inverted_linear(c: &Context, m: &Matrix) -> Result<Matrix> {
    let d = determinant(c, m)?;
    if d.is_zero() {
        return Err(Error::InvalidArgument("the linear map is singular".into()));
    }
    let adj = c.matrix_adjugate(m, DetMethod::Berkowitz)?;
    let data = adj
        .data
        .iter()
        .map(|x| c.div(x, &d))
        .collect::<Result<_>>()?;
    Ok(Matrix::new(m.rows, m.cols, data))
}

pub fn inverse(c: &Context, t: &Expr) -> Result<Expr> {
    c.check_owned(t)?;
    let n = transform_dimension(t)?;
    let a = bare(t);
    let result = match parts(a) {
        _ if rotation::is_rotation(a) => rotation::inverse(c, a)?,
        Some((Head::Reflection, _)) => a.clone(),
        Some((Head::RigidInverse, [_, source])) => source.clone(),
        _ if is_rigid(a) => sized(c, Head::RigidInverse, n, [a.clone()]),
        _ => {
            let m = inverted_linear(c, &linear(c, a)?)?;
            let shift = scale(
                c,
                &c.int(-1),
                &components::transform(c, &m, &translation(c, a)?)?,
            )?;
            minimal(c, &m, &shift)?
        }
    };
    retain(c, result, &[t])
}

pub fn is_covector(x: &Expr) -> bool {
    matches!(parts(x), Some((Head::Covector, _)))
}

/// Engine constructor for the result of a differential. There is no public
/// coordinate constructor until the native differential API is introduced.
pub fn covector(c: &Context, x: &Expr) -> Result<Expr> {
    c.check_owned(x)?;
    let n = expect_vector(x)?;
    if is_covector(x) {
        return Ok(x.clone());
    }
    Ok(sized(c, Head::Covector, n, [x.clone()]))
}

pub(super) fn covector_source(x: &Expr) -> Option<&Expr> {
    match parts(x)? {
        (Head::Covector, [_, v]) => Some(v),
        _ => None,
    }
}

pub fn apply(c: &Context, t: &Expr, x: &Expr) -> Result<Expr> {
    c.check_owned(x)?;
    Applier::new(c, t)?.apply(x)
}

pub(super) fn guard_spatial(c: &Context, x: &Expr, p: &Expr) -> Result<Expr> {
    if *p == c.boolean(true) {
        return Ok(x.clone());
    }
    if let Some(v) = covector_source(x) {
        return covector(c, &guard_spatial(c, v, p)?);
    }
    match parts(x) {
        Some((Head::Wedge, [_, a, b])) => {
            return wedge(c, &guard_spatial(c, a, p)?, &guard_spatial(c, b, p)?);
        }
        Some((Head::CrossDual | Head::ExteriorDual, [_, b])) => {
            return dual(c, &guard_spatial(c, b, p)?);
        }
        _ => {}
    }
    coordinates(
        c,
        if is_point(x) {
            Head::Point
        } else {
            Head::Vector
        },
        components(c, x)?
            .iter()
            .map(|e| rotation::guard_value(c, e, p))
            .collect::<Result<_>>()?,
    )
}

pub fn from_reflections(c: &Context, n1: &Expr, n2: &Expr) -> Result<Expr> {
    same_dimension(3, same_vectors(c, n1, n2)?)?;
    let (m1, m2) = (reflection(c, n1)?, reflection(c, n2)?);
    let x = components(c, &cross(c, n1, n2)?)?;
    let q = [dot(c, n1, n2)?, x[0].clone(), x[1].clone(), x[2].clone()];
    retain(c, rotation::quaternion(c, q)?, &[&m1, &m2])
}

pub fn to_reflections(c: &Context, r: &Expr, first: Option<&Expr>) -> Result<(Expr, Expr)> {
    let [w, x, y, z] = rotation::to_quaternion(c, r)?;
    let axis = vector(c, vec![x.clone(), y.clone(), z])?;
    let (m, n) = if let Some(m) = first {
        c.check_owned(m)?;
        let Some((Head::Reflection, [_, n])) = parts(bare(m)) else {
            return Err(Error::Type("first must be a Reflection".into()));
        };
        let d = dot(c, &axis, n)?;
        if predicate(c, Compound::Equality, &d, &c.zero())? != c.boolean(true) {
            return Err(Error::InvalidArgument(
                "the first mirror must contain the rotation axis".into(),
            ));
        }
        (m.clone(), n.clone())
    } else {
        // Canonical first normal: perpendicular to both the axis and +z,
        // with +x as the fallback when the axis is parallel to +z or zero.
        let regular = nonzero(c, &norm_squared(c, &[x.clone(), y.clone()])?)?;
        let n = vector(
            c,
            vec![
                rotation::piece(c, c.neg(&y)?, regular.clone(), c.one()),
                rotation::piece(c, x, regular, c.zero()),
                c.zero(),
            ],
        )?;
        (reflection(c, &n)?, n)
    };
    // Rodrigues at half the rotation angle. The axial term vanishes
    // because n is perpendicular to the axis: no division at identity.
    let second = add(c, &scale(c, &w, &n)?, &cross(c, &axis, &n)?)?;
    Ok((m, reflection(c, &expand_components(c, &second)?)?))
}
