//! Expression-kernel hooks. The kernel does not know spatial operations.
use super::*;
use bela_core::display::StrPrinter;
use bela_core::ext::ExtFamily;
use bela_printing::ext::PrintRules;
use bela_printing::pretty::{PrettyPrinter, stringpict::Pict};

struct Rules;

pub(super) fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        bela_core::ext::register(VECTOR_CORE, &Rules);
        bela_printing::ext::register_family(VECTOR_CORE, &Rules);
        bela_printing::install_native_matrix();
    });
}

impl ExtFamily for Rules {
    fn name(&self, h: ExtHead) -> &'static str {
        Head::from_index(h.index)
            .expect("valid spatial head")
            .name()
    }

    fn module(&self, _: ExtHead) -> Option<&'static str> {
        Some("sympy_bela.ext.native")
    }

    fn rebuild(&self, c: &Context, h: ExtHead, a: Vec<Expr>) -> Result<Expr> {
        use Head::*;
        match (
            Head::from_index(h.index).expect("valid spatial head"),
            a.as_slice(),
        ) {
            (Vector, _) => vector(c, a),
            (VectorFormula, [dim, lambda]) => vector_from_formula(c, dim, lambda),
            (Point, _) => point(c, a),
            (kind @ (VSymbol | PSymbol | RotationSymbol | RigidSymbol), [_, n, d, typed @ ..]) => {
                if let Node::Str(name) = n.node() {
                    let spelling = match typed {
                        [typed]
                            if let Node::Str(s) = typed.node()
                                && bela_core::native_names::canonical_name(s) == name.as_ref() =>
                        {
                            s
                        }
                        _ => name,
                    };
                    if let Some(e) = declare(c, spelling, d)?
                        && parts(&e).is_some_and(|(k, _)| k == kind)
                    {
                        return Ok(e);
                    }
                }
                Err(Error::Type(
                    "substitution changed the kind of a spatial symbol".into(),
                ))
            }
            (Add | Translate, [_, x, y]) => add(c, x, y),
            (Difference, [_, x, y]) => sub(c, x, y),
            (Scale, [_, k, v]) => scale(c, k, v),
            (Divide, [_, k, v]) => divide(c, v, k),
            (Normalize, [_, v]) => normalize(c, v),
            (CrossDual | ExteriorDual, [_, v]) => dual(c, v),
            (Wedge, [_, x, y]) => wedge(c, x, y),
            (RealComponent, [v, index]) => component(
                c,
                v,
                as_usize(index)
                    .ok_or_else(|| Error::Index("expected a nonnegative component index".into()))?,
            ),
            (Dot, [x, y]) => dot(c, x, y),
            (Inner, [x, y]) => inner(c, x, y),
            (Norm, [v, p]) => norm(c, v, p),
            (Guard, [x, divisor]) => components::guarded(c, x, divisor),
            (UnitVectors, [n]) => unit_vectors(c, as_usize(n).unwrap_or(0)),
            (EuclideanSpace, [n]) => euclidean_space(c, as_usize(n).unwrap_or(0)),
            (World, []) => Ok(frames::world(c)),
            (Frame, [name, parent, pose]) => match name.node() {
                Node::Str(name) => frames::frame(c, name, Some(parent), Some(pose)),
                _ => Err(Error::Type("frame name must be a string".into())),
            },
            (FrameAxis, [_, f, i]) => frames::axis(c, f, as_usize(i).unwrap_or(usize::MAX)),
            (FrameOrigin, [_, f]) => frames::origin(c, f),
            (Ray, [origin, direction, guard]) => rays::rebuild(c, origin, direction, guard),
            (Plane, [point, normal, guard]) => planes::rebuild(c, point, normal, guard),
            (FramedVector | FramedPoint, [_, f, x]) => frames::in_frame(c, x, f),
            (SE, [n]) => transforms::se(c, as_usize(n).unwrap_or(0)),
            (Rigid, [_, r, t]) => transforms::rigid(c, r, t),
            (RigidInverse, [_, t]) => transforms::inverse(c, t),
            (RigidGuard | AffineGuard, [_, t, p]) => transforms::guard_transform(c, t, p),
            (Affine, [_, m, t]) => transforms::affine(c, &rotation::to_matrix_node(m)?, t),
            (Reflection, [_, normal]) => transforms::reflection(c, normal),
            (PoseRotation, [_, t]) => transforms::rotation(c, t),
            (PoseTranslation, [_, t]) => transforms::translation(c, t),
            (Covector, [_, v]) => transforms::covector(c, v),
            (SO, [n]) => rotation::so(c, as_usize(n).unwrap_or(0)),
            (RotationIdentity, [n]) => rotation::identity(c, as_usize(n).unwrap_or(0)),
            (RotationPlanar, [_, a]) => rotation::planar(c, a),
            (RotationQuaternion, [_, w, x, y, z]) => {
                rotation::quaternion(c, [w.clone(), x.clone(), y.clone(), z.clone()])
            }
            (RotationMatrix, [_, m]) => rotation::matrix(c, &rotation::to_matrix_node(m)?),
            (RotationProduct, [_, a, b]) => rotation::compose(c, a, b),
            (RotationInverse, [_, r]) => rotation::inverse(c, r),
            (RotationGuard, [_, r, p]) | (RotationScalarGuard, [r, p]) => {
                rotation::guard_value(c, r, p)
            }
            (RotationEntry, [r, i]) => as_usize(i)
                .and_then(|i| rotation::to_matrix(c, r).ok()?.data.get(i).cloned())
                .ok_or_else(|| Error::Index("invalid rotation matrix entry".into())),
            (RotatedVector | RotatedPoint, [_, r, v]) => rotation::apply(c, r, v),
            _ => Err(Error::Type("malformed spatial expression".into())),
        }
    }

    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        matches!(
            parts(e),
            Some((
                Head::VSymbol | Head::PSymbol | Head::RotationSymbol | Head::RigidSymbol,
                _
            ))
        )
        .then(|| vec![e.clone()])
    }

    fn orthogonal_entry<'a>(&self, entry: &'a Expr) -> Option<(&'a Expr, usize, usize, i8)> {
        let (Head::RotationEntry, [r, index]) = parts(entry)? else {
            return None;
        };
        let (Head::RotationSymbol | Head::PoseRotation, [n, ..]) = parts(r)? else {
            return None;
        };
        Some((r, as_usize(n)?, as_usize(index)?, 1))
    }

    fn facts(&self, h: ExtHead) -> Option<&'static [(Fact, bool)]> {
        match Head::from_index(h.index).expect("valid spatial head") {
            Head::RealComponent | Head::RotationEntry => Some(&[(Fact::Real, true)]),
            _ => None,
        }
    }

    fn fact(&self, e: &Expr, f: Fact) -> Option<Option<bool>> {
        match (f, parts(e)?) {
            (Fact::Real, (Head::Dot | Head::Inner, [a, b])) if real(a) && real(b) => {
                Some(Some(true))
            }
            (_, (Head::Guard | Head::RotationScalarGuard, [x, _])) => Some(ask(x, f)),
            _ => None,
        }
    }

    fn derivative(&self, c: &Context, e: &Expr, variable: &Expr) -> Option<Result<Expr>> {
        if !matches!(parts(e), Some((Head::RealComponent, _))) {
            return None;
        }
        // These are formal partial derivatives in the ambient Cartesian
        // coordinates, not tangential derivatives on a constrained domain.
        if e == variable {
            Some(Ok(c.one()))
        } else if matches!(variable.node(), Node::Symbol(_))
            || matches!(parts(variable), Some((Head::RealComponent, _)))
        {
            Some(Ok(c.zero()))
        } else {
            None
        }
    }

    fn set_contains(&self, c: &Context, set: &Expr, item: &Expr) -> Option<Result<bool>> {
        if matches!(parts(set), Some((Head::Ray, _))) {
            return rays::contains(c, set, item).transpose();
        }
        if matches!(parts(set), Some((Head::Plane, _))) {
            return planes::contains(c, set, item).transpose();
        }
        let (kind, [dim]) = parts(set)? else {
            return None;
        };
        if kind == Head::SE {
            return Some(Ok(transforms::is_rigid(item)
                && transforms::transform_dimension(item)
                    .is_ok_and(|n| Some(n) == as_usize(dim))));
        }
        if kind == Head::SO {
            return Some(Ok(
                rotation::rotation_dimension(item).is_ok_and(|n| Some(n) == as_usize(dim))
            ));
        }
        let matches_kind = match kind {
            Head::UnitVectors => is_vector(item),
            Head::EuclideanSpace => is_point(item),
            _ => return None,
        };
        Some((|| {
            if !matches_kind || Some(dimension(item)?) != as_usize(dim) {
                return Ok(false);
            }
            if unit(item) || (kind == Head::EuclideanSpace && real(item)) {
                return Ok(true);
            }
            if let Some(coords) = cartesian(item)
                && coords.iter().any(|x| ask(x, Fact::Real) == Some(false))
            {
                return Ok(false);
            }
            if kind == Head::UnitVectors && real(item) {
                return ask(&c.sub(&dot(c, item, item)?, &c.one())?, Fact::Zero)
                    .ok_or_else(|| Error::Unsupported("unit-vector membership is unknown".into()));
            }
            Err(Error::Unsupported("Euclidean membership is unknown".into()))
        })())
    }
}

/// A printed transform as the operand of `*` or a method call.
fn operand(text: String) -> String {
    if text.contains(' ') && !(text.starts_with('(') && text.ends_with(')')) {
        format!("({text})")
    } else {
        text
    }
}

impl PrintRules for Rules {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        use Head::*;
        let (kind, a) = parts(e)?;
        let (label, args) = match kind {
            VSymbol | PSymbol | RotationSymbol | RigidSymbol => return Some(name(e)?.to_owned()),
            RealComponent => return Some(format!("{}[{}]", p.print(&a[0]), p.print(&a[1]))),
            Vector => ("Vector", a),
            VectorFormula => ("Vector.from_formula", a),
            Point => ("Point", a),
            Add => ("vector_add", &a[1..]),
            Scale => ("scale", &a[1..]),
            Divide => ("vector_divide", &a[1..]),
            Difference => ("displacement", &a[1..]),
            Translate => ("translate", &a[1..]),
            Normalize => ("normalize", &a[1..]),
            CrossDual | ExteriorDual => ("dual", &a[1..]),
            Wedge => ("wedge", &a[1..]),
            Dot => ("dot", a),
            Inner => ("inner", a),
            Norm => ("norm", a),
            Guard => {
                return Some(format!(
                    "guarded({}, {} != 0)",
                    p.print(&a[0]),
                    p.print(&a[1])
                ));
            }
            UnitVectors | EuclideanSpace | SO | SE => (kind.name(), a),
            Ray => {
                return Some(format!(
                    "Ray(origin={}, direction={})",
                    p.print(&a[0]),
                    p.print(&a[1])
                ));
            }
            Plane => {
                return Some(format!(
                    "Plane(point={}, normal={})",
                    p.print(&a[0]),
                    p.print(&a[1])
                ));
            }
            RotationIdentity => ("Rotation.identity", a),
            RotationPlanar => ("Rotation.planar", &a[1..]),
            RotationQuaternion => ("Rotation.quaternion", &a[1..]),
            RotationMatrix => ("Rotation.matrix", &a[1..]),
            RotationInverse | RigidInverse => {
                return Some(format!("{}.inverse()", operand(p.print(&a[1]))));
            }
            // `left * right` applies `right` first, as the operator does.
            RotationProduct => {
                return Some(format!(
                    "({} * {})",
                    operand(p.print(&a[1])),
                    operand(p.print(&a[2]))
                ));
            }
            RotationEntry => ("rotation_entry", a),
            RotatedVector | RotatedPoint => {
                return Some(format!("{}({})", p.print(&a[1]), p.print(&a[2])));
            }
            RotationGuard | RigidGuard | AffineGuard => ("guarded", &a[1..]),
            // Keyword-only constructors print their keywords.
            Rigid => {
                return Some(format!(
                    "RigidTransform(rotation={}, translation={})",
                    p.print(&a[1]),
                    p.print(&a[2])
                ));
            }
            Affine => {
                return Some(format!(
                    "AffineTransform(linear={}, translation={})",
                    p.print(&a[1]),
                    p.print(&a[2])
                ));
            }
            Reflection => ("Reflection", &a[1..]),
            PoseRotation => return Some(format!("{}.rotation", p.print(&a[1]))),
            PoseTranslation => return Some(format!("{}.translation", p.print(&a[1]))),
            Covector => ("Covector", &a[1..]),
            World | Frame => return Some(frames::frame_name(e)?.to_owned()),
            FrameAxis => {
                return Some(format!(
                    "{}.{}_axis",
                    frames::frame_name(&a[1])?,
                    ["x", "y", "z"][as_usize(&a[2])?]
                ));
            }
            FrameOrigin => return Some(format!("{}.origin", frames::frame_name(&a[1])?)),
            FramedVector | FramedPoint => {
                return Some(format!(
                    "{} in {}",
                    p.print(&a[2]),
                    frames::frame_name(&a[1])?
                ));
            }
            RotationScalarGuard => ("guarded", a),
        };
        Some(format!("{label}({})", p.stringify(args, ", ", 0)))
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        if let (Head::FrameAxis, [_, f, i]) = parts(e)?
            && p.unicode()
        {
            return Some(Pict::new(
                &format!(
                    "{}̂_{}",
                    ["x", "y", "z"][as_usize(i)?],
                    frames::frame_name(f)?
                ),
                0,
            ));
        }
        let (Head::RealComponent, [v, i]) = parts(e)? else {
            return None;
        };
        if !p.unicode() {
            return None;
        }
        let digits = as_usize(i)?.to_string();
        let index: String = digits
            .bytes()
            .map(|d| char::from_u32(0x2080 + u32::from(d - b'0')).unwrap())
            .collect();
        Some(Pict::new(&format!("{}{index}", name(v)?), 0))
    }
}
