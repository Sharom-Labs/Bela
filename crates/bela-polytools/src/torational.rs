//! `to_rational_coeffs(f)` (`sympy/polys/polytools.py`): a rescaling
//! `x -> alpha*x` or a translation `x -> x + beta` that gives a polynomial
//! over `EX` with square roots in its coefficients rational ones.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::number::Number;
use crate::poly::Poly;

/// `to_rational_coeffs`'s result.
pub enum ToRational {
    /// `(lc, alpha, g)`: `f(x) = lc*alpha**n*g(x/alpha)`.
    Rescale(Expr, Expr, Poly),
    /// `(beta, g)`: `f(x) = g(x - beta)`.
    Translate(Expr, Poly),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TorationalContext {
    /// `to_rational_coeffs(f)` for the bindings.
    fn poly_to_rational_coeffs(&self, f: &Poly) -> Result<Option<ToRational>>;
    /// `_torational_factor_list(p, x)`: the factors of `p` over `EX` from
    /// those of its rescaled or translated polynomial with rational
    /// coefficients.
    #[allow(clippy::type_complexity)]
    fn torational_factor_list(
        &self,
        p: &Expr,
        x: &Expr,
    ) -> Result<Option<(Expr, Vec<(Expr, crate::poly::Mult)>)>>;
}

impl TorationalContext for crate::Context {
    fn poly_to_rational_coeffs(&self, f: &Poly) -> Result<Option<ToRational>> {
        self.to_rational_coeffs(f)
    }
    #[allow(clippy::type_complexity)]
    fn torational_factor_list(
        &self,
        p: &Expr,
        x: &Expr,
    ) -> Result<Option<(Expr, Vec<(Expr, crate::poly::Mult)>)>> {
        let opts = crate::options::PolyOpts {
            domain: Some(self.ex_domain()),
            ..crate::options::PolyOpts::with_gens(std::slice::from_ref(x))
        };
        let p1 = self.poly_new_opts(p, &opts)?;
        let n = self.poly_degree(&p1, 0).unwrap_or(0);
        let Some(res) = self.to_rational_coeffs(&p1)? else {
            return Ok(None);
        };
        Ok(Some(match res {
            ToRational::Rescale(lc, r, g) => {
                let (c0, fs) = self.factor_list(&self.poly_as_expr(&g), &[])?;
                let rn = self.pow_(&r, &self.int(n));
                let c = self.simp(&self.mul_(vec![c0, lc, rn]))?;
                let r1 = self.simp(&self.div_(&self.one(), &r))?;
                let xr = self.mul_(vec![x.clone(), r1]);
                let mut a = vec![];
                for (z, k) in fs {
                    a.push((self.simp(&self.subs_(&z, x, &xr)?)?, k));
                }
                (c, a)
            }
            ToRational::Translate(t, g) => {
                let (c, fs) = self.factor_list(&self.poly_as_expr(&g), &[])?;
                let xt = self.sub_(x, &t);
                let mut a = vec![];
                for (z, k) in fs {
                    a.push((self.subs_(&z, x, &xt)?, k));
                }
                (c, a)
            }
        }))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TorationalContextInternal {
    fn simp(&self, e: &Expr) -> Result<Expr>;
    /// `to_rational_coeffs(f)`.
    fn to_rational_coeffs(&self, f: &Poly) -> Result<Option<ToRational>>;
    /// `_try_rescale(f, f1)`.
    fn try_rescale(&self, f: &Poly, f1: &Poly) -> Result<Option<ToRational>>;
    /// `_try_translate(f, f1)`.
    fn try_translate(&self, f: &Poly, f1: &Poly) -> Result<Option<ToRational>>;
    /// `_has_square_roots(p)`: a coefficient has a square root of a number
    /// and none has a higher root.
    fn has_square_roots(&self, p: &Poly) -> Result<bool>;
}

impl TorationalContextInternal for crate::Context {
    fn simp(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, SimplifyOpts::default())
    }
    fn to_rational_coeffs(&self, f: &Poly) -> Result<Option<ToRational>> {
        if !f.dom.is_ex() || !self.has_square_roots(f)? {
            return Ok(None);
        }
        if f.gens.len() != 1 || !f.gens[0].args().is_empty() {
            return Ok(None);
        }
        let f1 = self.poly_monic(f)?;
        if let Some(r) = self.try_rescale(f, &f1)? {
            return Ok(Some(r));
        }
        self.try_translate(f, &f1)
    }
    fn try_rescale(&self, f: &Poly, f1: &Poly) -> Result<Option<ToRational>> {
        let n = self.poly_degree(f, 0).unwrap_or(0);
        let lc = self.poly_lc(f);
        let coeffs = self.poly_all_coeffs(f1)?[1..]
            .iter()
            .map(|c| self.simp(c))
            .collect::<Result<Vec<_>>>()?;
        let m = coeffs.len();
        if m <= 1 || coeffs[m - 2].is_zero() {
            return Ok(None);
        }
        let rescale1 = self.simp(&self.div_(&coeffs[m - 2], &coeffs[m - 1]))?;
        let mut coeffs1 = vec![];
        for (i, c) in coeffs.iter().enumerate() {
            let p = self.pow_(&rescale1, &self.int(i as i64 + 1));
            let cx = self.simp(&self.mul_(vec![c.clone(), p]))?;
            if crate::assume::facts(&cx).rational() != Some(true) {
                return Ok(None);
            }
            coeffs1.push(cx);
        }
        let rescale_x = self.simp(&self.div_(&self.one(), &rescale1))?;
        let x = f.gens[0].clone();
        let mut v = vec![self.pow_(&x, &self.int(n))];
        for i in 1..=n as usize {
            let xp = self.pow_(&x, &self.int(n - i as i64));
            v.push(self.mul_(vec![coeffs1[i - 1].clone(), xp]));
        }
        let g = self.poly_new(&self.add_(v), &[], None)?;
        Ok(Some(ToRational::Rescale(lc, rescale_x, g)))
    }
    fn try_translate(&self, f: &Poly, f1: &Poly) -> Result<Option<ToRational>> {
        let n = self.poly_degree(f, 0).unwrap_or(0);
        let all = self.poly_all_coeffs(f1)?;
        let c = self.simp(&all[1])?;
        if !matches!(c.node(), Node::Add(_)) || crate::assume::facts(&c).rational() == Some(true) {
            return Ok(None);
        }
        let nonrat: Vec<Expr> = crate::order::sympy_args(&c)
            .into_iter()
            .filter(|t| crate::assume::facts(t).rational() != Some(true))
            .collect();
        let alpha = self.div_(&self.neg_(&self.add_(nonrat)), &self.int(n));
        let f2 = self.poly_shift(f1, &alpha)?;
        Ok(Some(ToRational::Translate(alpha, f2)))
    }
    fn has_square_roots(&self, p: &Poly) -> Result<bool> {
        let mut has_sq = false;
        for (_, y) in self.poly_terms(p) {
            let terms = match y.node() {
                Node::Add(_) => crate::order::sympy_args(&y),
                _ => vec![y.clone()],
            };
            for term in terms {
                // Factors performs numeric sign comparisons and combines
                // powers. Inspecting only the raw Pow nodes skips both.
                for (base, exponent) in self.factors_of(&term)?.0 {
                    if !crate::assume::is_number(&base) {
                        continue;
                    }
                    if let Some(Number::Rational(r)) = exponent.as_number() {
                        if r.denom().to_i64() == Some(2) {
                            has_sq = true;
                        } else if !r.denom().is_one() {
                            // No narrowing: arbitrary-sized denominators
                            // still count as roots of degree greater than 2.
                            return Ok(false);
                        }
                    }
                }
            }
        }
        Ok(has_sq)
    }
}
