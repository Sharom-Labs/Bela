//! What vectors and dyadics share (SymPy's `BasisDependent`): the base
//! instances, the sums ([`add`]) and products ([`mul`]) that keep them in
//! their own classes, and the Python operators on them ([`arith`]).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod add;
pub mod arith;
pub mod mul;

use super::{is_base_vector, is_coordsys, type_error, value_error};
use crate::error::Result;
use crate::expr::{Compound, Expr};

/// The index of `index` if it is 0, 1 or 2.
fn small_index(index: &Expr) -> Option<i64> {
    match index.as_number() {
        Some(crate::Number::Integer(i)) => i.to_i64().filter(|i| (0..3).contains(i)),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BasisContext {
    /// `BaseVector(index, system)`.
    fn base_vector(&self, index: &Expr, system: &Expr) -> Result<Expr>;
    /// `BaseScalar(index, system)`.
    fn base_scalar(&self, index: &Expr, system: &Expr) -> Result<Expr>;
    /// `BaseDyadic(vector1, vector2)`: the zero dyadic when either is the
    /// zero vector.
    fn base_dyadic(&self, v1: &Expr, v2: &Expr) -> Result<Expr>;
    /// The base vectors of a system, `(C.i, C.j, C.k)`.
    fn base_vectors(&self, system: &Expr) -> [Expr; 3];
    /// The base scalars of a system, `(C.x, C.y, C.z)`.
    fn base_scalars(&self, system: &Expr) -> [Expr; 3];
}

impl BasisContext for crate::Context {
    fn base_vector(&self, index: &Expr, system: &Expr) -> Result<Expr> {
        let Some(i) = small_index(index) else {
            return Err(value_error("index must be 0, 1 or 2"));
        };
        if !is_coordsys(system) {
            return Err(type_error("system should be a CoordSys3D"));
        }
        Ok(self.vnode(Compound::BaseVector, vec![self.int(i), system.clone()]))
    }
    fn base_scalar(&self, index: &Expr, system: &Expr) -> Result<Expr> {
        if !is_coordsys(system) {
            return Err(type_error("system should be a CoordSys3D"));
        }
        let Some(i) = small_index(index) else {
            return Err(value_error("Invalid index specified."));
        };
        Ok(self.vnode(Compound::BaseScalar, vec![self.int(i), system.clone()]))
    }
    fn base_dyadic(&self, v1: &Expr, v2: &Expr) -> Result<Expr> {
        let ok = |v: &Expr| is_base_vector(v) || super::class(v) == Some(Compound::VectorZero);
        if !ok(v1) || !ok(v2) {
            return Err(type_error(
                "BaseDyadic cannot be composed of non-base vectors",
            ));
        }
        if !is_base_vector(v1) || !is_base_vector(v2) {
            return Ok(self.basis_zero(super::Family::Dyadic));
        }
        Ok(self.vnode(Compound::BaseDyadic, vec![v1.clone(), v2.clone()]))
    }
    fn base_vectors(&self, system: &Expr) -> [Expr; 3] {
        [0, 1, 2].map(|i| self.vnode(Compound::BaseVector, vec![self.int(i), system.clone()]))
    }
    fn base_scalars(&self, system: &Expr) -> [Expr; 3] {
        [0, 1, 2].map(|i| self.vnode(Compound::BaseScalar, vec![self.int(i), system.clone()]))
    }
}
