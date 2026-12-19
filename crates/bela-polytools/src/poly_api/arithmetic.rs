use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiArithmeticContext {
    /// `f + g`, `f - g`, `f * g` for polys (unified first).
    fn poly_add(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_sub(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_mul2(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_neg(&self, f: &Poly) -> Poly;
    fn poly_pow(&self, f: &Poly, n: usize) -> Poly;
}

impl PolyApiArithmeticContext for crate::Context {
    fn poly_add(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        Ok(self.poly_per(&f, da::dmp_add(&f.rep, &g.rep, Self::lev(&f), &f.dom)))
    }
    fn poly_sub(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        Ok(self.poly_per(&f, da::dmp_sub(&f.rep, &g.rep, Self::lev(&f), &f.dom)))
    }
    fn poly_mul2(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        Ok(self.poly_per(&f, da::dmp_mul(&f.rep, &g.rep, Self::lev(&f), &f.dom)))
    }
    fn poly_neg(&self, f: &Poly) -> Poly {
        self.poly_per(f, da::dmp_neg(&f.rep, Self::lev(f), &f.dom))
    }
    fn poly_pow(&self, f: &Poly, n: usize) -> Poly {
        self.poly_per(f, da::dmp_pow(&f.rep, n, Self::lev(f), &f.dom))
    }
}
