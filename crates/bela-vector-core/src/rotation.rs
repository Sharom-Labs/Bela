//! Proper orthogonal maps. A quaternion is an internal representation, not
//! the identity of a rotation; planar and n-dimensional matrices stay native.
use super::*;
use bela_core::matrix_data::Matrix;
use bela_core::matrix_node::{from_matrix, to_matrix as matrix_data_of};
use bela_core::{Func, Special};
use bela_matrix::{DetMethod, prelude::DetContext};

const ZERO_AXIS: &str = "a rotation axis must be nonzero";

type Quaternion = [Expr; 4];

pub fn so(c: &Context, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    Ok(sized(c, Head::SO, n, []))
}

pub fn is_rotation(e: &Expr) -> bool {
    matches!(
        parts(e),
        Some((
            Head::RotationIdentity
                | Head::RotationPlanar
                | Head::RotationQuaternion
                | Head::RotationMatrix
                | Head::RotationSymbol
                | Head::PoseRotation
                | Head::RotationProduct
                | Head::RotationInverse
                | Head::RotationGuard,
            _
        ))
    )
}

pub fn rotation_dimension(e: &Expr) -> Result<usize> {
    if !is_rotation(e) {
        return Err(Error::Type(
            "expected a Rotation; use R(v) to apply it".into(),
        ));
    }
    parts(e)
        .and_then(|(_, a)| a.first())
        .and_then(as_usize)
        .ok_or_else(|| Error::Shape("invalid rotation dimension".into()))
}

pub fn identity(c: &Context, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    Ok(sized(c, Head::RotationIdentity, n, []))
}

pub(super) fn predicate(c: &Context, kind: Compound, a: &Expr, b: &Expr) -> Result<Expr> {
    // Use the kernel's symmetric proof of equality of the difference for
    // geometric conditions, not a dialect-specific comparison heuristic.
    if matches!(kind, Compound::Equality | Compound::Unequality)
        && let Some(eq) = ask(&c.sub(a, b)?, Fact::Zero)
    {
        return Ok(c.boolean(eq == (kind == Compound::Equality)));
    }
    c.relational(kind, a, b)
}

pub(super) use bela_matrix::native::nonzero;

fn real_condition(c: &Context, x: &Expr) -> Result<Expr> {
    if let Some(b) = ask(x, Fact::Real) {
        return Ok(c.boolean(b));
    }
    c.logic_unevaluated(
        Compound::Contains,
        vec![x.clone(), c.set_singleton(Compound::Reals)],
    )
}

pub(super) fn real_conditions(c: &Context, xs: &[Expr]) -> Result<Vec<Expr>> {
    let mut result = Vec::new();
    for x in xs {
        coordinate_scalar(c, x)?;
        result.push(real_condition(c, x)?);
    }
    Ok(result)
}

pub(super) fn guard_value(c: &Context, value: &Expr, guard: &Expr) -> Result<Expr> {
    match guard.node() {
        Node::Special(Special::True) => Ok(value.clone()),
        Node::Special(Special::False) => Err(Error::InvalidArgument(
            "rotation domain condition is false".into(),
        )),
        _ if is_rotation(value) => Ok(sized(
            c,
            Head::RotationGuard,
            rotation_dimension(value)?,
            [value.clone(), guard.clone()],
        )),
        _ => Ok(make(
            c,
            Head::RotationScalarGuard,
            vec![value.clone(), guard.clone()],
        )),
    }
}

fn require(c: &Context, value: Expr, conditions: Vec<Expr>, message: &str) -> Result<Expr> {
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(message.into()));
    }
    guard_value(c, &value, &guard)
}

fn two(c: &Context, x: &Expr) -> Result<Expr> {
    c.mul([c.int(2), x.clone()])
}
fn half(c: &Context, x: &Expr) -> Result<Expr> {
    c.div(x, &c.int(2))
}
fn sin(c: &Context, x: &Expr) -> Result<Expr> {
    c.func(Func::Sin, std::slice::from_ref(x))
}
fn cos(c: &Context, x: &Expr) -> Result<Expr> {
    c.func(Func::Cos, std::slice::from_ref(x))
}
pub(super) fn norm_squared(c: &Context, xs: &[Expr]) -> Result<Expr> {
    c.add(
        xs.iter()
            .map(|x| c.pow(x, &c.int(2)))
            .collect::<Result<Vec<_>>>()?,
    )
}

pub(super) fn unit_quaternion(c: &Context, q: Quaternion) -> Result<Expr> {
    if q[1..].iter().all(Expr::is_zero) {
        identity(c, 3)
    } else {
        Ok(sized(c, Head::RotationQuaternion, 3, q))
    }
}

pub fn quaternion(c: &Context, q: Quaternion) -> Result<Expr> {
    let mut conditions = real_conditions(c, &q)?;
    let sq = norm_squared(c, &q)?;
    let nz = nonzero(c, &sq)?;
    if nz == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "the quaternion must be nonzero".into(),
        ));
    }
    conditions.push(nz);
    let length = c.sqrt(&sq)?;
    let [w, x, y, z] = q;
    require(
        c,
        unit_quaternion(
            c,
            [
                c.div(&w, &length)?,
                c.div(&x, &length)?,
                c.div(&y, &length)?,
                c.div(&z, &length)?,
            ],
        )?,
        conditions,
        "a rotation quaternion must be real and nonzero",
    )
}

pub fn axis_angle(c: &Context, axis: &Expr, angle: &Expr) -> Result<Expr> {
    same_dimension(3, expect_vector(axis)?)?;
    let xs = components(c, axis)?;
    let mut conditions = real_conditions(c, &xs)?;
    conditions.extend(real_conditions(c, std::slice::from_ref(angle))?);
    let sq = if unit(axis) {
        c.one()
    } else {
        norm_squared(c, &xs)?
    };
    let nz = nonzero(c, &sq)?;
    if nz == c.boolean(false) {
        return Err(Error::InvalidArgument(ZERO_AXIS.into()));
    }
    conditions.push(nz);
    let theta = half(c, angle)?;
    let k = c.div(&sin(c, &theta)?, &c.sqrt(&sq)?)?;
    let scale = |i: usize| c.mul([k.clone(), xs[i].clone()]);
    require(
        c,
        unit_quaternion(c, [cos(c, &theta)?, scale(0)?, scale(1)?, scale(2)?])?,
        conditions,
        "a rotation requires a real axis and angle, and a nonzero axis",
    )
}

pub fn planar(c: &Context, theta: &Expr) -> Result<Expr> {
    let conditions = real_conditions(c, std::slice::from_ref(theta))?;
    let value = if theta.is_zero() {
        identity(c, 2)?
    } else {
        sized(c, Head::RotationPlanar, 2, [theta.clone()])
    };
    require(c, value, conditions, "a rotation angle must be real")
}

fn axes(sequence: &str, convention: &str) -> Result<(Vec<usize>, bool)> {
    let moving = match convention {
        "moving" => true,
        "fixed" => false,
        _ => {
            return Err(Error::InvalidArgument(
                "axes must be 'moving' or 'fixed'".into(),
            ));
        }
    };
    let seq = sequence
        .bytes()
        .map(|b| match b {
            b'x' => Ok(0),
            b'y' => Ok(1),
            b'z' => Ok(2),
            _ => Err(Error::InvalidArgument(
                "Euler axes must be x, y or z".into(),
            )),
        })
        .collect::<Result<Vec<_>>>()?;
    if seq.is_empty() {
        return Err(Error::InvalidArgument(
            "Euler axis sequence cannot be empty".into(),
        ));
    }
    Ok((seq, moving))
}

pub fn euler(c: &Context, sequence: &str, angles: &[Expr], convention: &str) -> Result<Expr> {
    let (seq, moving) = axes(sequence, convention)?;
    same_dimension(seq.len(), angles.len())?;
    let mut value = identity(c, 3)?;
    for (i, a) in seq.into_iter().zip(angles) {
        let axis = vector(c, (0..3).map(|j| c.int(i64::from(i == j))).collect())?;
        let next = axis_angle(c, &axis, a)?;
        value = if moving {
            compose(c, &value, &next)?
        } else {
            compose(c, &next, &value)?
        };
    }
    Ok(value)
}

pub fn from_to(c: &Context, u: &Expr, v: &Expr) -> Result<Expr> {
    same_dimension(3, same_vectors(c, u, v)?)?;
    let xs = components(c, u)?;
    let ys = components(c, v)?;
    let mut conditions = real_conditions(c, &xs)?;
    conditions.extend(real_conditions(c, &ys)?);
    let uu = if unit(u) {
        c.one()
    } else {
        norm_squared(c, &xs)?
    };
    let vv = if unit(v) {
        c.one()
    } else {
        norm_squared(c, &ys)?
    };
    let nu = c.sqrt(&uu)?;
    let nv = c.sqrt(&vv)?;
    let lengths = [nonzero(c, &uu)?, nonzero(c, &vv)?];
    if lengths.contains(&c.boolean(false)) {
        return Err(Error::InvalidArgument(
            "from_to requires nonzero vectors".into(),
        ));
    }
    conditions.extend(lengths);
    let w = c.add([
        c.mul([nu, nv])?,
        products::coordinate_dot(c, &xs, &ys, false)?,
    ])?;
    let not_opposite = nonzero(c, &w)?;
    if not_opposite == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "the vectors are opposite; the shortest rotation is not unique".into(),
        ));
    }
    conditions.push(not_opposite);
    let [x, y, z]: [Expr; 3] = components(c, &cross(c, u, v)?)?
        .try_into()
        .expect("three dimensions");
    let q = quaternion(c, [w, x, y, z])?;
    require(
        c,
        q,
        conditions,
        "from_to requires nonzero real vectors that are not opposite",
    )
}

pub(super) fn identity_matrix(c: &Context, n: usize) -> Result<Matrix> {
    let size = n
        .checked_mul(n)
        .filter(|&k| k <= components::MAX_ENTRIES)
        .ok_or_else(|| Error::Overflow("rotation matrix is too large".into()))?;
    let mut data = vec![c.zero(); size];
    for i in 0..n {
        data[i * n + i] = c.one();
    }
    Ok(Matrix::new(n, n, data))
}

pub(super) fn matmul(c: &Context, a: &Matrix, b: &Matrix) -> Result<Matrix> {
    same_dimension(a.cols, b.rows)?;
    let b = b.transpose();
    let mut data = Vec::with_capacity(a.rows * b.rows);
    for row in a.data.chunks_exact(a.cols) {
        for col in b.data.chunks_exact(b.cols) {
            data.push(products::coordinate_dot(c, row, col, false)?);
        }
    }
    Ok(Matrix::new(a.rows, b.rows, data))
}

pub(super) fn determinant(c: &Context, m: &Matrix) -> Result<Expr> {
    Ok(c.matrix_det(m, DetMethod::Berkowitz)?)
}

pub fn matrix(c: &Context, m: &Matrix) -> Result<Expr> {
    same_dimension(m.rows, m.cols)?;
    valid_dimension(m.rows)?;
    if let Some((Head::RotationEntry, [r, _])) = m.data.first().and_then(parts)
        && rotation_dimension(r)? == m.rows
        && to_matrix(c, r)?.data == m.data
    {
        return Ok(r.clone());
    }
    let mut conditions = real_conditions(c, &m.data)?;
    let ident = identity_matrix(c, m.rows)?;
    if m.data == ident.data {
        return identity(c, m.rows);
    }
    for (a, b) in matmul(c, &m.transpose(), m)?.data.iter().zip(&ident.data) {
        conditions.push(predicate(c, Compound::Equality, a, b)?);
    }
    conditions.push(predicate(
        c,
        Compound::Equality,
        &determinant(c, m)?,
        &c.one(),
    )?);
    require(
        c,
        sized(c, Head::RotationMatrix, m.rows, [from_matrix(c, m)]),
        conditions,
        "matrix must be real, orthogonal and have determinant +1",
    )
}

pub fn compose(c: &Context, left: &Expr, right: &Expr) -> Result<Expr> {
    c.check_owned(left)?;
    c.check_owned(right)?;
    let n = same_dimension(rotation_dimension(left)?, rotation_dimension(right)?)?;
    match (parts(left), parts(right)) {
        (Some((Head::RotationIdentity, _)), _) => Ok(right.clone()),
        (_, Some((Head::RotationIdentity, _))) => Ok(left.clone()),
        (Some((Head::RotationPlanar, [_, a])), Some((Head::RotationPlanar, [_, b]))) => {
            planar(c, &c.add([a.clone(), b.clone()])?)
        }
        (Some((Head::RotationInverse, [_, a])), _) if a == right && !conditional(right) => {
            identity(c, n)
        }
        (_, Some((Head::RotationInverse, [_, b]))) if b == left && !conditional(left) => {
            identity(c, n)
        }
        (Some((Head::RotationQuaternion, a)), Some((Head::RotationQuaternion, b))) => {
            match coaxial_product(c, &a[1..], &b[1..])? {
                Some(q) => unit_quaternion(c, q),
                None => Ok(sized(
                    c,
                    Head::RotationProduct,
                    n,
                    [left.clone(), right.clone()],
                )),
            }
        }
        _ => Ok(sized(
            c,
            Head::RotationProduct,
            n,
            [left.clone(), right.clone()],
        )),
    }
}

pub fn inverse(c: &Context, r: &Expr) -> Result<Expr> {
    c.check_owned(r)?;
    let n = rotation_dimension(r)?;
    Ok(match parts(r) {
        Some((Head::RotationIdentity, _)) => r.clone(),
        Some((Head::RotationPlanar, [_, theta])) => planar(c, &c.neg(theta)?)?,
        Some((Head::RotationInverse, [_, r])) => r.clone(),
        _ => sized(c, Head::RotationInverse, n, [r.clone()]),
    })
}

/// A quaternion component as `coefficient * f(argument)`, f sine (`true`)
/// or cosine, as axis-angle construction leaves it.
fn trig_factor(c: &Context, e: &Expr) -> Result<Option<(Expr, bool, Expr)>> {
    let single = |x: &Expr| match x.node() {
        Node::Func(Func::Sin, a) if a.len() == 1 => Some((true, a[0].clone())),
        Node::Func(Func::Cos, a) if a.len() == 1 => Some((false, a[0].clone())),
        _ => None,
    };
    if let Some((sine, u)) = single(e) {
        return Ok(Some((c.one(), sine, u)));
    }
    let Node::Mul(xs) = e.node() else {
        return Ok(None);
    };
    let mut found = None;
    let mut rest = Vec::with_capacity(xs.len());
    for x in xs.iter() {
        match single(x) {
            Some(f) if found.is_none() => found = Some(f),
            Some(_) => return Ok(None),
            None => rest.push(x.clone()),
        }
    }
    let Some((sine, u)) = found else {
        return Ok(None);
    };
    Ok(Some((c.mul(rest)?, sine, u)))
}

/// `a * b` as a list of terms. A product of sines and cosines becomes a sum
/// of full angles (product-to-sum, an exact identity), so half-angle
/// construction gives `cos(t)` and `sin(t)` and equal angles cancel without
/// simplify.
fn product_terms(c: &Context, a: &Expr, b: &Expr) -> Result<Vec<Expr>> {
    if a.is_zero() || b.is_zero() {
        return Ok(Vec::new());
    }
    let (Some((p, sa, u)), Some((q, sb, v))) = (trig_factor(c, a)?, trig_factor(c, b)?) else {
        return Ok(vec![c.mul([a.clone(), b.clone()])?]);
    };
    let k = c.mul([p, q, c.div(&c.one(), &c.int(2))?])?;
    let sum = c.add([u.clone(), v.clone()])?;
    let difference = c.sub(&u, &v)?;
    let term = |f: Func, x: &Expr, sign: i64| {
        c.mul([c.int(sign), k.clone(), c.func(f, std::slice::from_ref(x))?])
    };
    Ok(match (sa, sb) {
        // cos u cos v = (cos(u - v) + cos(u + v)) / 2
        (false, false) => vec![term(Func::Cos, &difference, 1)?, term(Func::Cos, &sum, 1)?],
        // sin u sin v = (cos(u - v) - cos(u + v)) / 2
        (true, true) => vec![term(Func::Cos, &difference, 1)?, term(Func::Cos, &sum, -1)?],
        // sin u cos v = (sin(u + v) + sin(u - v)) / 2
        (true, false) => vec![term(Func::Sin, &sum, 1)?, term(Func::Sin, &difference, 1)?],
        // cos u sin v = (sin(u + v) - sin(u - v)) / 2
        (false, true) => vec![term(Func::Sin, &sum, 1)?, term(Func::Sin, &difference, -1)?],
    })
}

/// `Σ sign * a[i] * b[j]` over `pairs`, through [`product_terms`].
fn signed_products(
    c: &Context,
    a: &[Expr],
    b: &[Expr],
    pairs: &[(usize, usize, i64)],
) -> Result<Expr> {
    let mut terms = Vec::new();
    for &(i, j, sign) in pairs {
        for t in product_terms(c, &a[i], &b[j])? {
            terms.push(c.mul([c.int(sign), t])?);
        }
    }
    if terms.is_empty() {
        Ok(c.zero())
    } else {
        c.add(terms)
    }
}

/// The Hamilton product `a * b` of two quaternions about one axis, whose
/// half-angle sines and cosines combine into the full sum of the angles:
/// R(s) * R(t) is R(s + t), and R(t) * R(-t) the identity. `None` when a
/// component is not in that form or the axes differ (that product is kept).
fn coaxial_product(c: &Context, a: &[Expr], b: &[Expr]) -> Result<Option<Quaternion>> {
    for x in a.iter().chain(b) {
        if !x.is_zero() && trig_factor(c, x)?.is_none() {
            return Ok(None);
        }
    }
    for (i, j) in [(2, 3), (3, 1), (1, 2)] {
        if !signed_products(c, a, b, &[(i, j, 1), (j, i, -1)])?.is_zero() {
            return Ok(None);
        }
    }
    let row = |pairs: &[(usize, usize, i64)]| signed_products(c, a, b, pairs);
    Ok(Some([
        row(&[(0, 0, 1), (1, 1, -1), (2, 2, -1), (3, 3, -1)])?,
        row(&[(0, 1, 1), (1, 0, 1), (2, 3, 1), (3, 2, -1)])?,
        row(&[(0, 2, 1), (1, 3, -1), (2, 0, 1), (3, 1, 1)])?,
        row(&[(0, 3, 1), (1, 2, 1), (2, 1, -1), (3, 0, 1)])?,
    ]))
}

fn quaternion_matrix(c: &Context, q: &[Expr]) -> Result<Matrix> {
    let product = |pairs: &[(usize, usize, i64)]| signed_products(c, q, q, pairs);
    // 1 - 2(q_i^2 + q_j^2)
    let diag = |i, j| c.add([c.one(), product(&[(i, i, -2), (j, j, -2)])?]);
    // 2(q_i q_j -+ q_0 q_k)
    let off = |i, j, k, plus: bool| product(&[(i, j, 2), (0, k, if plus { 2 } else { -2 })]);
    Ok(Matrix::new(
        3,
        3,
        vec![
            diag(2, 3)?,
            off(1, 2, 3, false)?,
            off(1, 3, 2, true)?,
            off(1, 2, 3, true)?,
            diag(1, 3)?,
            off(2, 3, 1, false)?,
            off(1, 3, 2, false)?,
            off(2, 3, 1, true)?,
            diag(1, 2)?,
        ],
    ))
}

pub fn to_matrix(c: &Context, r: &Expr) -> Result<Matrix> {
    c.check_owned(r)?;
    let n = rotation_dimension(r)?;
    match parts(r) {
        Some((Head::RotationIdentity, _)) => identity_matrix(c, n),
        Some((Head::RotationPlanar, [_, theta])) => {
            let (s, k) = (sin(c, theta)?, cos(c, theta)?);
            Ok(Matrix::new(2, 2, vec![k.clone(), c.neg(&s)?, s, k]))
        }
        Some((Head::RotationQuaternion, a)) => quaternion_matrix(c, &a[1..]),
        Some((Head::RotationMatrix, [_, m])) => to_matrix_node(m),
        Some((Head::RotationInverse, [_, r])) => Ok(to_matrix(c, r)?.transpose()),
        Some((Head::RotationProduct, [_, a, b])) => matmul(c, &to_matrix(c, a)?, &to_matrix(c, b)?),
        Some((Head::RotationGuard, [_, value, guard])) => {
            let mut m = to_matrix(c, value)?;
            for x in &mut m.data {
                *x = guard_value(c, x, guard)?;
            }
            Ok(m)
        }
        Some((Head::RotationSymbol | Head::PoseRotation, _)) => {
            let mut m = identity_matrix(c, n)?;
            for (i, x) in m.data.iter_mut().enumerate() {
                *x = make(c, Head::RotationEntry, vec![r.clone(), c.int(i as i64)]);
            }
            Ok(m)
        }
        _ => Err(Error::Type("malformed rotation".into())),
    }
}

pub(super) fn to_matrix_node(m: &Expr) -> Result<Matrix> {
    matrix_data_of(m)
}

pub fn apply(c: &Context, r: &Expr, x: &Expr) -> Result<Expr> {
    c.check_owned(r)?;
    c.check_owned(x)?;
    if matches!(parts(x), Some((Head::Ray, _))) {
        return rays::map(c, x, |part| apply(c, r, part));
    }
    if matches!(parts(x), Some((Head::Plane, _))) {
        return transforms::apply(c, r, x);
    }
    let n = same_dimension(rotation_dimension(r)?, dimension(x)?)?;
    if matches!(parts(r), Some((Head::RotationIdentity, _))) {
        return Ok(x.clone());
    }
    match parts(x) {
        Some((Head::Wedge, [_, a, b])) => return wedge(c, &apply(c, r, a)?, &apply(c, r, b)?),
        Some((Head::CrossDual | Head::ExteriorDual, [_, b])) => return dual(c, &apply(c, r, b)?),
        _ => {}
    }
    if let Some((Head::RotatedVector | Head::RotatedPoint, [_, inner, source])) = parts(x) {
        return apply(c, &compose(c, r, inner)?, source);
    }
    let head = if is_vector(x) {
        Head::RotatedVector
    } else if is_point(x) {
        Head::RotatedPoint
    } else {
        return Err(Error::Type("a rotation expects a vector or point".into()));
    };
    if let Some(xs) = cartesian(x)
        && !matches!(
            parts(r),
            Some((Head::RotationSymbol | Head::PoseRotation, _))
        )
    {
        let m = to_matrix(c, r)?;
        let guard = c.and_or(true, holes(c, r)?)?;
        let ys = m
            .data
            .chunks_exact(n)
            .map(|row| guard_value(c, &products::coordinate_dot(c, row, xs, false)?, &guard))
            .collect::<Result<_>>()?;
        return coordinates(
            c,
            if is_vector(x) {
                Head::Vector
            } else {
                Head::Point
            },
            ys,
        );
    }
    Ok(sized(c, head, n, [r.clone(), x.clone()]))
}

pub(super) fn piece(c: &Context, a: Expr, when: Expr, b: Expr) -> Expr {
    c.piecewise(vec![(a, when), (b, c.boolean(true))], true)
}

fn canonical_quaternion(c: &Context, q: Quaternion) -> Result<Quaternion> {
    let negative = predicate(c, Compound::StrictLessThan, &q[0], &c.zero())?;
    if negative == c.boolean(false) {
        return Ok(q);
    }
    let mut result = q.clone();
    for (x, y) in result.iter_mut().zip(q) {
        *x = piece(c, c.neg(&y)?, negative.clone(), y);
    }
    Ok(result)
}

// The largest quaternion component has magnitude at least 1/2. Select
// that component before division: this also handles all half turns.
fn matrix_quaternion(c: &Context, m: &Matrix) -> Result<Quaternion> {
    let a = &m.data;
    let mut four_squares = Vec::with_capacity(4);
    for i in 0..4 {
        let mut terms = vec![c.one()];
        for j in 0..3 {
            let x = &a[4 * j];
            terms.push(if i == 0 || i == j + 1 {
                x.clone()
            } else {
                c.neg(x)?
            });
        }
        four_squares.push(c.add(terms)?);
    }
    let mut candidates = Vec::new();
    for i in 0..4 {
        let mut tests = Vec::with_capacity(3);
        for j in 0..4 {
            if i != j {
                tests.push(predicate(
                    c,
                    Compound::GreaterThan,
                    &four_squares[i],
                    &four_squares[j],
                )?);
            }
        }
        let test = c.and_or(true, tests)?;
        if test == c.boolean(false) {
            continue;
        }
        let root = c.sqrt(&four_squares[i])?;
        let denom = two(c, &root)?;
        let mut q = [c.zero(), c.zero(), c.zero(), c.zero()];
        q[i] = half(c, &root)?;
        for j in 0..4 {
            if i == j {
                continue;
            }
            let numerator = if i == 0 || j == 0 {
                let (k, l) = [(1, 2), (2, 0), (0, 1)][i.max(j) - 1];
                c.sub(&a[3 * l + k], &a[3 * k + l])?
            } else {
                c.add([
                    a[3 * (i - 1) + j - 1].clone(),
                    a[3 * (j - 1) + i - 1].clone(),
                ])?
            };
            q[j] = c.div(&numerator, &denom)?;
        }
        let done = test == c.boolean(true);
        candidates.push((canonical_quaternion(c, q)?, test));
        if done {
            break;
        }
    }
    let Some((mut q, _)) = candidates.pop() else {
        return Err(Error::InvalidArgument(
            "matrix does not represent a rotation".into(),
        ));
    };
    for (candidate, condition) in candidates.into_iter().rev() {
        for (x, y) in q.iter_mut().zip(candidate) {
            *x = piece(c, y, condition.clone(), x.clone());
        }
    }
    Ok(q)
}

pub fn to_quaternion(c: &Context, r: &Expr) -> Result<Quaternion> {
    c.check_owned(r)?;
    same_dimension(3, rotation_dimension(r)?)?;
    match parts(r) {
        Some((Head::RotationIdentity, _)) => Ok([c.one(), c.zero(), c.zero(), c.zero()]),
        Some((Head::RotationQuaternion, [_, w, x, y, z])) => {
            canonical_quaternion(c, [w.clone(), x.clone(), y.clone(), z.clone()])
        }
        Some((Head::RotationGuard, [_, r, p])) => {
            let mut q = to_quaternion(c, r)?;
            for x in &mut q {
                *x = guard_value(c, x, p)?;
            }
            Ok(q)
        }
        Some((Head::RotationInverse, [_, r])) => {
            let [w, x, y, z] = to_quaternion(c, r)?;
            Ok([w, c.neg(&x)?, c.neg(&y)?, c.neg(&z)?])
        }
        _ => matrix_quaternion(c, &to_matrix(c, r)?),
    }
}

pub fn angle(c: &Context, r: &Expr) -> Result<Expr> {
    if rotation_dimension(r)? == 2 {
        let m = to_matrix(c, r)?;
        return c.func(Func::Atan2, &[m.data[2].clone(), m.data[0].clone()]);
    }
    let [w, x, y, z] = to_quaternion(c, r)?;
    // atan2 is well conditioned even near the identity and near a half turn.
    two(
        c,
        &c.func(Func::Atan2, &[c.sqrt(&norm_squared(c, &[x, y, z])?)?, w])?,
    )
}

pub fn axis(c: &Context, r: &Expr) -> Result<Expr> {
    let [_, x, y, z] = to_quaternion(c, r)?;
    let xs = [x, y, z];
    let length = c.sqrt(&norm_squared(c, &xs)?)?;
    if nonzero(c, &length)? == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "the rotation axis is undefined at angle zero".into(),
        ));
    }
    vector(
        c,
        xs.iter()
            .map(|x| components::guarded(c, &c.div(x, &length)?, &length))
            .collect::<Result<_>>()?,
    )
}

pub fn to_axis_angle(c: &Context, r: &Expr) -> Result<(Expr, Expr)> {
    Ok((axis(c, r)?, angle(c, r)?))
}

pub fn to_euler(c: &Context, r: &Expr, sequence: &str, convention: &str) -> Result<[Expr; 3]> {
    let (mut seq, moving) = axes(sequence, convention)?;
    // Extraction has a canonical inverse for proper Euler and Tait–Bryan
    // triples. Adjacent repeated axes make the inverse underdetermined.
    if seq.len() != 3 || seq[0] == seq[1] || seq[1] == seq[2] {
        return Err(Error::InvalidArgument(
            "Euler extraction needs three axes with distinct neighbors".into(),
        ));
    }
    same_dimension(3, rotation_dimension(r)?)?;
    if moving {
        seq.reverse();
    }
    let i = seq[0];
    let j = seq[1];
    let k = 3 - i - j;
    let odd = (i + 1) % 3 != j;
    let m = to_matrix(c, r)?;
    let at = |i: usize, j: usize| m.data[3 * i + j].clone();
    let atan = |a, b| c.func(Func::Atan2, &[a, b]);
    let hyp = |a, b| c.sqrt(&norm_squared(c, &[a, b])?);
    let repetition = seq[0] == seq[2];
    let measure = if repetition {
        hyp(at(i, j), at(i, k))?
    } else {
        hyp(at(i, i), at(j, i))?
    };
    let regular = nonzero(c, &measure)?;
    let middle = if repetition {
        atan(measure, at(i, i))?
    } else {
        atan(c.neg(&at(k, i))?, measure)?
    };
    let locked = || atan(c.neg(&at(j, k))?, at(j, j));
    let (first, last) = if regular == c.boolean(false) {
        (locked()?, c.zero())
    } else {
        let (a, b) = if repetition {
            (
                atan(at(i, j), at(i, k))?,
                atan(at(j, i), c.neg(&at(k, i))?)?,
            )
        } else {
            (atan(at(k, j), at(k, k))?, atan(at(j, i), at(i, i))?)
        };
        if regular == c.boolean(true) {
            (a, b)
        } else {
            (
                piece(c, a, regular.clone(), locked()?),
                piece(c, b, regular, c.zero()),
            )
        }
    };
    let mut angles = [first, middle, last];
    if odd {
        for x in &mut angles {
            *x = c.neg(x)?;
        }
    }
    if moving {
        angles.reverse();
    }
    Ok(angles)
}

fn weights(c: &Context, delta: &Expr, t: &Expr) -> Result<(Expr, Expr)> {
    // sinc makes the coincident-endpoint limit exact, including after
    // substitution of previously symbolic endpoints.
    if ask(delta, Fact::Zero) == Some(false) {
        let denom = sin(c, delta)?;
        let weight = |s| c.div(&sin(c, &c.mul([s, delta.clone()])?)?, &denom);
        return Ok((weight(c.sub(&c.one(), t)?)?, weight(t.clone())?));
    }
    let sinc = |x| c.func(Func::Sinc, &[x]);
    let denom = sinc(delta.clone())?;
    let weight = |s: Expr| -> Result<Expr> {
        c.div(
            &c.mul([s.clone(), sinc(c.mul([s, delta.clone()])?)?])?,
            &denom,
        )
    };
    Ok((weight(c.sub(&c.one(), t)?)?, weight(t.clone())?))
}

pub fn slerp(c: &Context, a: &Expr, b: &Expr, t: &Expr) -> Result<Expr> {
    let mut conditions = real_conditions(c, std::slice::from_ref(t))?;
    if is_rotation(a) && is_rotation(b) {
        let n = same_dimension(rotation_dimension(a)?, rotation_dimension(b)?)?;
        let relative = compose(c, &inverse(c, a)?, b)?;
        let step = if n == 2 {
            let delta = angle(c, &relative)?;
            conditions.push(nonzero(c, &c.add([cos(c, &delta)?, c.one()])?)?);
            planar(c, &c.mul([t.clone(), delta])?)?
        } else {
            let [w, x, y, z] = to_quaternion(c, &relative)?;
            let delta = c.func(
                Func::Atan2,
                &[
                    c.sqrt(&norm_squared(c, &[x.clone(), y.clone(), z.clone()])?)?,
                    w.clone(),
                ],
            )?;
            conditions.push(nonzero(c, &w)?);
            let (_, k) = weights(c, &delta, t)?;
            let scale = |x| c.mul([k.clone(), x]);
            unit_quaternion(
                c,
                [
                    cos(c, &c.mul([t.clone(), delta])?)?,
                    scale(x)?,
                    scale(y)?,
                    scale(z)?,
                ],
            )?
        };
        return require(
            c,
            compose(c, a, &step)?,
            conditions,
            "slerp is undefined for opposite rotations or a nonreal parameter",
        );
    }
    same_vectors(c, a, b)?;
    let (xs, ys) = (components(c, a)?, components(c, b)?);
    conditions.extend(real_conditions(c, &xs)?);
    conditions.extend(real_conditions(c, &ys)?);
    for (v, coordinates) in [(a, &xs), (b, &ys)] {
        if !unit(v) {
            conditions.push(predicate(
                c,
                Compound::Equality,
                &norm_squared(c, coordinates)?,
                &c.one(),
            )?);
        }
    }
    let d = dot(c, a, b)?;
    conditions.push(nonzero(c, &c.add([c.one(), d.clone()])?)?);
    let guard = c.and_or(true, conditions)?;
    if guard == c.boolean(false) {
        return Err(Error::InvalidArgument(
            "slerp expects real unit vectors that are not opposite".into(),
        ));
    }
    let theta = c.func(Func::Acos, &[d])?;
    let (p, q) = weights(c, &theta, t)?;
    let result = xs
        .into_iter()
        .zip(ys)
        .map(|(x, y)| {
            guard_value(
                c,
                &c.add([c.mul([p.clone(), x])?, c.mul([q.clone(), y])?])?,
                &guard,
            )
        })
        .collect::<Result<_>>()?;
    vector(c, result)
}
