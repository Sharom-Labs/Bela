use super::*;

mod isolating;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootsNumericalContext {
    /// `Poly.nroots(n, maxsteps, cleanup)`: the roots by mpmath's
    /// `polyroots` at `n` digits, real roots first.
    fn poly_nroots(&self, f: &Poly, n: i64, maxsteps: usize, cleanup: bool) -> Result<Vec<Expr>>;
}

impl RootsNumericalContext for crate::Context {
    fn poly_nroots(&self, f: &Poly, n: i64, maxsteps: usize, cleanup: bool) -> Result<Vec<Expr>> {
        use bela_mp::mpf::{self as mp, Mpf, Rnd};
        use bela_mp::polyroots::{Num, polyroots};
        if f.gens.len() > 1 {
            return Err(Error::Polynomial(format!(
                "MultivariatePolynomialError: Cannot compute numerical roots of {}",
                self.poly_str(f)
            )));
        }
        let deg = self.deg(f);
        if deg <= 0 {
            return Ok(vec![]);
        }
        let prec = crate::build::evalf::dps_to_prec(n);
        let rnd = Rnd::Nearest;
        let cs = self.coeffs(f)?;
        let exact_int = |e: &Expr| -> BigInt {
            match e.as_number() {
                Some(Number::Integer(i)) => i.to_big(),
                _ => unreachable!("an integer coefficient"),
            }
        };
        let integral = match f.dom {
            Dom::ZZ => Some(cs.iter().map(exact_int).collect::<Vec<_>>()),
            Dom::QQ => {
                let rats: Vec<num_rational::BigRational> = cs
                    .iter()
                    .map(|c| c.as_number().unwrap().to_big_rational().unwrap())
                    .collect();
                let fac = rats.iter().fold(BigInt::from(1), |a, r| a.lcm(r.denom()));
                Some(
                    rats.iter()
                        .map(|r| r.numer() * (&fac / r.denom()))
                        .collect(),
                )
            }
            _ => None,
        };
        if maxsteps >= 50
            && cleanup
            && let Some(roots) = integral
                .as_ref()
                .and_then(|c| isolating::rounded_real_roots(c, prec))
        {
            return Ok(roots
                .into_iter()
                .map(|r| self.float_mpf(r, prec, true))
                .collect());
        }
        let nums: Vec<Num> = match integral {
            Some(cs) => cs
                .into_iter()
                .map(|c| Num::Real(mp::from_int(c, 0, rnd)))
                .collect(),
            None => {
                let mut out = vec![];
                for c in &cs {
                    let v = self
                        .evalf(c, n, &crate::build::evalf::EvalfOptions::default())
                        .map_err(|_| self.numerical_expected(f))?;
                    let (re, im) = self.as_real_imag_full(&v, true);
                    let part = |x: &Expr| -> Result<Mpf> {
                        self.as_mpf_val(x, prec)
                            .map(|m| mp::mpf_pos(&m, prec, rnd))
                            .ok_or_else(|| self.numerical_expected(f))
                    };
                    out.push(Num::Complex((part(&re)?, part(&im)?)));
                }
                out
            }
        };
        // Follow mpmath's sequential divisions and SymPy's two guard-
        // precision attempts. The product variant changes rounded roots
        // and even their real/complex cleanup near repeated roots.
        let roots = polyroots(&nums, prec, maxsteps, cleanup, deg * 10)
            .or_else(|_| polyroots(&nums, prec, maxsteps, cleanup, deg * 15))
            .map_err(|_| {
                Error::NoConvergence(format!(
                    "convergence to root failed; try n < {n} or maxsteps > {maxsteps}"
                ))
            })?;
        // `sorted(roots, key=lambda r: (1 if r.imag else 0, r.real,
        // abs(r.imag), sign(r.imag)))`
        let mut roots = roots;
        roots.sort_by(|a, b| {
            let key = |r: &Num| {
                let im = r.im();
                let nz = im != Mpf::zero();
                (
                    nz,
                    r.re(),
                    mp::mpf_abs(&im, prec, rnd),
                    mp::mpf_cmp(&im, &Mpf::zero()),
                )
            };
            let (ka, kb) = (key(a), key(b));
            ka.0.cmp(&kb.0)
                .then_with(|| mp::mpf_cmp(&ka.1, &kb.1).cmp(&0))
                .then_with(|| mp::mpf_cmp(&ka.2, &kb.2).cmp(&0))
                .then_with(|| ka.3.cmp(&kb.3))
        });
        Ok(roots
            .into_iter()
            .map(|r| match r {
                Num::Real(x) => self.float_mpf(x, prec, true),
                Num::Complex((x, y)) => {
                    let re = self.float_mpf(x, prec, true);
                    let im = self.r_mul(&self.float_mpf(y, prec, true), &self.imaginary_unit());
                    self.r_add(&re, &im)
                }
            })
            .collect())
    }
}
