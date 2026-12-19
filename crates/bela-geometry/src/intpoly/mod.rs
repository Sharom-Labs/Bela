//! `sympy.integrals.intpoly`: integration of polynomials over 2- and
//! 3-polytopes (Chin, Lasserre and Sukumar, 2015).
//!
//! The functions take polytopes as SymPy takes them: a `Polygon`, a list
//! of hyperplanes `((a1, a2), b)`, or a list `[vertices, *faces]` with
//! faces as indices of the vertices, all of Python numbers or SymPy
//! objects. They compute with Python's semantics ([`pyval`]), step by step
//! as SymPy does, so the results (Rational or Float, dict keys and their
//! order) are SymPy's:
//!
//! - [`integrate`]: `polytope_integrate`, `main_integrate`,
//!   `main_integrate3d`;
//! - [`reduction`]: the integrals over facets (`integration_reduction`,
//!   `integration_reduction_dynamic`, `left_integral2D/3D`,
//!   `polygon_integrate`, `lineseg_integrate`, `distance_to_side`);
//! - [`helpers`]: `decompose`, `norm`, `intersection`, `is_vertex`,
//!   `cross_product`, `gradient_terms`, `hyperplane_parameters`;
//! - [`origin`]: `best_origin` and `point_sort`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

pub mod helpers;
pub mod integrate;
pub mod origin;
pub mod pyval;
pub mod reduction;
#[cfg(test)]
mod tests;

pub use pyval::Pv;

use crate::error::{Error, Result};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IntpolyContext {
    /// The function `name` of `sympy.integrals.intpoly` on its positional
    /// arguments (the Python layer fills in the defaults).
    fn intpoly_call(&self, name: &str, a: &[Pv]) -> Result<Pv>;
}

impl IntpolyContext for crate::Context {
    fn intpoly_call(&self, name: &str, a: &[Pv]) -> Result<Pv> {
        let want = |n: usize| -> Result<()> {
            if a.len() == n {
                Ok(())
            } else {
                Err(Error::Type(format!(
                    "{name}() takes {n} arguments ({} given)",
                    a.len()
                )))
            }
        };
        match name {
            "polytope_integrate" => {
                want(4)?;
                self.ip_polytope_integrate(&a[0], &a[1], &a[2], &a[3])
            }
            "main_integrate3d" => {
                want(5)?;
                self.ip_main_integrate3d(&a[0], &a[1], &a[2], &a[3], &a[4])
            }
            "main_integrate" => {
                want(4)?;
                self.ip_main_integrate(&a[0], &a[1], &a[2], &a[3])
            }
            "polygon_integrate" => {
                want(7)?;
                self.ip_polygon_integrate(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6])
            }
            "distance_to_side" => {
                want(3)?;
                self.ip_distance_to_side(&a[0], &a[1], &a[2])
            }
            "lineseg_integrate" => {
                want(5)?;
                self.ip_lineseg_integrate(&a[0], &a[1], &a[2], &a[3], &a[4])
            }
            "integration_reduction" => {
                want(7)?;
                self.ip_integration_reduction(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6])
            }
            "left_integral2D" => {
                want(6)?;
                let m = self.ip_as_index(&a[0])?.max(0) as usize;
                self.ip_left_integral2d(m, &a[1], &a[2], &a[3], &a[4], &a[5])
            }
            "integration_reduction_dynamic" => {
                want(15)?;
                self.ip_integration_reduction_dynamic(
                    &a[0], &a[1], &a[2], &a[3], &a[4], &a[5], &a[6], &a[7], &a[8], &a[9], &a[10],
                    &a[11], &a[12], &a[13], &a[14],
                )
            }
            "left_integral3D" => {
                want(6)?;
                self.ip_left_integral3d(&a[0], &a[1], &a[2], &a[3], &a[4], &a[5])
            }
            "gradient_terms" => {
                want(2)?;
                self.ip_gradient_terms(&a[0], &a[1])
            }
            "hyperplane_parameters" => {
                want(2)?;
                self.ip_hyperplane_parameters(&a[0], &a[1])
            }
            "cross_product" => {
                want(3)?;
                self.ip_cross_product(&a[0], &a[1], &a[2])
            }
            "best_origin" => {
                want(4)?;
                self.ip_best_origin(&a[0], &a[1], &a[2], &a[3])
            }
            "decompose" => {
                want(2)?;
                let separate = self.pv_truthy(&a[1])?;
                self.ip_decompose(&a[0], separate)
            }
            "point_sort" => {
                want(3)?;
                self.ip_point_sort(&a[0], &a[1], &a[2])
            }
            "norm" => {
                want(1)?;
                self.ip_norm(&a[0])
            }
            "intersection" => {
                want(3)?;
                self.ip_intersection(&a[0], &a[1], &a[2])
            }
            "is_vertex" => {
                want(1)?;
                Ok(Pv::Bool(self.ip_is_vertex(&a[0])))
            }
            "strip" => {
                want(1)?;
                let Pv::E(e) = &a[0] else {
                    return Err(pyval::no_attribute(&a[0], "is_zero"));
                };
                let (c, m) = self.ip_strip(e)?;
                Ok(Pv::Tuple(vec![Pv::E(c), Pv::E(m)]))
            }
            _ => Err(Error::Attribute(format!(
                "module 'sympy.integrals.intpoly' has no attribute '{name}'"
            ))),
        }
    }
}
