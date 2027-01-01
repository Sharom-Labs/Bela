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

/// `sorted(roots, key=lambda r: (1 if r.imag else 0, r.real, abs(r.imag),
/// sign(r.imag)))`, for the real and imaginary parts.
fn root_order(
    a: &(bela_mp::mpf::Mpf, bela_mp::mpf::Mpf),
    b: &(bela_mp::mpf::Mpf, bela_mp::mpf::Mpf),
    prec: i64,
) -> std::cmp::Ordering {
    use bela_mp::mpf::{self as mp, Mpf, Rnd};
    let zero = Mpf::zero();
    let size = |x: &Mpf| mp::mpf_abs(x, prec, Rnd::Nearest);
    (a.1 != zero)
        .cmp(&(b.1 != zero))
        .then_with(|| mp::mpf_cmp(&a.0, &b.0).cmp(&0))
        .then_with(|| mp::mpf_cmp(&size(&a.1), &size(&b.1)).cmp(&0))
        .then_with(|| mp::mpf_cmp(&a.1, &zero).cmp(&mp::mpf_cmp(&b.1, &zero)))
}

impl RootsNumericalContext for crate::Context {
    fn poly_nroots(&self, f: &Poly, n: i64, maxsteps: usize, cleanup: bool) -> Result<Vec<Expr>> {
        use bela_mp::mpf::{self as mp, Mpf, Rnd};
        use bela_mp::polyroots::{Num, polyroots, polyroots_relative, settled, smallest};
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
        // The iteration converges slowly, or not at all, to a repeated root,
        // and gives few digits of it: each square-free part has simple ones.
        if integral.is_some() {
            let (_, parts) = self.poly_sqf_list_pub(f)?;
            if parts.iter().any(|(_, multiplicity)| *multiplicity > 1) {
                let mut roots = vec![];
                for (part, multiplicity) in &parts {
                    for root in self.poly_nroots(part, n, maxsteps, cleanup)? {
                        let (re, im) = self.as_real_imag_full(&root, true);
                        let value = |e: &Expr| self.as_mpf_val(e, prec);
                        let (Some(re), Some(im)) = (value(&re), value(&im)) else {
                            return Err(self.numerical_expected(f));
                        };
                        roots.extend(std::iter::repeat_n(((re, im), root), *multiplicity));
                    }
                }
                roots.sort_by(|(a, _), (b, _)| root_order(a, b, prec));
                return Ok(roots.into_iter().map(|(_, root)| root).collect());
            }
        }
        // The size of exact coefficients.
        let exact_bits = integral
            .as_ref()
            .map(|cs| cs.iter().map(|c| c.bits() as i64).max().unwrap_or(0));
        let mut nums: Vec<Num> = match integral {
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
        // A root at zero is exact, and as a repeated one hard to converge to.
        let is_zero = |x: &Num| x.re() == Mpf::zero() && x.im() == Mpf::zero();
        let mut zeros = 0;
        while nums.len() > 1 && nums.last().is_some_and(is_zero) {
            nums.pop();
            zeros += 1;
        }
        // Follow mpmath's sequential divisions and SymPy's two guard-
        // precision attempts. The product variant changes rounded roots
        // and even their real/complex cleanup near repeated roots.
        // They stop at an absolute error, which says nothing about roots
        // much smaller than 1 (and can't be reached for very large ones).
        let small = |roots: &[Num]| {
            let bound = mp::mpf_shift(&mp::from_int(BigInt::from(1), 0, rnd), -10);
            smallest(roots, prec).is_some_and(|size| mp::mpf_lt(&size, &bound))
        };
        let roots = polyroots(&nums, prec, maxsteps, cleanup, deg * 10)
            .or_else(|_| polyroots(&nums, prec, maxsteps, cleanup, deg * 15));
        // Close roots need more guard bits than the degree tells, and more
        // steps until they separate. Only exact coefficients define them so
        // well.
        let check = |roots: &[Num], guard: i64| {
            exact_bits.is_none_or(|bits| {
                settled(&nums, roots, prec, 2 * (prec + guard + deg * 15) + bits)
            })
        };
        let roots = match roots {
            Ok(roots) if !small(&roots) && !check(&roots, 0) => {
                let steps = maxsteps.saturating_mul(4);
                let bound = mp::mpf_shift(&mp::from_int(BigInt::from(1), 0, rnd), 1 - prec);
                let negligible =
                    |x: &Mpf| cleanup && mp::mpf_lt(&mp::mpf_abs(x, prec, rnd), &bound);
                [1, 2, 4, 8]
                    .into_iter()
                    .find_map(|k| {
                        let guard = k * (prec + deg * 10);
                        polyroots(&nums, prec + guard, steps, cleanup, deg * 10 + guard)
                            .ok()
                            .filter(|roots| check(roots, guard))
                    })
                    .map(|roots| {
                        let round = |x: &Mpf| mp::mpf_pos(x, prec, rnd);
                        roots
                            .iter()
                            .map(|r| match (r.re(), r.im()) {
                                (re, im) if negligible(&im) => Num::Real(round(&re)),
                                (re, im) if negligible(&re) => {
                                    Num::Complex((Mpf::zero(), round(&im)))
                                }
                                (re, im) => Num::Complex((round(&re), round(&im))),
                            })
                            .collect()
                    })
                    .ok_or_else(|| {
                        bela_mp::polyroots::NoConvergence("close roots don't separate".into())
                    })
            }
            Ok(roots) if !small(&roots) => Ok(roots),
            _ => polyroots_relative(&nums, prec, maxsteps, deg * 10 + 20)
                .or_else(|_| polyroots_relative(&nums, prec, maxsteps, deg * 30 + prec)),
        }
        .map_err(|_| {
            Error::NoConvergence(format!(
                "convergence to root failed; try n < {n} or maxsteps > {maxsteps}"
            ))
        })?;
        let mut roots = roots;
        roots.extend((0..zeros).map(|_| Num::Real(Mpf::zero())));
        roots.sort_by(|a, b| root_order(&(a.re(), a.im()), &(b.re(), b.im()), prec));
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
