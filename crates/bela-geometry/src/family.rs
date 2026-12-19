//! The geometry classes as an extension family of the kernel (`crate::ext`):
//! each [`GeomClass`] a head of family `GEOM` (the legacy `Compound::Geom`
//! variant index), its index the class's discriminant, and the behaviour the
//! kernel asks of the entities.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::ext::{CountOps, ExtFamily, ExtHead, families::GEOM, flags::*};
use crate::{Compound, Context, Expr, Result};

use super::GeomClass;
use GeomClass as G;

/// The static flags of a class's head (see `crate::ext::flags`). Every
/// entity is a `Basic` that is not an `Expr`, with its own `_eval_subs`;
/// the subclasses of `GeometrySet` are sets.
const fn flags(c: GeomClass) -> u32 {
    match c {
        G::GeometryEntity | G::Point | G::Point2D | G::Point3D | G::Plane => BASIC | SUBS,
        _ => BASIC | SUBS | SET,
    }
}

impl GeomClass {
    /// The class's `Compound` head.
    pub const fn head(self) -> Compound {
        Compound::Ext(ExtHead::new(GEOM, self as u16, flags(self)))
    }

    /// The class of a head of this family.
    #[inline]
    pub fn of(k: Compound) -> Option<GeomClass> {
        match k {
            Compound::Ext(h) if h.family == GEOM => {
                GeomClass::ALL.get(usize::from(h.index)).copied()
            }
            _ => None,
        }
    }
}

fn class(h: ExtHead) -> GeomClass {
    GeomClass::ALL[usize::from(h.index)]
}

pub(super) struct GeomFamily;

impl ExtFamily for GeomFamily {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }

    fn module(&self, h: ExtHead) -> Option<&'static str> {
        Some(class(h).module())
    }

    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        cx.geom_rebuild(class(h), args)
    }

    /// `GeometryEntity._eval_subs`.
    fn subs(&self, cx: &Context, e: &Expr, old: &Expr, new: &Expr) -> Option<Result<Option<Expr>>> {
        Some(cx.geom_eval_subs(e, old, new))
    }

    /// `union_sets` registered for `GeometrySet`.
    fn union_sets(&self, cx: &Context, a: &Expr, b: &Expr) -> Option<Result<Option<Vec<Expr>>>> {
        Some(cx.geom_union_sets(a, b))
    }

    /// `intersection_sets` registered for `GeometrySet`.
    fn intersection_sets(&self, cx: &Context, a: &Expr, b: &Expr) -> Option<Result<Option<Expr>>> {
        Some(cx.geom_intersection_sets(a, b))
    }

    /// `GeometrySet._contains`.
    fn set_contains(&self, cx: &Context, s: &Expr, other: &Expr) -> Option<Result<bool>> {
        Some(cx.geom_set_contains(s, other))
    }

    /// A Point is iterable; the other entities count as `Basic`s.
    fn count_ops(&self, h: ExtHead) -> Option<CountOps> {
        Some(if class(h).is_point() {
            CountOps::Items
        } else {
            CountOps::Nodes
        })
    }

    /// `simplify` of a Point, a Plane or a bare `GeometryEntity` simplifies
    /// its arguments, as of a `Tuple`.
    fn simplify_args(&self, h: ExtHead) -> bool {
        !class(h).is_set()
    }
}

#[cfg(test)]
#[path = "family_tests.rs"]
mod tests;
