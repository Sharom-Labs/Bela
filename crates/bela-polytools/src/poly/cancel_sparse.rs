//! Infer cancellation polynomials directly in a sparse ring. Expanding an
//! exponential can infer many independent generators; converting to dense
//! polynomials before a monomial GCD needlessly expands the representation.
#[allow(unused_imports)]
use crate::prelude::*;

use super::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolyCancelSparseContextInternal {
    /// `f` is the expression `p/q` came from: without generators
    /// (`PolificationFailed`) cancel returns `f.expand()`.
    fn cancel_sparse(&self, f: &Expr, p: &Expr, q: &Expr) -> Result<Expr>;
    /// `R, (F, G) = sring((p, q))`, then `F.cancel(G)` as an expression:
    /// in machine-word monomials, or in arbitrary-size ones (`big`), where
    /// `None` means the GCD needs the full degrees.
    #[allow(clippy::type_complexity)]
    fn cancel_sparse_terms(
        &self,
        f: &Expr,
        reps: Vec<Vec<(Vec<Integer>, Expr)>>,
        gens: Vec<Expr>,
        big: bool,
    ) -> Result<Option<Expr>>;
}

impl PolyCancelSparseContextInternal for crate::Context {
    fn cancel_sparse(&self, f: &Expr, p: &Expr, q: &Expr) -> Result<Expr> {
        let opts = PolyOpts::default();
        // The same expansion, generator inference, validation and coefficient
        // conversion as parallel_poly_from_expr_opts, without a dense round trip.
        let exprs = [self.expand_(p), self.expand_(q)];
        self.poly_nc_exprs(&exprs)?;
        // Monomials of any exponents, as SymPy's `sring` builds them. The
        // machine-word ring takes them unless one doesn't fit.
        let (reps, gens) = with_whole_monomials(|| self.dicts_opts(&exprs, &opts))?;
        let fits = reps
            .iter()
            .flatten()
            .all(|(m, _)| m.iter().all(monom_exponent_fits));
        if !fits
            && let Some(result) = self.cancel_sparse_terms(f, reps.clone(), gens.clone(), true)?
        {
            return Ok(result);
        }
        let (reps, gens) = if fits {
            (reps, gens)
        } else {
            // SymPy's GCD needs the full degrees here (it doesn't finish):
            // powers too large for a monomial stay whole where that gives
            // the same answer (see `poly_power_inferred`).
            self.dicts_opts(&exprs, &opts)?
        };
        Ok(self
            .cancel_sparse_terms(f, reps, gens, false)?
            .expect("machine-word cancellation"))
    }
    #[allow(clippy::type_complexity)]
    fn cancel_sparse_terms(
        &self,
        f: &Expr,
        reps: Vec<Vec<(Vec<Integer>, Expr)>>,
        gens: Vec<Expr>,
        big: bool,
    ) -> Result<Option<Expr>> {
        let opts = PolyOpts::default();
        if gens.is_empty() {
            return Ok(Some(self.expand_(f)));
        }
        if gens
            .iter()
            .any(|g| matches!(g.node(), Node::Func(crate::Func::Piecewise, _)))
        {
            return Err(Error::Polynomial(
                "Piecewise generators do not make sense".into(),
            ));
        }
        let all: Vec<Expr> = reps
            .iter()
            .flat_map(|r| r.iter().map(|(_, c)| c.clone()))
            .collect();
        let (dom, coeffs) = self.construct_domain_opts(&all, &opts)?;
        let ring = PolyRing::new(gens.iter().map(expr_gen).collect(), dom);
        let mut coeffs = coeffs.into_iter();
        let mut coeff = || coeffs.next().expect("one converted coefficient per term");
        // A term `c*g1**e1*...`; zero exponents are `None`.
        let term = |c: &Coef, monom: &mut dyn Iterator<Item = Option<Expr>>| {
            let mut term = vec![dom_coef_to_expr(self, c, &ring.dom)];
            term.extend(
                gens.iter()
                    .zip(monom)
                    .filter_map(|(generator, exponent)| Some(self.pow_(generator, &exponent?))),
            );
            self.mul_(term)
        };
        let (num, den) = if big {
            use num_traits::Zero as _;
            use bela_polys::rings::big::BigPoly;
            let polys: Vec<_> = reps
                .into_iter()
                .map(|rep| {
                    let terms: Vec<_> = rep
                        .into_iter()
                        .map(|(m, _)| {
                            let m = m.iter().map(|e| e.to_big()).collect();
                            (m, coeff())
                        })
                        .collect();
                    BigPoly::from_terms(&ring, terms)
                })
                .collect();
            let Some((num, den)) = polys[0].cancel(&polys[1]).map_err(poly_err)? else {
                return Ok(None);
            };
            let expr = |poly: &BigPoly| {
                self.add_(
                    poly.terms
                        .iter()
                        .rev()
                        .map(|(monom, c)| {
                            term(
                                c,
                                &mut monom
                                    .iter()
                                    .map(|e| (!e.is_zero()).then(|| self.integer(e.clone()))),
                            )
                        })
                        .collect(),
                )
            };
            (expr(&num), expr(&den))
        } else {
            let polys: Vec<_> = reps
                .into_iter()
                .map(|rep| {
                    let terms: Vec<_> = rep
                        .into_iter()
                        .map(|(m, _)| (monom_usize(&m), coeff()))
                        .collect();
                    SPoly::from_terms(&ring, terms)
                })
                .collect();
            let (num, den) = polys[0].cancel(&polys[1]).map_err(poly_err)?;
            let expr = |poly: &SPoly| {
                self.add_(
                    poly.terms
                        .iter()
                        .rev()
                        .map(|(monom, c)| {
                            term(
                                c,
                                &mut monom
                                    .iter()
                                    .map(|e| (*e != 0).then(|| self.integer(BigInt::from(*e)))),
                            )
                        })
                        .collect(),
                )
            };
            (expr(&num), expr(&den))
        };
        // cancel returns P.as_expr()/Q.as_expr(), with Python arithmetic
        // dispatch (in particular, interval division), not a bare Mul.
        self.py_div(&num, &den).map(Some)
    }
}
