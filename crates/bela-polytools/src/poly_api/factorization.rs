use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiFactorizationContext {
    /// `Poly.sqf_part()`.
    fn poly_sqf_part(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.is_sqf`, `Poly.is_irreducible`.
    fn poly_is_sqf(&self, f: &Poly) -> Result<bool>;
    fn poly_is_irreducible(&self, f: &Poly) -> Result<bool>;
    /// `Poly.factor_list()` and `Poly.sqf_list()`, public.
    fn poly_factor_list_pub(&self, f: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)>;
    fn poly_sqf_list_pub(&self, f: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)>;
    /// `Poly.sqf_list_include(all)`: the factors with the content merged
    /// into the first.
    fn poly_sqf_list_include(&self, f: &Poly, all: bool) -> Result<Vec<(Poly, usize)>>;
}

impl PolyApiFactorizationContext for crate::Context {
    fn poly_sqf_part(&self, f: &Poly) -> Result<Poly> {
        let h = sq::dmp_sqf_part(&f.rep, Self::lev(f), &f.dom).map_err(poly_err)?;
        Ok(self.poly_per(f, h))
    }
    fn poly_is_sqf(&self, f: &Poly) -> Result<bool> {
        sq::dmp_sqf_p(&f.rep, Self::lev(f), &f.dom).map_err(poly_err)
    }
    fn poly_is_irreducible(&self, f: &Poly) -> Result<bool> {
        bela_polys::factorization::dmp_irreducible_p(&f.rep, Self::lev(f), &f.dom)
            .map_err(poly_err)
    }
    fn poly_factor_list_pub(&self, f: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)> {
        self.poly_factor_list(f)
    }
    fn poly_sqf_list_pub(&self, f: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)> {
        self.poly_sqf_list(f)
    }
    fn poly_sqf_list_include(&self, f: &Poly, all: bool) -> Result<Vec<(Poly, usize)>> {
        let fs = bela_polys::sqfreetools::dmp_sqf_list_include(&f.rep, Self::lev(f), &f.dom, all)
            .map_err(poly_err)?;
        Ok(fs
            .into_iter()
            .map(|(g, k)| (self.poly_per(f, g), k))
            .collect())
    }
}
