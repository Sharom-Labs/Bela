//! `sympy.vector`: vector calculus in 3-D space.
//!
//! Every class is a native [`Compound`] node (see [`Compound::is_vector`]):
//! coordinate systems, base scalars and vectors, vectors and dyadics with
//! their sums, products and zeros, the unevaluated products and
//! differential operators, points, orienters and regions.
//!
//! - this module: classification of the nodes and their components;
//! - [`basis`]: the sums and products of vectors and dyadics, and the
//!   Python operators on them;
//! - [`coordsys`]: `CoordSys3D` and its relations to other systems;
//! - [`orienters`], [`point`]: the rotations and the points of systems;
//! - [`products`]: dot, cross and outer products and the vector methods;
//! - [`operators`]: gradient, divergence, curl and the Laplacian;
//! - [`functions`]: `express`, scalar potentials and the field tests;
//! - [`regions`]: `ParametricRegion` and `ImplicitRegion`, and the
//!   integrals over them; [`implicit_region`]: the methods of
//!   `ImplicitRegion` (regular and singular points, parametrization);
//! - [`hooks`]: what the core's `simplify`, `diff`, `doit`, ... do with
//!   vectors (their components), and rebuilding nodes;
//! - [`print`] (in the kernel, `crate::vector_class`): `str` and `srepr`.
//!
//! Vector-owner presentation staged for merge into bela-vector.

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod basis;
mod conic_point;
pub mod coordsys;
pub mod functions;
pub mod hooks;
pub mod implicit_region;
mod install;
pub mod operators;
pub mod orienters;
pub mod point;
pub mod print;
pub mod products;
pub mod regions;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use crate::vector_class::{
    Family, class, family, index_of, is_base_scalar, is_base_vector, is_coordsys, is_dyadic,
    is_point, is_vector, is_zero_of,
};
pub use install::install;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::vector_class::is;

/// `_op_priority`: 10 for other expressions.
pub fn priority(e: &Expr) -> f64 {
    match class(e) {
        Some(Compound::VectorZero) => 12.1,
        Some(Compound::DyadicZero) => 13.1,
        _ => match family(e) {
            Some(Family::Vector) => 12.0,
            Some(Family::Dyadic) => 13.0,
            None => 10.0,
        },
    }
}

/// Whether `e` is a number in Python's `if e:` sense: false only for a
/// numeric zero.
pub(crate) fn is_numeric_zero(e: &Expr) -> bool {
    e.as_number().is_some_and(crate::Number::is_zero)
}

/// `e.kind is NumberKind`, as SymPy's kinds decide it for the scalars a
/// sum of vectors can hold (`Function`s other than `exp` have no kind).
pub(crate) fn is_number_kind(e: &Expr) -> bool {
    use crate::expr::Func;
    match e.node() {
        Node::Number(_) => true,
        Node::Special(s) => !s.is_boolean(),
        Node::Symbol(_) => crate::assume::commutes(e),
        Node::Add(a) => a.iter().all(is_number_kind),
        Node::Mul(a) => a.iter().all(is_number_kind),
        Node::Pow([b, x]) => is_number_kind(x) && is_number_kind(b),
        Node::Func(Func::Exp, _) => true,
        Node::Compound(Compound::BaseScalar, _) => true,
        Node::Compound(Compound::Derivative, a) => is_number_kind(&a[0]),
        _ => false,
    }
}

/// `isinstance(e.kind, VectorKind)`.
pub(crate) fn is_vector_kind(e: &Expr) -> bool {
    if is_vector(e) {
        return true;
    }
    match e.node() {
        // Mul._kind_dispatcher: a number times a vector is a vector.
        Node::Mul(a) => {
            let vectors = a.iter().filter(|f| is_vector_kind(f)).count();
            vectors == 1 && a.iter().all(|f| is_vector_kind(f) || is_number_kind(f))
        }
        _ => false,
    }
}

/// The unevaluated products and operators a product of a scalar and a
/// base vector keeps apart from its measure number.
pub(crate) fn is_extra_factor(e: &Expr) -> bool {
    matches!(
        class(e),
        Some(Compound::Cross | Compound::Dot | Compound::Curl | Compound::Gradient)
    )
}

/// Whether `x` occurs in `e`.
pub(crate) fn contains(e: &Expr, x: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e)).contains(x)
}

pub(crate) fn type_error(m: impl Into<String>) -> Error {
    Error::Type(m.into())
}

pub(crate) fn value_error(m: impl Into<String>) -> Error {
    Error::InvalidArgument(m.into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootContext {
    /// `VectorZero()` or `DyadicZero()`.
    fn basis_zero(&self, fam: Family) -> Expr;
    /// `Vector.zero`.
    fn vector_zero(&self) -> Expr;
    /// `Del()`.
    fn del_op(&self) -> Expr;
    /// The base instance and the measure number of a base vector or dyadic
    /// or of their product with a scalar: for a product, the measure is
    /// the product of the factors other than the base and the unevaluated
    /// operators (`Cross`, `Dot`, `Curl`, `Gradient`) it holds.
    fn base_and_measure(&self, e: &Expr) -> Option<(Expr, Expr)>;
    /// `e.components`: each base vector (or dyadic) and its measure
    /// number, in the order of the terms.
    fn components(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>>;
}

impl RootContext for crate::Context {
    fn basis_zero(&self, fam: Family) -> Expr {
        install();
        self.intern(Node::Compound(fam.zero(), Box::new([])))
    }
    fn vector_zero(&self) -> Expr {
        self.basis_zero(Family::Vector)
    }
    fn del_op(&self) -> Expr {
        self.vnode(Compound::Del, Vec::new())
    }
    fn base_and_measure(&self, e: &Expr) -> Option<(Expr, Expr)> {
        match class(e)? {
            Compound::BaseVector | Compound::BaseDyadic => Some((e.clone(), self.one())),
            Compound::VectorMul | Compound::DyadicMul => {
                let base = e
                    .args()
                    .iter()
                    .find(|a| is_base_vector(a) || is(a, Compound::BaseDyadic))?
                    .clone();
                let measure = e
                    .args()
                    .iter()
                    .filter(|a| **a != base && !is_extra_factor(a))
                    .cloned()
                    .collect();
                Some((base, self.mul_(measure)))
            }
            _ => None,
        }
    }
    fn components(&self, e: &Expr) -> Result<Vec<(Expr, Expr)>> {
        match class(e) {
            Some(Compound::VectorZero | Compound::DyadicZero) => Ok(Vec::new()),
            Some(Compound::VectorAdd | Compound::DyadicAdd) => {
                let mut out = Vec::with_capacity(e.args().len());
                for t in e.args() {
                    out.extend(self.components(t)?);
                }
                Ok(out)
            }
            _ => match self.base_and_measure(e) {
                Some(bm) => Ok(vec![bm]),
                None => Err(Error::Attribute(format!(
                    "'{}' object has no attribute 'components'",
                    crate::order::class_name(e)
                ))),
            },
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RootContextInternal {
    fn vnode(&self, k: Compound, args: Vec<Expr>) -> Expr;
    /// The system of a base vector or scalar (its second argument).
    fn system_of(&self, e: &Expr) -> Expr;
}

impl RootContextInternal for crate::Context {
    fn vnode(&self, k: Compound, args: Vec<Expr>) -> Expr {
        install();
        self.intern(Node::Compound(k, args.into()))
    }
    fn system_of(&self, e: &Expr) -> Expr {
        e.args()[1].clone()
    }
}

pub mod legacy;

// From the kernel's `vector_behavior` module.
pub mod class_print;
