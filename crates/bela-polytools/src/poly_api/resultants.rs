use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiResultantsContext {
    /// `Poly.resultant(g)`: an expression for univariate polys, else a poly
    /// in the remaining generators.
    fn poly_resultant(&self, f: &Poly, g: &Poly) -> Result<std::result::Result<Poly, Expr>>;
    /// `Poly.resultant(g, includePRS=True)`: the resultant (as
    /// [`Context::poly_resultant`]) and the polynomial remainder sequence.
    fn poly_resultant_prs(
        &self,
        f: &Poly,
        g: &Poly,
    ) -> Result<(std::result::Result<Poly, Expr>, Vec<Poly>)>;
    /// `Poly.discriminant()`.
    fn poly_discriminant(&self, f: &Poly) -> Result<std::result::Result<Poly, Expr>>;
}

impl PolyApiResultantsContext for crate::Context {
    fn poly_resultant(&self, f: &Poly, g: &Poly) -> Result<std::result::Result<Poly, Expr>> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = Self::lev(&f);
        if u == 0 {
            let r = eu::dup_resultant(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(poly_err)?;
            return Ok(self.per_remove0(&f, &f.rep, Some(r)));
        }
        let r = eu::dmp_resultant(&f.rep, &g.rep, u, &f.dom).map_err(poly_err)?;
        Ok(self.per_remove0(&f, &r, None))
    }
    fn poly_resultant_prs(
        &self,
        f: &Poly,
        g: &Poly,
    ) -> Result<(std::result::Result<Poly, Expr>, Vec<Poly>)> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = Self::lev(&f);
        let (res, prs) = if u == 0 {
            let (r, prs) =
                eu::dup_prs_resultant(f.rep.leaf(), g.rep.leaf(), &f.dom).map_err(poly_err)?;
            let prs: Vec<_> = prs
                .into_iter()
                .map(bela_polys::densebasic::Dmp::L)
                .collect();
            (self.per_remove0(&f, &f.rep, Some(r)), prs)
        } else {
            let (r, prs) = eu::dmp_prs_resultant(&f.rep, &g.rep, u, &f.dom).map_err(poly_err)?;
            (self.per_remove0(&f, &r, None), prs)
        };
        let prs = prs.into_iter().map(|h| self.poly_per(&f, h)).collect();
        Ok((res, prs))
    }
    fn poly_discriminant(&self, f: &Poly) -> Result<std::result::Result<Poly, Expr>> {
        let u = Self::lev(f);
        if u == 0 {
            let r = eu::dup_discriminant(f.rep.leaf(), &f.dom).map_err(poly_err)?;
            return Ok(self.per_remove0(f, &f.rep, Some(r)));
        }
        let r = eu::dmp_discriminant(&f.rep, u, &f.dom).map_err(poly_err)?;
        Ok(self.per_remove0(f, &r, None))
    }
}
