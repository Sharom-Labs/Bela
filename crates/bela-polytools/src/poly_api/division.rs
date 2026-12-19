use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyApiDivisionContext {
    fn poly_div(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
    /// `Poly.rem`: the remainder, retracted on its own.
    fn poly_rem(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    /// `Poly.quo`: the quotient, retracted on its own.
    fn poly_quo(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_exquo(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    /// `Poly.div(g, auto=False)`, `rem`, `quo`, `exquo` (`which` 0..=3):
    /// the unified pair divided in its own domain (`F.rep.div(G.rep)`),
    /// without moving to a field.
    fn poly_div_in_domain(&self, f: &Poly, g: &Poly, which: u8) -> Result<Vec<Poly>>;
    /// `Poly.monic(auto=False)`: in its own domain.
    fn poly_monic_in_domain(&self, f: &Poly) -> Result<Poly>;
    /// `Poly.pdiv`, `prem`, `pquo`, `pexquo`: pseudo-division.
    fn poly_pdiv(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
    fn poly_prem(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_pquo(&self, f: &Poly, g: &Poly) -> Result<Poly>;
    fn poly_pexquo(&self, f: &Poly, g: &Poly) -> Result<Poly>;
}

impl PolyApiDivisionContext for crate::Context {
    fn poly_div(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (q, r, ring) = self.poly_divide_in_field(f, g)?;
        let mut qr = self.poly_retract_to_ring(vec![q, r], ring)?;
        let r = qr.pop().unwrap();
        Ok((qr.pop().unwrap(), r))
    }
    fn poly_rem(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (_, r, ring) = self.poly_divide_in_field(f, g)?;
        Ok(self.poly_retract_to_ring(vec![r], ring)?.pop().unwrap())
    }
    fn poly_quo(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (q, _, ring) = self.poly_divide_in_field(f, g)?;
        Ok(self.poly_retract_to_ring(vec![q], ring)?.pop().unwrap())
    }
    fn poly_exquo(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (q, r, ring) = self.poly_divide_in_field(f, g)?;
        if !db::dmp_zero_p(&r.rep, Self::lev(&r)) {
            return Err(self.exquo_failed(f, g));
        }
        Ok(self.poly_retract_to_ring(vec![q], ring)?.pop().unwrap())
    }
    fn poly_div_in_domain(&self, f: &Poly, g: &Poly, which: u8) -> Result<Vec<Poly>> {
        let (uf, ug) = self.poly_unify(f, g)?;
        let u = Self::lev(&uf);
        let k = &uf.dom;
        Ok(match which {
            0 => {
                let (q, r) = da::dmp_div(&uf.rep, &ug.rep, u, k).map_err(poly_err)?;
                vec![self.poly_per(&uf, q), self.poly_per(&uf, r)]
            }
            1 => vec![self.poly_per(&uf, da::dmp_rem(&uf.rep, &ug.rep, u, k).map_err(poly_err)?)],
            2 => vec![self.poly_per(&uf, da::dmp_quo(&uf.rep, &ug.rep, u, k).map_err(poly_err)?)],
            _ => match da::dmp_exquo(&uf.rep, &ug.rep, u, k) {
                Ok(q) => vec![self.poly_per(&uf, q)],
                Err(PolyError::ExactQuotientFailed) => return Err(self.exquo_failed(f, g)),
                Err(e) => return Err(poly_err(e)),
            },
        })
    }
    fn poly_monic_in_domain(&self, f: &Poly) -> Result<Poly> {
        match dt::dmp_ground_monic(&f.rep, Self::lev(f), &f.dom) {
            Ok(h) => Ok(self.poly_per(f, h)),
            Err(PolyError::ExactQuotientFailed) => Err(self.poly_ground_exquo_failed(f)),
            Err(e) => Err(poly_err(e)),
        }
    }
    fn poly_pdiv(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (f, g) = self.poly_unify(f, g)?;
        let (q, r) = da::dmp_pdiv(&f.rep, &g.rep, Self::lev(&f), &f.dom).map_err(poly_err)?;
        Ok((self.poly_per(&f, q), self.poly_per(&f, r)))
    }
    fn poly_prem(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (f, g) = self.poly_unify(f, g)?;
        let r = da::dmp_prem(&f.rep, &g.rep, Self::lev(&f), &f.dom).map_err(poly_err)?;
        Ok(self.poly_per(&f, r))
    }
    fn poly_pquo(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        Ok(self.poly_pdiv(f, g)?.0)
    }
    fn poly_pexquo(&self, f: &Poly, g: &Poly) -> Result<Poly> {
        let (uf, ug) = self.poly_unify(f, g)?;
        match da::dmp_pexquo(&uf.rep, &ug.rep, Self::lev(&uf), &uf.dom) {
            Ok(q) => Ok(self.poly_per(&uf, q)),
            Err(PolyError::ExactQuotientFailed) => Err(self.exquo_failed(f, g)),
            Err(e) => Err(poly_err(e)),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolyApiDivisionContextInternal {
    /// `Poly.div(g, auto=True)` and friends: over a ring, divide in its
    /// field; the quotient, the remainder and the ring to retract to.
    fn poly_divide_in_field(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Option<Dom>)>;
    /// `to_ring()` of each result when all are polynomials over `ring`
    /// (else they stay over the field): `Poly.div` and friends catch
    /// CoercionFailed, not exceptions raised while computing or formatting
    /// the failed conversion.
    fn poly_retract_to_ring(&self, ps: Vec<Poly>, ring: Option<Dom>) -> Result<Vec<Poly>>;
    /// `ExactQuotientFailed(c, lc, dom)` of `monic(auto=False)`: the first
    /// coefficient the leading one does not divide.
    fn poly_ground_exquo_failed(&self, f: &Poly) -> Error;
    /// `exc.new(f.as_expr(), g.as_expr())` of `Poly.exquo` and
    /// `Poly.pexquo`: `ExactQuotientFailed` of the expressions.
    fn exquo_failed(&self, f: &Poly, g: &Poly) -> Error;
}

impl PolyApiDivisionContextInternal for crate::Context {
    fn poly_divide_in_field(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly, Option<Dom>)> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = Self::lev(&f);
        let ring = f.dom.clone();
        let (f2, g2) = if !ring.is_field() {
            let field = ring.get_field();
            (
                self.poly_set_domain(&f, &field)?,
                self.poly_set_domain(&g, &field)?,
            )
        } else {
            (f.clone(), g.clone())
        };
        let (q, r) = da::dmp_div(&f2.rep, &g2.rep, u, &f2.dom).map_err(poly_err)?;
        let (q, r) = (self.poly_per(&f2, q), self.poly_per(&f2, r));
        Ok((q, r, (!ring.is_field()).then_some(ring)))
    }
    fn poly_retract_to_ring(&self, ps: Vec<Poly>, ring: Option<Dom>) -> Result<Vec<Poly>> {
        let Some(ring) = ring else { return Ok(ps) };
        match ps.iter().map(|p| self.poly_set_domain(p, &ring)).collect() {
            Ok(rs) => Ok(rs),
            Err(Error::Polynomial(message)) if message.starts_with("CoercionFailed: ") => Ok(ps),
            Err(error) => Err(error),
        }
    }
    fn poly_ground_exquo_failed(&self, f: &Poly) -> Error {
        let terms = self.poly_terms(f);
        let lc = &terms[0].1;
        let bad = terms.iter().skip(1).find_map(|(_, k)| {
            let q = self.div(k, lc).ok()?;
            (!matches!(q.as_number(), Some(Number::Integer(_)))).then(|| k.clone())
        });
        match bad {
            Some(k) => Error::Polynomial(format!(
                "ExactQuotientFailed: {lc} does not divide {k} in {}",
                f.dom.name()
            )),
            None => Error::Polynomial("ExactQuotientFailed: exact quotient failed".into()),
        }
    }
    fn exquo_failed(&self, f: &Poly, g: &Poly) -> Error {
        Error::Polynomial(format!(
            "ExactQuotientFailed: {} does not divide {}",
            crate::display::to_str(&self.poly_as_expr(g)),
            crate::display::to_str(&self.poly_as_expr(f))
        ))
    }
}
