//! The native, frame-independent vector expression algebra. Constructors keep
//! ordinary expression DAGs; Cartesian evaluation happens only for explicit
//! inputs or on request. No SymPy vector dialect participates in this crate.

mod components;
mod formula;
pub use formula::{tabulate_vector, validate_vector_dimension, vector_from_formula};
pub mod frames;
pub use bela_matrix::native as native_matrix;
pub use bela_matrix::native::formula_indices;
pub mod optics;
pub mod planes;
mod products;
pub mod rays;
pub mod rotation;
mod rules;
pub mod scaling;
pub mod transforms;

pub use components::{
    component, components, elementwise, expand_components, outer, recognize_dot, transform,
};
pub use products::{cross, distance, dot, dual, grade, inner, norm, wedge};

use bela_core::assume::{Fact, ask};
use bela_core::ext::{ExtHead, families::VECTOR_CORE, flags};
use bela_core::{Compound, Context, Error, Expr, Node, Number, Result};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u16)]
enum Head {
    Vector,
    VSymbol,
    Add,
    Scale,
    Divide,
    Normalize,
    CrossDual,
    Difference,
    Point,
    PSymbol,
    Translate,
    Wedge,
    ExteriorDual,
    RealComponent,
    Guard,
    Dot,
    Inner,
    Norm,
    UnitVectors,
    EuclideanSpace,
    SO,
    RotationSymbol,
    RotationIdentity,
    RotationPlanar,
    RotationQuaternion,
    RotationMatrix,
    RotationProduct,
    RotationInverse,
    RotationGuard,
    RotationEntry,
    RotationScalarGuard,
    RotatedVector,
    RotatedPoint,
    SE,
    Rigid,
    RigidSymbol,
    RigidInverse,
    RigidGuard,
    Affine,
    AffineGuard,
    Reflection,
    PoseRotation,
    PoseTranslation,
    Covector,
    World,
    Frame,
    FramedVector,
    FramedPoint,
    FrameAxis,
    FrameOrigin,
    Ray,
    Plane,
    VectorFormula = 60,
}

impl Head {
    const ALL: [Self; 53] = [
        Self::Vector,
        Self::VSymbol,
        Self::Add,
        Self::Scale,
        Self::Divide,
        Self::Normalize,
        Self::CrossDual,
        Self::Difference,
        Self::Point,
        Self::PSymbol,
        Self::Translate,
        Self::Wedge,
        Self::ExteriorDual,
        Self::RealComponent,
        Self::Guard,
        Self::Dot,
        Self::Inner,
        Self::Norm,
        Self::UnitVectors,
        Self::EuclideanSpace,
        Self::SO,
        Self::RotationSymbol,
        Self::RotationIdentity,
        Self::RotationPlanar,
        Self::RotationQuaternion,
        Self::RotationMatrix,
        Self::RotationProduct,
        Self::RotationInverse,
        Self::RotationGuard,
        Self::RotationEntry,
        Self::RotationScalarGuard,
        Self::RotatedVector,
        Self::RotatedPoint,
        Self::SE,
        Self::Rigid,
        Self::RigidSymbol,
        Self::RigidInverse,
        Self::RigidGuard,
        Self::Affine,
        Self::AffineGuard,
        Self::Reflection,
        Self::PoseRotation,
        Self::PoseTranslation,
        Self::Covector,
        Self::World,
        Self::Frame,
        Self::FramedVector,
        Self::FramedPoint,
        Self::FrameAxis,
        Self::FrameOrigin,
        Self::Ray,
        Self::Plane,
        Self::VectorFormula,
    ];

    fn from_index(index: u16) -> Option<Self> {
        // Keep the existing vector formula discriminator after matrices move.
        if index == Self::VectorFormula as u16 {
            Some(Self::VectorFormula)
        } else {
            Self::ALL
                .get(usize::from(index))
                .copied()
                .filter(|h| *h as u16 == index)
        }
    }

    const fn name(self) -> &'static str {
        use Head::*;
        match self {
            Vector | VSymbol | Add | Scale | Divide | Normalize | CrossDual | Difference
            | RotatedVector | PoseTranslation | FramedVector | FrameAxis | VectorFormula => {
                "EuclideanVector"
            }
            Point | PSymbol | Translate | RotatedPoint | FramedPoint | FrameOrigin => "AffinePoint",
            Wedge => "Bivector",
            ExteriorDual => "ExteriorDual",
            RealComponent => "VectorComponent",
            Dot | Inner | Norm | Guard => "VectorScalar",
            UnitVectors => "UnitVectors",
            EuclideanSpace => "EuclideanSpace",
            SO => "SO",
            SE => "SE",
            Rigid | RigidSymbol | RigidInverse | RigidGuard => "NativeRigidTransform",
            Affine | AffineGuard | Reflection => "NativeAffineTransform",
            Covector => "Covector",
            World | Frame => "NativeFrame",
            Ray => "NativeRay",
            Plane => "NativePlane",
            RotationEntry | RotationScalarGuard => "VectorScalar",
            RotationSymbol | RotationIdentity | RotationPlanar | RotationQuaternion
            | RotationMatrix | RotationProduct | RotationInverse | RotationGuard | PoseRotation => {
                "NativeRotation"
            }
        }
    }

    const fn is_vector(self) -> bool {
        matches!(
            self,
            Self::Vector
                | Self::VSymbol
                | Self::VectorFormula
                | Self::Add
                | Self::Scale
                | Self::Divide
                | Self::Normalize
                | Self::CrossDual
                | Self::Difference
                | Self::RotatedVector
                | Self::PoseTranslation
                | Self::Covector
                | Self::FramedVector
                | Self::FrameAxis
        )
    }

    const fn is_point(self) -> bool {
        matches!(
            self,
            Self::Point
                | Self::PSymbol
                | Self::Translate
                | Self::RotatedPoint
                | Self::FramedPoint
                | Self::FrameOrigin
        )
    }

    const fn head(self) -> ExtHead {
        use Head::*;
        let flags = match self {
            RealComponent => flags::EXPR | flags::DERIVATIVE | flags::DIFF_VARIABLE,
            Dot | Inner | Norm | Guard | RotationEntry | RotationScalarGuard => flags::EXPR,
            UnitVectors | EuclideanSpace | SO | SE | Ray | Plane => flags::BASIC | flags::SET,
            VSymbol | PSymbol | RotationSymbol | RigidSymbol => {
                flags::BASIC | flags::NOT_A_NUMBER | flags::NATIVE_SYMBOL | flags::public(3)
            }
            _ => flags::BASIC | flags::NOT_A_NUMBER,
        };
        ExtHead::new(VECTOR_CORE, self as u16, flags)
    }
}

fn parts(e: &Expr) -> Option<(Head, &[Expr])> {
    match e.node() {
        Node::Compound(Compound::Ext(h), _) if h.family == VECTOR_CORE => {
            Some((Head::from_index(h.index)?, e.args()))
        }
        _ => None,
    }
}

fn make(c: &Context, head: Head, args: Vec<Expr>) -> Expr {
    rules::install();
    c.intern(Node::Compound(Compound::Ext(head.head()), args.into()))
}

fn sized(c: &Context, head: Head, n: usize, args: impl IntoIterator<Item = Expr>) -> Expr {
    make(
        c,
        head,
        std::iter::once(c.int(n as i64)).chain(args).collect(),
    )
}

fn as_usize(e: &Expr) -> Option<usize> {
    match e.as_number()? {
        Number::Integer(n) => n.to_i64()?.try_into().ok(),
        _ => None,
    }
}

pub fn is_vector(e: &Expr) -> bool {
    parts(e).is_some_and(|(k, _)| k.is_vector())
}

pub fn is_point(e: &Expr) -> bool {
    parts(e).is_some_and(|(k, _)| k.is_point())
}

pub fn dimension_expr(c: &Context, e: &Expr) -> Result<Expr> {
    c.check_owned(e)?;
    if let Some((Head::VectorFormula, [dim, _])) = parts(e) {
        return Ok(dim.clone());
    }
    Ok(c.int(dimension(e)? as i64))
}

pub fn dimension(e: &Expr) -> Result<usize> {
    let Some((kind, args)) = parts(e) else {
        return Err(Error::Type(
            "expected a vector, point or exterior value".into(),
        ));
    };
    if kind.is_vector() || kind.is_point() || matches!(kind, Head::Wedge | Head::ExteriorDual) {
        // Explicit coordinates have a separate layout from derived nodes.
        if matches!(kind, Head::Vector | Head::Point) {
            Ok(args.len())
        } else {
            args.first().and_then(as_usize).ok_or_else(|| {
                if kind == Head::VectorFormula {
                    Error::Unsupported("operation needs a concrete vector dimension".into())
                } else {
                    Error::Shape("invalid vector dimension".into())
                }
            })
        }
    } else {
        Err(Error::Type(
            "expected a vector, point or exterior value".into(),
        ))
    }
}

fn expect_vector(e: &Expr) -> Result<usize> {
    if is_vector(e) {
        dimension(e)
    } else {
        Err(Error::Type("expected a vector".into()))
    }
}

fn same_dimension(m: usize, n: usize) -> Result<usize> {
    if m == n {
        Ok(m)
    } else {
        Err(Error::Shape(format!("dimension mismatch: {m} and {n}")))
    }
}

fn same_vectors(c: &Context, a: &Expr, b: &Expr) -> Result<usize> {
    c.check_owned(a)?;
    c.check_owned(b)?;
    frames::check_pair(a, b)?;
    same_dimension(expect_vector(a)?, expect_vector(b)?)
}

fn valid_dimension(n: usize) -> Result<()> {
    if n > 0 && i64::try_from(n).is_ok() {
        Ok(())
    } else {
        Err(Error::InvalidArgument(
            "dimension must be a positive integer".into(),
        ))
    }
}

use native_matrix::check_scalar as scalar;

fn coordinate_scalar(c: &Context, e: &Expr) -> Result<()> {
    scalar(c, e)?;
    if ask(e, Fact::Finite) == Some(false)
        || matches!(e.node(), Node::Special(bela_core::Special::NaN))
    {
        return Err(Error::Type(
            "vector and point coordinates must be finite".into(),
        ));
    }
    Ok(())
}

fn coordinates(c: &Context, head: Head, xs: Vec<Expr>) -> Result<Expr> {
    valid_dimension(xs.len())?;
    for x in &xs {
        coordinate_scalar(c, x)?;
        if head == Head::Point && ask(x, Fact::Real) == Some(false) {
            return Err(Error::Type("point coordinates must be real".into()));
        }
    }
    Ok(make(c, head, xs))
}

pub fn vector(c: &Context, xs: Vec<Expr>) -> Result<Expr> {
    coordinates(c, Head::Vector, xs)
}

pub fn point(c: &Context, xs: Vec<Expr>) -> Result<Expr> {
    coordinates(c, Head::Point, xs)
}

pub fn filled(c: &Context, value: &Expr, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    scalar(c, value)?;
    if n > components::MAX_ENTRIES {
        return Err(Error::Overflow("too many Cartesian components".into()));
    }
    // Check allocation instead of allowing a large foreign integer to panic.
    let mut xs = Vec::new();
    xs.try_reserve_exact(n)
        .map_err(|_| Error::Overflow("vector is too large".into()))?;
    xs.resize(n, value.clone());
    vector(c, xs)
}

/// `Vector.filled(pattern, n)`: component i is `pattern[i mod p]`, so the
/// pattern need not divide the dimension.
pub fn filled_pattern(c: &Context, pattern: &[Expr], n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    if pattern.is_empty() {
        return Err(Error::InvalidArgument(
            "a fill pattern needs at least one entry".into(),
        ));
    }
    for value in pattern {
        scalar(c, value)?;
    }
    if n > components::MAX_ENTRIES {
        return Err(Error::Overflow("too many Cartesian components".into()));
    }
    vector(
        c,
        (0..n).map(|i| pattern[i % pattern.len()].clone()).collect(),
    )
}

pub fn unit_vectors(c: &Context, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    Ok(sized(c, Head::UnitVectors, n, []))
}

pub fn euclidean_space(c: &Context, n: usize) -> Result<Expr> {
    valid_dimension(n)?;
    Ok(sized(c, Head::EuclideanSpace, n, []))
}

/// Declare a native vector or point; `None` leaves an ordinary scalar domain
/// to the scalar declaration checker. Product factors must all be `Reals`.
pub fn declare(c: &Context, name: &str, domain: &Expr) -> Result<Option<Expr>> {
    c.check_owned(domain)?;
    let (head, n) = match (parts(domain), domain.node()) {
        (Some((Head::SE, a)), _) => (Head::RigidSymbol, as_usize(&a[0]).unwrap_or(0)),
        (Some((Head::SO, a)), _) => (Head::RotationSymbol, as_usize(&a[0]).unwrap_or(0)),
        (Some((Head::UnitVectors, a)), _) => (Head::VSymbol, as_usize(&a[0]).unwrap_or(0)),
        (Some((Head::EuclideanSpace, a)), _) => (Head::PSymbol, as_usize(&a[0]).unwrap_or(0)),
        (_, Node::Compound(Compound::ProductSet, a))
            if !a.is_empty()
                && a.iter()
                    .all(|e| matches!(e.node(), Node::Compound(Compound::Reals, _))) =>
        {
            (Head::VSymbol, a.len())
        }
        _ => return Ok(None),
    };
    valid_dimension(n)?;
    if name.trim().is_empty() {
        return Err(Error::InvalidArgument(
            "Symbol needs a nonempty name".into(),
        ));
    }
    let value = sized(
        c,
        head,
        n,
        [
            c.str_atom(bela_core::native_names::canonical_name(name)),
            domain.clone(),
            c.str_atom(name),
        ],
    );
    c.register_native_symbol(name, value).map(Some)
}

pub fn declared_domain(e: &Expr) -> Option<&Expr> {
    match parts(e)? {
        (
            Head::VSymbol | Head::PSymbol | Head::RotationSymbol | Head::RigidSymbol,
            [_, _, domain],
        ) => Some(domain),
        _ => None,
    }
}

pub fn name(e: &Expr) -> Option<&str> {
    if matches!(e.node(), Node::Compound(Compound::Ext(h), _) if h.family == VECTOR_CORE) {
        e.native_symbol_name()
    } else {
        None
    }
}

fn cartesian(e: &Expr) -> Option<&[Expr]> {
    match parts(e)? {
        (Head::Vector | Head::Point, xs) => Some(xs),
        _ => None,
    }
}

fn unit(e: &Expr) -> bool {
    declared_domain(e).is_some_and(|d| matches!(parts(d), Some((Head::UnitVectors, _))))
        || matches!(parts(e), Some((Head::FrameAxis, [_, f, _])) if !conditional(f))
}

fn real(e: &Expr) -> bool {
    match parts(e) {
        Some((Head::VSymbol | Head::PSymbol | Head::PoseTranslation, _)) => true,
        Some((Head::Covector | Head::FramedVector | Head::FramedPoint, [_, .., v])) => real(v),
        Some((Head::FrameAxis | Head::FrameOrigin, _)) => true,
        Some((Head::Vector | Head::Point, a)) => a.iter().all(|x| ask(x, Fact::Real) == Some(true)),
        Some((Head::Add | Head::Difference | Head::Translate, [_, a, b])) => real(a) && real(b),
        Some((Head::Scale | Head::Divide, [_, k, v])) => {
            ask(k, Fact::Real) == Some(true) && real(v)
        }
        Some((Head::CrossDual | Head::ExteriorDual | Head::Normalize, [_, v])) => real(v),
        Some((Head::Wedge, [_, a, b])) => real(a) && real(b),
        _ => false,
    }
}

fn explicit_pair(
    c: &Context,
    a: &Expr,
    b: &Expr,
    subtract: bool,
    head: Head,
) -> Result<Option<Expr>> {
    Ok(match (cartesian(a), cartesian(b)) {
        (Some(xs), Some(ys)) => Some(coordinates(
            c,
            head,
            xs.iter()
                .zip(ys)
                .map(|(x, y)| {
                    if subtract {
                        c.sub(x, y)
                    } else {
                        c.add([x.clone(), y.clone()])
                    }
                })
                .collect::<Result<_>>()?,
        )?),
        _ => None,
    })
}

pub fn add(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    c.check_owned(a)?;
    c.check_owned(b)?;
    frames::check_pair(a, b)?;
    match (is_vector(a), is_vector(b), is_point(a), is_point(b)) {
        (true, true, _, _) => {
            if let Some((x, y)) = covector_pair(a, b)? {
                return transforms::covector(c, &add(c, x, y)?);
            }
            let n = same_vectors(c, a, b)?;
            if let Some(value) = explicit_pair(c, a, b, false, Head::Vector)? {
                return Ok(value);
            }
            let (a, b) = if a <= b { (a, b) } else { (b, a) };
            Ok(sized(c, Head::Add, n, [a.clone(), b.clone()]))
        }
        (_, true, true, _) => translate(c, a, b, false),
        (true, _, _, true) => translate(c, b, a, false),
        (_, _, true, true) => Err(Error::Type(
            "cannot add points; subtract them for a vector, or use midpoint or lerp".into(),
        )),
        _ => Err(Error::Type(
            "cannot add a scalar to a vector or point; use elementwise to broadcast".into(),
        )),
    }
}

pub fn sub(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    c.check_owned(a)?;
    c.check_owned(b)?;
    frames::check_pair(a, b)?;
    match (is_vector(a), is_vector(b), is_point(a), is_point(b)) {
        (true, true, _, _) => {
            if let Some((x, y)) = covector_pair(a, b)? {
                return transforms::covector(c, &sub(c, x, y)?);
            }
            let n = same_vectors(c, a, b)?;
            if a == b && !conditional(a) {
                return filled(c, &c.zero(), n);
            }
            if let Some(value) = explicit_pair(c, a, b, true, Head::Vector)? {
                return Ok(value);
            }
            add(c, a, &scale(c, &c.int(-1), b)?)
        }
        (_, true, true, _) => translate(c, a, b, true),
        (_, _, true, true) => {
            if let Some((Head::Translate, [_, p, v])) = parts(a)
                && p == b
                && !conditional(p)
            {
                return Ok(v.clone());
            }
            if let Some((Head::Translate, [_, p, v])) = parts(b)
                && p == a
                && !conditional(p)
            {
                return scale(c, &c.int(-1), v);
            }
            let n = same_dimension(dimension(a)?, dimension(b)?)?;
            if a == b && !conditional(a) {
                return filled(c, &c.zero(), n);
            }
            if let Some(value) = explicit_pair(c, a, b, true, Head::Vector)? {
                return Ok(value);
            }
            Ok(sized(c, Head::Difference, n, [a.clone(), b.clone()]))
        }
        _ => Err(Error::Type(
            "subtract two vectors, two points, or a vector from a point".into(),
        )),
    }
}

/// The sources of two covectors, `None` for two vectors. A covector and a
/// vector transform differently (by M⁻ᵀ and by M), so their sum would
/// depend on the frame: mixing them raises.
fn covector_pair<'a>(a: &'a Expr, b: &'a Expr) -> Result<Option<(&'a Expr, &'a Expr)>> {
    match (
        transforms::covector_source(a),
        transforms::covector_source(b),
    ) {
        (Some(x), Some(y)) => Ok(Some((x, y))),
        (None, None) => Ok(None),
        _ => Err(Error::Type(
            "cannot add or subtract a covector and a vector: they transform \
             differently (a covector by the inverse transpose); combine \
             covectors with covectors, or use their dot product with a vector"
                .into(),
        )),
    }
}

fn translate(c: &Context, p: &Expr, v: &Expr, subtract: bool) -> Result<Expr> {
    if transforms::is_covector(v) {
        return Err(Error::Type(
            "cannot move a point by a covector; a translation requires a vector".into(),
        ));
    }
    let n = same_dimension(dimension(p)?, expect_vector(v)?)?;
    if let Some(value) = explicit_pair(c, p, v, subtract, Head::Point)? {
        return Ok(value);
    }
    let v = if subtract {
        scale(c, &c.int(-1), v)?
    } else {
        v.clone()
    };
    Ok(sized(c, Head::Translate, n, [p.clone(), v]))
}

pub fn scale(c: &Context, k: &Expr, v: &Expr) -> Result<Expr> {
    if transforms::is_transform(k) {
        return Err(transforms::left_application(k));
    }
    if is_point(v) || is_point(k) {
        return Err(Error::Type(
            "cannot multiply a point; use lerp from an origin".into(),
        ));
    }
    if is_vector(k) {
        return Err(Error::Type(
            "vector * vector is ambiguous; use u.dot(v), u.cross(v), u.outer(v), or elementwise"
                .into(),
        ));
    }
    let n = expect_vector(v)?;
    c.check_owned(v)?;
    coordinate_scalar(c, k)?;
    if let Some(source) = transforms::covector_source(v) {
        return transforms::covector(c, &scale(c, k, source)?);
    }
    if k.is_one() {
        return Ok(v.clone());
    }
    if let Some(xs) = cartesian(v) {
        return vector(
            c,
            xs.iter()
                .map(|x| c.mul([k.clone(), x.clone()]))
                .collect::<Result<_>>()?,
        );
    }
    if k.is_zero() && !conditional(v) {
        return filled(c, k, n);
    }
    if let Some((Head::Scale, [_, m, w])) = parts(v) {
        return scale(c, &c.mul([k.clone(), m.clone()])?, w);
    }
    Ok(sized(c, Head::Scale, n, [k.clone(), v.clone()]))
}

pub fn divide(c: &Context, v: &Expr, k: &Expr) -> Result<Expr> {
    if is_point(v) {
        return Err(Error::Type(
            "cannot divide a point: points can't be scaled; divide a vector \
             instead, such as (p - origin) / k"
                .into(),
        ));
    }
    let n = expect_vector(v)?;
    c.check_owned(v)?;
    coordinate_scalar(c, k)?;
    if let Some(source) = transforms::covector_source(v) {
        return transforms::covector(c, &divide(c, source, k)?);
    }
    if k.is_zero() || ask(k, Fact::Zero) == Some(true) {
        return Err(Error::ZeroDivision("division by zero scalar".into()));
    }
    if ask(k, Fact::Zero) == Some(false) {
        return scale(c, &c.div(&c.one(), k)?, v);
    }
    Ok(sized(c, Head::Divide, n, [k.clone(), v.clone()]))
}

pub fn normalize(c: &Context, v: &Expr) -> Result<Expr> {
    let n = expect_vector(v)?;
    c.check_owned(v)?;
    if let Some(source) = transforms::covector_source(v) {
        return transforms::covector(c, &normalize(c, source)?);
    }
    if unit(v) || matches!(parts(v), Some((Head::Normalize, _))) {
        return Ok(v.clone());
    }
    if let Some(xs) = cartesian(v) {
        let length = norm(c, v, &c.int(2))?;
        if length.is_zero()
            || ask(&length, Fact::Zero) == Some(true)
            || xs.iter().all(Expr::is_zero)
        {
            return Err(Error::InvalidArgument(
                "cannot normalize a zero vector".into(),
            ));
        }
        if ask(&length, Fact::Zero) == Some(false) {
            return divide(c, v, &length);
        }
    }
    Ok(sized(c, Head::Normalize, n, [v.clone()]))
}

pub fn lerp(c: &Context, a: &Expr, b: &Expr, t: &Expr) -> Result<Expr> {
    scalar(c, t)?;
    if !((is_point(a) && is_point(b)) || (is_vector(a) && is_vector(b))) {
        return Err(Error::Type("lerp expects two points or two vectors".into()));
    }
    add(c, a, &scale(c, t, &sub(c, b, a)?)?)
}

pub fn midpoint(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if !is_point(a) || !is_point(b) {
        return Err(Error::Type("midpoint expects two points".into()));
    }
    lerp(c, a, b, &c.div(&c.one(), &c.int(2))?)
}

fn conditional(e: &Expr) -> bool {
    let mut stack = vec![e];
    let mut seen = std::collections::HashSet::new();
    while let Some(e) = stack.pop() {
        if !seen.insert(e) {
            continue;
        }
        if native_matrix::guard_condition(e).is_some()
            || matches!(
                parts(e),
                Some((
                    Head::Normalize
                        | Head::Divide
                        | Head::Guard
                        | Head::RotationGuard
                        | Head::RotationScalarGuard
                        | Head::RigidGuard
                        | Head::AffineGuard,
                    _
                ))
            )
        {
            return true;
        }
        stack.extend(e.args());
    }
    false
}

/// Definedness conditions from partial vector operations, kept even when
/// the symbolic value happens to simplify at ordinary inputs.
pub fn holes(c: &Context, e: &Expr) -> Result<Vec<Expr>> {
    c.check_owned(e)?;
    let mut stack = vec![e];
    let mut seen = std::collections::HashSet::new();
    let mut result = Vec::new();
    while let Some(e) = stack.pop() {
        if !seen.insert(e) {
            continue;
        }
        if let Some(condition) = native_matrix::guard_condition(e) {
            result.push(condition.clone());
        }
        match parts(e) {
            Some((Head::Ray | Head::Plane, [_, _, guard])) if *guard != c.boolean(true) => {
                result.push(guard.clone());
            }
            Some((Head::Normalize, [_, v])) => result.push(c.relational(
                Compound::Unequality,
                &norm(c, v, &c.int(2))?,
                &c.zero(),
            )?),
            Some((Head::Divide, [_, d, _]) | (Head::Guard, [_, d])) => {
                result.push(c.relational(Compound::Unequality, d, &c.zero())?)
            }
            Some(
                (Head::RotationGuard | Head::RigidGuard | Head::AffineGuard, [_, _, p])
                | (Head::RotationScalarGuard, [_, p]),
            ) => result.push(p.clone()),
            _ => {}
        }
        stack.extend(e.args());
    }
    result.sort();
    result.dedup();
    Ok(result)
}

#[cfg(test)]
mod tests;

/// The domain of a declared spatial symbol or one of its scalar projections.
pub fn domain(c: &Context, e: &Expr) -> Result<Option<Expr>> {
    c.check(e)?;
    if let Some(domain) = declared_domain(e) {
        return Ok(Some(domain.clone()));
    }
    let Some((Head::RealComponent, [source, _])) = parts(e) else {
        return Ok(None);
    };
    let value = if unit(source) {
        if dimension(source)? == 1 {
            c.finite_set(vec![c.int(-1), c.one()], true)?
        } else {
            c.interval(&c.int(-1), &c.one(), false, false)?
        }
    } else {
        c.set_singleton(Compound::Reals)
    };
    Ok(Some(value))
}
