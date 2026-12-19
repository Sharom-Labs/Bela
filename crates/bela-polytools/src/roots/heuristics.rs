use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsHeuristicsContextInternal {
    /// `_try_heuristics(f)`.
    fn try_heuristics(&self, f: &Poly, opts: RootsOpts) -> Result<Vec<(Expr, bool)>>;
    fn specialize_root_coefficients(&self, f: &Poly, back: Option<&ExprMap<Expr>>) -> Result<Poly>;
    fn try_heuristics_specialized(
        &self,
        f: &Poly,
        opts: RootsOpts,
        back: Option<&ExprMap<Expr>>,
    ) -> Result<Vec<(Expr, bool)>>;
    /// `_try_decompose(f)`.
    fn try_decompose(&self, f: &Poly, opts: RootsOpts) -> Result<Vec<(Expr, bool)>>;
    fn try_decompose_specialized(
        &self,
        f: &Poly,
        opts: RootsOpts,
        back: Option<&ExprMap<Expr>>,
    ) -> Result<Vec<(Expr, bool)>>;
}

impl RootsHeuristicsContextInternal for crate::Context {
    fn try_heuristics(&self, f: &Poly, opts: RootsOpts) -> Result<Vec<(Expr, bool)>> {
        self.try_heuristics_specialized(f, opts, None)
    }
    // Polynomial algorithms need the formal field, but the radical formulas
    // in 1.14 read actual expression coefficients. Specializing the completed
    // radicals instead changes their form: sqrt(4 - oo*x) is not the stored
    // expression sqrt(16 - oo*x)/2.
    fn specialize_root_coefficients(&self, f: &Poly, back: Option<&ExprMap<Expr>>) -> Result<Poly> {
        let Some(back) = back else {
            return Ok(f.clone());
        };
        let cs: Vec<_> = self
            .poly_all_coeffs(f)?
            .iter()
            .map(|c| self.xreplace_one(c, back))
            .collect();
        let (dom, cs) = self.construct_domain(&cs)?;
        Ok(Poly {
            rep: bela_polys::densebasic::Dmp::L(cs),
            gens: f.gens.clone(),
            dom,
        })
    }
    fn try_heuristics_specialized(
        &self,
        f: &Poly,
        opts: RootsOpts,
        back: Option<&ExprMap<Expr>>,
    ) -> Result<Vec<(Expr, bool)>> {
        if self.is_ground(f) {
            return Ok(vec![]);
        }
        if self.length(f) <= 1 {
            return Ok(vec![(self.zero(), false); self.deg(f) as usize]);
        }
        if self.length(f) == 2 {
            if self.deg(f) == 1 {
                return self
                    .roots_linear(&self.specialize_root_coefficients(f, back)?)?
                    .iter()
                    .map(|r| self.cancel(r, &[]).map(|r| (r, false)))
                    .collect();
            }
            return self
                .roots_binomial(&self.specialize_root_coefficients(f, back)?)
                .map(|rs| rs.into_iter().map(|r| (r, false)).collect());
        }
        let mut result = vec![];
        let mut f = f.clone();
        for i in [-1, 1] {
            let v = match self.poly_eval(&f, 0, &self.int(i))? {
                Err(e) => e,
                Ok(_) => unreachable!("univariate"),
            };
            if v.is_zero() {
                let x = f.gens[0].clone();
                let lin = self.poly_x(&self.sub_(&x, &self.int(i)), &x, false)?;
                f = self.poly_quo(&f, &lin)?;
                result.push((self.int(i), true));
                break;
            }
        }
        let n = self.deg(&f);
        let formula = self.specialize_root_coefficients(&f, back)?;
        if n == 1 {
            for r in self.roots_linear(&formula)? {
                result.push((self.cancel(&r, &[])?, false));
            }
        } else if n == 2 {
            for r in self.roots_quadratic_with_domain(&formula, &f.dom)? {
                result.push((self.cancel(&r, &[])?, false));
            }
        } else if self.poly_is_cyclotomic(&f)? {
            result.extend(self.roots_cyclotomic(&f)?.into_iter().map(|r| (r, false)));
        } else if n == 3 && opts.cubics {
            // Normalize the specialized stored coefficients in an explicit
            // formal field, not EX. Normalizing before specialization can
            // cancel a factor that actual infinity arithmetic discarded
            // (for example exp(1/2)*oo); EX normalization instead expands
            // the coefficient numerators. Both lose the reference form.
            let roots = if back.is_some() && !opts.trig {
                let monic = if let Some(formal) =
                    self.formal_rational_coefficients(std::slice::from_ref(&formula), true)?
                {
                    self.poly_monic(&formal[0])?
                } else {
                    self.specialize_root_coefficients(&self.poly_monic(&f)?, back)?
                };
                self.roots_cubic_monic_coefficients(&self.coeffs(&monic)?)?
            } else {
                self.roots_cubic(&formula, opts.trig)?
            };
            result.extend(roots.into_iter().map(|r| (r, false)));
        } else if n == 4 && opts.quartics {
            result.extend(
                self.roots_quartic(&formula)?
                    .into_iter()
                    .map(|r| (r, false)),
            );
        } else if n == 5 && opts.quintics {
            result.extend(
                self.roots_quintic(&formula)?
                    .into_iter()
                    .map(|r| (r, false)),
            );
        }
        Ok(result)
    }
    fn try_decompose(&self, f: &Poly, opts: RootsOpts) -> Result<Vec<(Expr, bool)>> {
        self.try_decompose_specialized(f, opts, None)
    }
    fn try_decompose_specialized(
        &self,
        f: &Poly,
        opts: RootsOpts,
        back: Option<&ExprMap<Expr>>,
    ) -> Result<Vec<(Expr, bool)>> {
        let factors = self.poly_decompose(f)?;
        let mut roots = self.try_heuristics_specialized(&factors[0], opts, back)?;
        let x = &f.gens[0];
        for cf in &factors[1..] {
            let previous = std::mem::take(&mut roots);
            for (r, _) in previous {
                let g = self.poly_sub(cf, &self.poly_x(&r, x, false)?)?;
                roots.extend(self.try_heuristics_specialized(&g, opts, back)?);
            }
        }
        Ok(roots)
    }
}
