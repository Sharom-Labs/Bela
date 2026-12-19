//! `Poly.real_roots()` (`CRootOf.real_roots` in
//! `sympy/polys/rootoftools.py`) for polynomials with rational
//! coefficients.
//!
//! The roots come from [`crate::rootof`].
#[allow(unused_imports)]
use crate::prelude::*;

use super::poly::Poly;
use crate::error::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RealRootsContext {
    /// `Poly.real_roots(multiple=False)`: the distinct real roots in
    /// increasing order with their multiplicities.
    fn poly_real_roots(&self, p: &Poly) -> Result<Vec<(Expr, usize)>>;
}

impl RealRootsContext for crate::Context {
    fn poly_real_roots(&self, p: &Poly) -> Result<Vec<(Expr, usize)>> {
        let mut out: Vec<(Expr, usize)> = vec![];
        for r in self.rootof_real_roots(p, true)? {
            match out.last_mut() {
                Some((last, k)) if *last == r => *k += 1,
                _ => out.push((r, 1)),
            }
        }
        Ok(out)
    }
}
