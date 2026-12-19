use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiGcdContext {
    /// `Poly.gcd`, `Poly.lcm`, `Poly.cofactors`.
    fn poly_gcd2(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_cofactors(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Poly)>;
    fn poly_lcm2(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    /// `Poly.monic(auto=True)`: over a ring, in its field.
    fn poly_monic(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.content()` and `Poly.primitive()`.
    fn poly_content(&self, f: &Poly) -> Expr;
    fn poly_primitive(&self, f: &Poly) -> Result<(Expr, Poly)>;
}

impl PolyApiGcdContext for crate::Context {
    fn poly_gcd2(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        Ok(self.poly_cofactors(f, g)?.0)
    }
    fn poly_cofactors(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Poly)> {
        let (f, g) = self.poly_unify(f, g)?;
        let (h, a, b) =
            eu::dmp_inner_gcd(&f.rep, &g.rep, Self::lev(&f), &f.dom).map_err(poly_err)?;
        Ok((
            self.poly_per(&f, h),
            self.poly_per(&f, a),
            self.poly_per(&f, b),
        ))
    }
    fn poly_lcm2(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        let h = eu::dmp_lcm(&f.rep, &g.rep, Self::lev(&f), &f.dom).map_err(poly_err)?;
        Ok(self.poly_per(&f, h))
    }
    fn poly_monic(&self, f: &Poly) -> Result<Poly> {
        let f = if f.dom.is_field() {
            f.clone()
        } else {
            self.poly_set_domain(f, &f.dom.get_field())?
        };
        let h = dt::dmp_ground_monic(&f.rep, Self::lev(&f), &f.dom).map_err(poly_err)?;
        Ok(self.poly_per(&f, h))
    }
    fn poly_content(&self, f: &Poly) -> Expr {
        super::super::poly::dom_coef_to_expr(
            self,
            &dt::dmp_ground_content(&f.rep, Self::lev(f), &f.dom),
            &f.dom,
        )
    }
    fn poly_primitive(&self, f: &Poly) -> Result<(Expr, Poly)> {
        let (c, h) = dt::dmp_ground_primitive(&f.rep, Self::lev(f), &f.dom).map_err(poly_err)?;
        Ok((
            super::super::poly::dom_coef_to_expr(self, &c, &f.dom),
            self.poly_per(f, h),
        ))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiGcdContextInternal {
    /// `per(rep, remove=0)`: drop the first generator, or give the domain
    /// element for a univariate poly.
    fn per_remove0(
        &self,
        f: &Poly,
        rep: &db::Dmp,
        ground: Option<Coef>,
    ) -> std::result::Result<Poly, Expr>;
}

impl PolyApiGcdContextInternal for crate::Context {
    fn per_remove0(
        &self,
        f: &Poly,
        rep: &db::Dmp,
        ground: Option<Coef>,
    ) -> std::result::Result<Poly, Expr> {
        match ground {
            Some(c) => Err(super::super::poly::dom_coef_to_expr(self, &c, &f.dom)),
            None => Ok(self.poly_with(rep.clone(), f.gens[1..].to_vec(), f.dom.clone())),
        }
    }
}
