use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyFactorizationContext {
    /// `Poly.as_expr()`.
    fn poly_as_expr(&self, p: &Poly) -> Expr;
    fn poly_per(&self, p: &Poly, rep: Dmp) -> Poly;
    /// `Poly.factor_list()`.
    fn poly_factor_list(&self, p: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)>;
    /// `Poly.sqf_list()`.
    fn poly_sqf_list(&self, p: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)>;
}

impl PolyFactorizationContext for crate::Context {
    fn poly_as_expr(&self, p: &Poly) -> Expr {
        let u = p.gens.len() - 1;
        let terms = dmp_to_dict(&p.rep, u)
            .into_iter()
            .map(|(monom, c)| {
                let mut term = vec![dom_coef_to_expr(self, &c, &p.dom)];
                for (g, &m) in p.gens.iter().zip(&monom) {
                    if m != 0 {
                        term.push(self.pow_(g, &self.int(m as i64)));
                    }
                }
                self.mul_(term)
            })
            .collect();
        self.add_(terms)
    }
    fn poly_per(&self, p: &Poly, rep: Dmp) -> Poly {
        Poly {
            rep,
            gens: p.gens.clone(),
            dom: p.dom.clone(),
        }
    }
    fn poly_factor_list(&self, p: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)> {
        let u = p.gens.len() - 1;
        let mut interrupted = None;
        let factors =
            bela_polys::factorization::dmp_factor_list_polling(&p.rep, u, &p.dom, &mut || {
                match bela_core::interrupt::check() {
                    Ok(()) => Ok(()),
                    Err(error) => {
                        interrupted = Some(error);
                        Err(PolyError::Other(
                            "polynomial factorization interrupted".into(),
                        ))
                    }
                }
            });
        if let Some(error) = interrupted {
            return Err(error);
        }
        let (c, fs) = match factors {
            // `Poly.factor_list` on a DomainError: a constant (degree 0 in
            // the first generator) is the coefficient, else the polynomial
            // is the only factor.
            Err(PolyError::Domain(_)) => {
                if bela_polys::densebasic::dmp_degree(&p.rep, u) == 0 {
                    return Ok((self.poly_as_expr(p), vec![]));
                }
                return Ok((self.one(), vec![(p.clone(), 1)]));
            }
            r => r.map_err(poly_err)?,
        };
        Ok((
            dom_coef_to_expr(self, &c, &p.dom),
            fs.into_iter()
                .map(|(g, k)| (self.poly_per(p, g), k))
                .collect(),
        ))
    }
    fn poly_sqf_list(&self, p: &Poly) -> Result<(Expr, Vec<(Poly, usize)>)> {
        let u = p.gens.len() - 1;
        let (c, fs) = sq::dmp_sqf_list(&p.rep, u, &p.dom, false).map_err(poly_err)?;
        Ok((
            dom_coef_to_expr(self, &c, &p.dom),
            fs.into_iter()
                .map(|(g, k)| (self.poly_per(p, g), k))
                .collect(),
        ))
    }
}
