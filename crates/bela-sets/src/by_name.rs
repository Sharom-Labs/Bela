//! Set classes by SymPy class name, as their constructors build them:
//! `set_new(set_class("Interval"), [a, b, false, false], true)`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};

/// The set class (or `Contains`) named `name`.
pub fn set_class(name: &str) -> Option<Compound> {
    use Compound as K;
    Some(match name {
        "EmptySet" => K::EmptySet,
        "UniversalSet" => K::UniversalSet,
        "Reals" => K::Reals,
        "Naturals" => K::Naturals,
        "Naturals0" => K::Naturals0,
        "Integers" => K::Integers,
        "Rationals" => K::Rationals,
        "Complexes" => K::Complexes,
        "Interval" => K::Interval,
        "FiniteSet" => K::FiniteSet,
        "Union" => K::Union,
        "Intersection" => K::Intersection,
        "Complement" => K::Complement,
        "SymmetricDifference" => K::SymmetricDifference,
        "ProductSet" => K::ProductSet,
        "Range" => K::Range,
        "Contains" => K::Contains,
        "Set" => K::Set,
        "ConditionSet" => K::ConditionSet,
        "DisjointUnion" => K::DisjointUnion,
        "ImageSet" => K::ImageSet,
        "CartesianComplexRegion" => K::CartesianComplexRegion,
        "PolarComplexRegion" => K::PolarComplexRegion,
        "PowerSet" => K::PowerSet,
        "MatrixSet" => K::MatrixSet,
        _ => return None,
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ByNameContext {
    /// The set (or `Contains`) of class `k` with the arguments `a` (in the
    /// class's order: `Interval(start, end, left_open, right_open)`),
    /// evaluated as the class does, or built as given.
    fn set_new(&self, k: Compound, a: Vec<Expr>, evaluate: bool) -> Result<Expr>;
}

impl ByNameContext for crate::Context {
    fn set_new(&self, k: Compound, a: Vec<Expr>, evaluate: bool) -> Result<Expr> {
        crate::install();
        use Compound as K;
        if !evaluate && !matches!(k, K::FiniteSet | K::Union | K::Intersection | K::PowerSet) {
            return self.set_unevaluated(k, a);
        }
        let need = |n: usize| {
            if a.len() == n {
                Ok(())
            } else {
                Err(Error::Type(format!(
                    "{}() takes {n} arguments ({} given)",
                    k.name(),
                    a.len()
                )))
            }
        };
        match k {
            K::Interval => {
                need(4)?;
                self.interval_new(&a[0], &a[1], &a[2], &a[3])
            }
            K::FiniteSet => self.finite_set(a, evaluate),
            K::Union => self.set_union(a, evaluate),
            K::Intersection => self.set_intersection(a, evaluate),
            K::Complement => {
                need(2)?;
                self.set_complement(&a[0], &a[1], true)
            }
            K::SymmetricDifference => {
                need(2)?;
                self.set_symmetric_difference(&a[0], &a[1], true)
            }
            K::ProductSet => self.product_set(a),
            K::Range => self.range_new(&a),
            K::Contains => {
                need(2)?;
                self.contains_new(&a[0], &a[1], true)
            }
            K::Set => self.set_unevaluated(k, a),
            K::ConditionSet => {
                need(3)?;
                self.condition_set(&a[0], &a[1], &a[2])
            }
            K::DisjointUnion => self.disjoint_union(a),
            K::ImageSet => {
                let Some((f, sets)) = a.split_first() else {
                    return Err(Error::Type("ImageSet needs a Lambda and sets".into()));
                };
                self.imageset_new(f, sets.to_vec())
            }
            K::CartesianComplexRegion => {
                need(1)?;
                self.cartesian_complex_region(&a[0])
            }
            K::PolarComplexRegion => {
                need(1)?;
                self.polar_complex_region(&a[0])
            }
            K::PowerSet => {
                need(1)?;
                self.power_set(&a[0])
            }
            K::MatrixSet => {
                need(3)?;
                self.matrix_set(&a[0], &a[1], &a[2])
            }
            _ => Ok(self.set_singleton(k)),
        }
    }
}
