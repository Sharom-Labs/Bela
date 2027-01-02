//! The series methods of the special functions: `taylor_term`,
//! `_eval_as_leading_term`, `_eval_nseries` and `_eval_aseries`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::facts;
use crate::build::asymptotic::Logx;
use crate::error::{Error, Result};
use crate::expr::{Expr, Func, Node, Special};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SeriesContextInternal {
    /// `f.taylor_term(n, x)` of the special functions with one, or `None`.
    fn special_taylor_term(&self, f: Func, n: i64, x: &Expr) -> Option<Expr>;
    /// `arg.subs(x, 0)`, or the limit from the direction of `cdir` where
    /// that is `bad` (`zoo` or `nan`).
    fn at0(&self, arg: &Expr, x: &Expr, cdir: &Expr, bad: Special, re_dir: bool) -> Result<Expr>;
    /// `log(c) + e*logx + EulerGamma` of the leading term `c*x**e`.
    fn log_lead(&self, arg: &Expr, x: &Expr, logx: Logx) -> Result<Expr>;
    /// The leading term of `EulerGamma + log(z)` in the direction `cdir`.
    fn log_lead_along(&self, z: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr>;
    /// Whether `z`, which tends to zero, does so along the negative axis: `Ei`
    /// is the mean of its two sides there, and `log` isn't.
    fn comes_from_below(&self, z: &Expr, x: &Expr, cdir: &Expr) -> Result<bool>;
    /// `_eval_as_leading_term` of the special functions; `None` for
    /// `Function._eval_as_leading_term`.
    fn sf_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `_eval_nseries` of the special functions; `None` for
    /// `Function._eval_nseries`.
    #[allow(clippy::too_many_arguments)]
    fn sf_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `polylog._eval_nseries`.
    fn polylog_nseries(
        &self,
        _e: &Expr,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// `hyper._eval_nseries`.
    fn hyper_nseries(
        &self,
        e: &Expr,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
    /// `O(1/z**n, x)`.
    fn o_inv(&self, z: &Expr, n: &Expr, x: &Expr) -> Result<Expr>;
    /// `factorial2(2*k - 1)` for `k >= 0`.
    fn fact2_odd(&self, k: i64) -> Expr;
    /// `_eval_aseries` of the special functions; `None` for
    /// `Function._eval_aseries`.
    fn sf_aseries(
        &self,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>>;
    /// The sums `p` and `q` (each with its `O(1/z**n, x)`) of the
    /// asymptotic expansions of `Si` and `Ci`.
    fn trig_integral_pq(&self, z: &Expr, n: i64, x: &Expr) -> Result<(Expr, Expr)>;
    /// `fresnels._eval_aseries` and `fresnelc._eval_aseries` at `oo` and
    /// `-oo`.
    fn fresnel_aseries(&self, f: Func, z: &Expr, n: i64, point: &Expr, x: &Expr) -> Result<Expr>;
    /// The leading term of a function whose argument tends to 1, a branch
    /// point, from its series.
    fn leading_term_at_one(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>>;
    /// The value at `x = 0` of an elliptic integral with a constant amplitude,
    /// as its leading term: it is analytic in the parameter but where
    /// `m*sin(z)**2 = 1`.
    fn incomplete_elliptic_value(&self, f: Func, args: &[Expr], x: &Expr) -> Result<Option<Expr>>;
    /// `hyper._eval_expand_func`.
    fn hyper_expand_func(&self, e: &Expr, a: &[Expr]) -> Option<Expr>;
}

impl SeriesContextInternal for crate::Context {
    fn special_taylor_term(&self, f: Func, n: i64, x: &Expr) -> Option<Expr> {
        if let Some(t) = self.airy_taylor_term(f, n, x) {
            return Some(t);
        }
        let xn = || self.pow_(x, &self.int(n));
        Some(match f {
            Func::Erf | Func::Erfc | Func::Erfi => {
                if f == Func::Erfc && n == 0 {
                    return Some(self.one());
                }
                if n < 0 || n % 2 == 0 {
                    return Some(self.zero());
                }
                let k = (n - 1) / 2;
                // 2*(-1)**k*x**n/(n*factorial(k)*sqrt(pi)), and the others'
                let sign = match f {
                    Func::Erfi => 1,
                    Func::Erf => {
                        if k % 2 == 0 {
                            1
                        } else {
                            -1
                        }
                    }
                    _ => {
                        if k % 2 == 0 {
                            -1
                        } else {
                            1
                        }
                    }
                };
                let den = self.mul_(vec![self.int(n), self.fact_int(k), self.sqrt_pi()]);
                self.div_(&self.m2(&self.int(2 * sign), &xn()), &den)
            }
            Func::Fresnels => {
                if n < 0 {
                    return Some(self.zero());
                }
                // x**3*(-x**4)**n*(2**(-2*n - 1)*pi**(2*n + 1))
                //     / ((4*n + 3)*factorial(2*n + 1))
                let num = self.mul_(vec![
                    self.pow_(x, &self.int(3)),
                    self.pow_(&self.neg_(&self.pow_(x, &self.int(4))), &self.int(n)),
                    self.pow_(&self.int(2), &self.int(-2 * n - 1)),
                    self.pow_(&self.pi_(), &self.int(2 * n + 1)),
                ]);
                self.div_(
                    &num,
                    &self.m2(&self.int(4 * n + 3), &self.fact_int(2 * n + 1)),
                )
            }
            Func::Fresnelc => {
                if n < 0 {
                    return Some(self.zero());
                }
                // x*(-x**4)**n*(2**(-2*n)*pi**(2*n))/((4*n + 1)*factorial(2*n))
                let num = self.mul_(vec![
                    x.clone(),
                    self.pow_(&self.neg_(&self.pow_(x, &self.int(4))), &self.int(n)),
                    self.pow_(&self.int(2), &self.int(-2 * n)),
                    self.pow_(&self.pi_(), &self.int(2 * n)),
                ]);
                self.div_(&num, &self.m2(&self.int(4 * n + 1), &self.fact_int(2 * n)))
            }
            _ => return None,
        })
    }
    fn at0(&self, arg: &Expr, x: &Expr, cdir: &Expr, bad: Special, re_dir: bool) -> Result<Expr> {
        let a0 = self.subs1(arg, x, &self.zero())?;
        if is_sp(&a0, bad) {
            let neg = if re_dir {
                facts(&self.re_(cdir)).negative() == Some(true)
            } else {
                is_int(cdir, -1)
            };
            return self.limit(arg, x, &self.zero(), if neg { "-" } else { "+" });
        }
        Ok(a0)
    }
    fn log_lead(&self, arg: &Expr, x: &Expr, logx: Logx) -> Result<Expr> {
        let (c, ex) = self.as_coeff_exponent(arg, x)?;
        let lx = match logx {
            Some(l) => l.clone(),
            None => self.log1(x),
        };
        Ok(self.add_(vec![
            self.log1(&c),
            self.m2(&ex, &lx),
            self.special(Special::EulerGamma),
        ]))
    }
    fn log_lead_along(&self, z: &Expr, x: &Expr, logx: Logx, cdir: &Expr) -> Result<Expr> {
        if cdir.is_zero() {
            return self.log_lead(&self.lterm(z, x, None, cdir)?, x, logx);
        }
        let log = self.lterm(&self.log1(z), x, logx, cdir)?;
        Ok(self.a2(&self.special(Special::EulerGamma), &log))
    }
    fn comes_from_below(&self, z: &Expr, x: &Expr, cdir: &Expr) -> Result<bool> {
        // `log(w)` is on the same side of the axis as `w - 1`.
        let z = &match z.node() {
            Node::Func(Func::Log, w) => self.sub_(&w[0], &self.one()),
            _ => z.clone(),
        };
        let arg = self.lterm(z, x, None, cdir)?;
        let from = self.dir(&arg, x, cdir)?;
        if facts(&self.re_(&from)).negative() != Some(true)
            || facts(&self.im_(&from)).zero() == Some(false)
        {
            return Ok(false);
        }
        let side = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        let t = self.dummy(None, &[(crate::assume::Fact::Positive, true)], None)?;
        let near = self.subs1(z, x, &self.m2(&side, &t))?;
        Ok(facts(&self.im_(&near)).zero() != Some(false))
    }
    fn sf_leading_term(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func as F;
        if f == F::LambertW {
            return self.lambertw_leading_term(args, x, logx, cdir).map(Some);
        }
        if f.is_bessel() {
            return self.bessel_leading_term(e, f, args, x, logx, cdir);
        }
        if f == F::SingularityFunction {
            return self.singularity_series(args, x, logx, cdir, None).map(Some);
        }
        if matches!(f, F::Digamma | F::Trigamma) {
            // polygamma(k, z).as_leading_term(x)
            let p = self.digamma_as_polygamma(f, &args[0]);
            return self
                .as_leading_term(&p, std::slice::from_ref(x), None, &self.zero())
                .map(Some);
        }
        let z = &args[0];
        let in_free = |a: &Expr| self.free_symbols(a).contains(x);
        Ok(Some(match f {
            F::Sinc => {
                // Sinc is continuous at finite arguments, including zero.
                // Keep parameter branches intact: routing its constant
                // leading term through Pow's forced denesting can replace
                // Abs(q)**(2/3) by principal q**(2/3), wrongly making a
                // real rational-parameter limit complex for negative q.
                let z0 = self.at0(z, x, cdir, Special::NaN, true)?;
                if facts(&z0).zero() == Some(true) {
                    self.one()
                } else if facts(&z0).finite() == Some(true) {
                    let value = self.div_(&self.sf1(F::Sin, &z0), &z0);
                    if facts(&value).zero() == Some(true) {
                        return Ok(None);
                    }
                    value
                } else {
                    return Ok(None);
                }
            }
            F::Erf | F::Erfc => {
                let arg = self.lterm(z, x, logx, cdir)?;
                let arg0 = self.at0(&arg, x, cdir, Special::ComplexInfinity, false)?;
                let zero = facts(&arg0).zero() == Some(true);
                if f == F::Erf && in_free(&arg) && zero {
                    self.div_(&self.m2(&self.int(2), &arg), &self.sqrt_pi())
                } else if f == F::Erfc && zero {
                    self.one()
                } else {
                    self.sf1(f, &arg0)
                }
            }
            F::Erfi => {
                let arg = self.lterm(z, x, logx, cdir)?;
                let arg0 = self.subs1(&arg, x, &self.zero())?;
                if in_free(&arg) && facts(&arg0).zero() == Some(true) {
                    self.div_(&self.m2(&self.int(2), &arg), &self.sqrt_pi())
                } else if facts(&arg0).finite() == Some(true) {
                    self.sf1(f, &arg0)
                } else {
                    self.sf1(f, &arg)
                }
            }
            F::Ei => {
                let x0 = self.limit(z, x, &self.zero(), "+")?;
                if facts(&x0).zero() != Some(true) {
                    return Ok(None);
                }
                let r = self.log_lead_along(z, x, logx, cdir)?;
                if self.comes_from_below(z, x, cdir)? {
                    self.sub_(&r, &self.i_pi())
                } else {
                    r
                }
            }
            F::Si | F::Shi | F::Ci | F::Chi => {
                let arg = if f == F::Shi {
                    self.lterm(z, x, None, &self.zero())?
                } else {
                    self.lterm(z, x, logx, cdir)?
                };
                let arg0 = self.at0(&arg, x, cdir, Special::NaN, true)?;
                let fa = facts(&arg0);
                if fa.zero() == Some(true) {
                    if matches!(f, F::Si | F::Shi) {
                        arg
                    } else {
                        // Ci(z) and Chi(z) are EulerGamma + log(z) plus an
                        // analytic function vanishing at zero. The log must
                        // follow the approach direction: log(c*x**k) cannot
                        // be split as log(c) + k*log(x) across a cut.
                        let log = self.lterm(&self.log1(z), x, logx, cdir)?;
                        self.a2(&self.special(Special::EulerGamma), &log)
                    }
                } else if (matches!(f, F::Si | F::Shi) && fa.infinite() != Some(true))
                    || (matches!(f, F::Ci | F::Chi) && fa.finite() == Some(true))
                {
                    self.sf1(f, &arg0)
                } else {
                    e.clone()
                }
            }
            F::Fresnels | F::Fresnelc => {
                let arg = self.lterm(z, x, logx, cdir)?;
                let arg0 = self.at0(&arg, x, cdir, Special::ComplexInfinity, true)?;
                if facts(&arg0).zero() == Some(true) {
                    if f == F::Fresnels {
                        self.div_(
                            &self.m2(&self.pi_(), &self.pow_(&arg, &self.int(3))),
                            &self.int(6),
                        )
                    } else {
                        arg
                    }
                } else if is_oo(&arg0) || is_neg_oo(&arg0) {
                    let s = if is_oo(&arg0) { 1 } else { -1 };
                    self.a2(&self.ratq(s, 2), &self.order_x(x, x)?)
                } else {
                    self.sf1(f, &arg0)
                }
            }
            F::LogIntegral => {
                // li(z) ~ z/log(z) as z -> oo is no power of x (see
                // `sf_nseries`); Function's leading term li(z) itself
                // made Order compare it as if it were bounded.
                let z0 = self.limit(z, x, &self.zero(), "+")?;
                if crate::build::expr_series_support::infinite(&z0) == Some(true) {
                    return Err(crate::build::expr_series_support::pole(format!(
                        "Cannot expand {e} around 0"
                    )));
                }
                if z0.is_one() {
                    let r = self.sf1(F::Ei, &self.log1(z));
                    return self.lterm(&r, x, logx, cdir).map(Some);
                }
                if z0.is_zero() && facts(z).positive() == Some(true) {
                    // Along a positive argument, Ei(log(z)) ~ z/log(z).
                    // This scale is needed when comparing to a power order.
                    return Ok(Some(self.div_(z, &self.log1(z))));
                }
                return Ok(None);
            }
            F::Eis => {
                let x0 = self.limit(z, x, &self.zero(), "+")?;
                if facts(&x0).zero() != Some(true) {
                    // A function of log(x) alone is a constant once log(x)
                    // is the symbol logx, as `_eval_nseries` already treats
                    // it. SymPy keeps log(x) inside, so Order sees
                    // `_eis(-log(x)) -> 0` while the logx factor beside it
                    // stays constant, and Gruntz drops a term that does not
                    // vanish (`limit(log(x)*li(x)/x - 1, x, oo)` gave -1).
                    if let Some(lx) = logx {
                        let zl = self.subs1(&self.expand_log_only(z), &self.log1(x), lx)?;
                        if !crate::build::expr_series_support::has(&zl, x) {
                            return Ok(Some(self.sf1(F::Eis, &zl)));
                        }
                    }
                    return Ok(None);
                }
                let r = self.m2(&self.exp1(&self.neg_(z)), &self.sf1(F::Ei, z));
                self.eval_as_leading_term(&r, x, logx, cdir)?
            }
            F::Hyper => {
                let (upper, lower, arg) = super::hyper::hyper_parts(args);
                let x0 = self.at0(arg, x, cdir, Special::NaN, true)?;
                if x0.is_one()
                    && self.has_free(arg, x)
                    && upper.len() == lower.len() + 1
                    && !upper.iter().chain(lower).any(|p| self.has_free(p, x))
                    && !super::hyper_at_one::terminates(upper)
                {
                    return self.leading_term_at_one(e, x, logx, cdir);
                }
                if !is_int_zero(&x0) {
                    return Ok(None);
                }
                self.one()
            }
            F::EllipticK | F::EllipticE if args.len() == 1 => {
                let x0 = self.at0(z, x, cdir, Special::NaN, true)?;
                if !x0.is_one() {
                    return Ok(None);
                }
                return self.leading_term_at_one(e, x, logx, cdir);
            }
            F::EllipticF | F::EllipticE if args.len() == 2 => {
                return self.incomplete_elliptic_value(f, args, x);
            }
            F::Expint => {
                let (nu, z) = (&args[0], &args[1]);
                let Some(k) = as_int(nu).filter(|k| *k >= 1) else {
                    return Ok(None);
                };
                if !is_int_zero(&self.at0(z, x, cdir, Special::NaN, true)?) {
                    return Ok(None);
                }
                if k == 1 {
                    self.neg_(&self.log_lead_along(z, x, logx, cdir)?)
                } else {
                    self.ratq(1, k - 1)
                }
            }
            _ => return Ok(None),
        }))
    }
    #[allow(clippy::too_many_arguments)]
    fn sf_nseries(
        &self,
        e: &Expr,
        f: Func,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        use Func as F;
        if f == F::LambertW {
            return self.lambertw_nseries(args, x, n, logx);
        }
        if f.is_bessel() || matches!(f, F::BesseliTractable | F::BesselkTractable) {
            return self.bessel_nseries(e, f, args, x, n, logx, cdir);
        }
        if matches!(f, F::EllipticK | F::EllipticE | F::EllipticF) {
            return self.elliptic_nseries(f, args, x, n, logx);
        }
        if f == F::SingularityFunction {
            return self
                .singularity_series(args, x, logx, cdir, Some(n))
                .map(Some);
        }
        let z = &args[0];
        let nser = |r: &Expr| self.eval_nseries(r, x, n, logx, &self.zero());
        // A logarithm's sheet depends on the direction.
        let along = |r: &Expr| self.eval_nseries(r, x, n, logx, cdir);
        Ok(Some(match f {
            F::Ei => {
                let x0 = self.limit(z, x, &self.zero(), "+")?;
                if facts(&x0).zero() != Some(true) {
                    return Ok(None);
                }
                let s = self.a2(&self.sf1(F::Shi, z), &self.sf1(F::Chi, z));
                let below = facts(z).negative() == Some(true)
                    || !cdir.is_zero() && self.comes_from_below(z, x, cdir)?;
                let r = if below {
                    self.sub_(&s, &self.i_pi())
                } else {
                    s
                };
                along(&r)?
            }
            F::Expint => {
                let nu = &args[0];
                if self.free_symbols(nu).contains(x) {
                    return Ok(None);
                }
                if is_int_one(nu) {
                    let r = self.sub_(&self.sf1(F::Shi, &args[1]), &self.sf1(F::Chi, &args[1]));
                    along(&r)?
                } else if as_int(nu).is_some_and(|k| k > 1) {
                    // In terms of the first one, which has the principal
                    // logarithm: that of `Ei` is on another sheet.
                    let k = as_int(nu).expect("an integer");
                    if k > 512 {
                        return Err(crate::build::expr_series_support::pole(
                            "Exponential integral series exceeds the work limit",
                        ));
                    }
                    let z = &args[1];
                    let first = self.sub_(&self.sf1(F::Shi, z), &self.sf1(F::Chi, z));
                    let minus = self.neg_(z);
                    let powers = (0..k - 1)
                        .map(|j| {
                            self.m2(&self.fact_int(k - j - 2), &self.pow_(&minus, &self.int(j)))
                        })
                        .collect();
                    let r = self.a2(
                        &self.m2(&self.pow_(&minus, &self.int(k - 1)), &first),
                        &self.m2(&self.exp1(&minus), &self.add_(powers)),
                    );
                    along(&self.div_(&r, &self.fact_int(k - 1)))?
                } else {
                    return Ok(None);
                }
            }
            F::LogIntegral => {
                // SymPy expands li(z) as EulerGamma + log(log(z)) + the
                // first terms of sum(log(z)**k/(k*k!)) wherever z goes. The
                // sum converges for every z, but its truncation is a series
                // only where log(z) -> 0. At a regular point z0 (finite,
                // not 0 or 1) li is analytic: take its Taylor series (series
                // of li(2 + x) gave log(x + 2) + log(log(x + 2)) +
                // EulerGamma). As z -> oo, li(z) ~ z/log(z)*sum(k!/log(z)**k)
                // has no series in x: say so, instead of a truncation that
                // made `limit(log(x)*li(x)/x - 1, x, oo)` -1, not 0. z0 = 0
                // keeps SymPy's form (its tests check it).
                let z0 = self.limit(z, x, &self.zero(), "+")?;
                if crate::build::expr_series_support::infinite(&z0) == Some(true) || is_nan(&z0) {
                    return Err(crate::build::expr_series_support::pole(format!(
                        "Cannot expand {e} around 0"
                    )));
                }
                if self.free_symbols(&z0).is_empty()
                    && facts(&z0).zero() == Some(false)
                    && facts(&self.sub_(&z0, &self.one())).zero() == Some(false)
                {
                    return Ok(None);
                }
                // At z0 = 1, li(z) = Ei(log(z)) (on every branch) with
                // log(z) -> 0: Ei's expansion there is the series. SymPy's
                // truncation in powers of log(z) (`li(1 + x).series(x)` gave
                // `log(x + 1)**3/18 + ... + log(log(x + 1)) + EulerGamma`,
                // no power series and no order term) is kept only at z0 = 0.
                if facts(&self.sub_(&z0, &self.one())).zero() == Some(true) {
                    return Ok(Some(along(&self.sf1(F::Ei, &self.log1(z)))?));
                }
                let n = self.to_int(n)?;
                let lz = self.log1(z);
                let mut s = vec![self.special(Special::EulerGamma), self.log1(&lz)];
                for k in 1..n {
                    let d = self.m2(&self.fact_int(k), &self.int(k));
                    s.push(self.div_(&self.pow_(&lz, &self.int(k)), &d));
                }
                self.add_(s)
            }
            F::OffsetLogIntegral => {
                let r = self.sub_(
                    &self.sf1(F::LogIntegral, z),
                    &self.sf1(F::LogIntegral, &self.int(2)),
                );
                nser(&r)?
            }
            F::Si | F::Ci | F::Shi | F::Chi => {
                if !self.subs1(z, x, &self.zero())?.is_zero() {
                    return Ok(None);
                }
                let g = super::error_functions::trigfunc_of(f);
                let odd = matches!(f, F::Si | F::Shi);
                let mut base = self.eval_nseries(&self.sf1(g, x), x, n, logx, &self.zero())?;
                if !odd {
                    base = self.sub_(&base, &self.one());
                }
                base = self.replace_walk(&base, false, &mut |t: &Expr| {
                    Ok(match t.node() {
                        Node::Pow([_, k]) => Some(self.div_(t, k)),
                        _ => None,
                    })
                })?;
                if !odd {
                    base = self.add_(vec![base, self.special(Special::EulerGamma), self.log1(x)]);
                }
                let r = self.subs1(&base, x, z)?;
                along(&r)?
            }
            F::Eis => {
                let x0 = self.limit(z, x, &self.zero(), "+")?;
                if facts(&x0).zero() != Some(true) {
                    return Ok(None);
                }
                let r = self.m2(&self.exp1(&self.neg_(z)), &self.sf1(F::Ei, z));
                along(&r)?
            }
            // #30562: z is the argument, not the expansion variable x.
            // Use the original variable for composite and independent
            // arguments, as for every other composed analytic function.
            F::Sinc => {
                // A constant argument has no Taylor jet to compute. If it
                // might be zero, rewriting it as sin(z)/z creates a hole.
                if !self.free_symbols(z).contains(x) && facts(z).zero() != Some(false) {
                    return Ok(Some(e.clone()));
                }
                if let Some(coeffs) = self.linear_coeffs(z, std::slice::from_ref(x))
                    && facts(&coeffs[0]).zero() == Some(false)
                    && facts(&coeffs[1]).zero().is_none()
                    && let [parameter] = self.free_symbols_sorted(&coeffs[1]).as_slice()
                    && facts(parameter).real() == Some(true)
                    && let Some(offset) =
                        self.linear_coeffs(&coeffs[1], std::slice::from_ref(parameter))
                    && offset[0].is_one()
                    && facts(&offset[1]).real() == Some(true)
                    && self.free_symbols(&offset[1]).is_empty()
                {
                    // A real parameter can put the center on sinc's removable
                    // singularity. Expanding sin(z)/z around a generic center
                    // would return coefficients undefined on that fiber.
                    return Err(Error::NotImplemented(
                        "Cannot expand sinc at a possibly zero affine center".into(),
                    ));
                }
                if let Node::Mul(factors) = z.node()
                    && factors.iter().any(|factor| {
                        matches!(factor.node(), Node::Add(_))
                            && !self.free_symbols(factor).contains(x)
                            && factor.args().iter().any(|term| {
                                matches!(term.node(), Node::Symbol(s) if s.given().is_empty())
                            })
                            && facts(factor).zero().is_none()
                    })
                {
                    // A parameter factor may vanish identically, at every x.
                    // The sine quotient would then be undefined even off-center.
                    return Err(Error::NotImplemented(
                        "Cannot expand sinc with a possibly zero parameter factor".into(),
                    ));
                }
                let direction = if cdir.is_zero() {
                    self.one()
                } else {
                    cdir.clone()
                };
                if facts(&direction).finite() == Some(true)
                    && facts(&direction).zero() == Some(false)
                    && self.free_symbols_sorted(&direction).is_empty()
                    && self.free_symbols_sorted(e).iter().all(|s| s == x)
                    && self.is_meromorphic(z, x, &self.zero())? != Some(true)
                {
                    // A nonholomorphic inner argument (e.g. Abs(x)) needs
                    // the actual ray before using sinc's entire Taylor germ.
                    // Keep parameter-dependent/unproved exchanges untouched.
                    let radius = self.new_dummy(None, &[(crate::assume::Fact::Positive, true)]);
                    let path = self.mul_(vec![direction.clone(), radius.clone()]);
                    let argument = self.subs1(z, x, &path)?;
                    if self.is_meromorphic(&argument, &radius, &self.zero())? != Some(true) {
                        // The ray did not resolve the unsupported inner germ:
                        // do not recursively rename it forever (e.g. log(x)).
                        return Ok(Some(nser(&self.div_(&self.sf1(F::Sin, z), z))?));
                    }
                    let on_path = self.subs1(e, x, &path)?;
                    let jet = self.eval_nseries(&on_path, &radius, n, logx, &self.zero())?;
                    let back =
                        self.subs1(&self.remove_o(&jet), &radius, &self.div_(x, &direction))?;
                    self.add_(vec![
                        self.expand_(&back),
                        self.order_x(&self.pow_(x, n), x)?,
                    ])
                } else {
                    nser(&self.div_(&self.sf1(F::Sin, z), z))?
                }
            }
            F::Polylog => return self.polylog_nseries(e, args, x, n, logx, cdir),
            F::Hyper => return self.hyper_nseries(e, args, x, n, logx),
            _ => return Ok(None),
        }))
    }
    fn polylog_nseries(
        &self,
        _e: &Expr,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        let (nu, z) = (&args[0], &args[1]);
        let z0 = self.at0(z, x, cdir, Special::NaN, true)?;
        if facts(&z0).zero() != Some(true) {
            return Ok(None);
        }
        let ex = match self.leadterm(z, x, None, &self.zero()) {
            Ok((_, ex)) => ex,
            Err(Error::Unsupported(_) | Error::InvalidArgument(_)) => return Ok(Some(_e.clone())),
            Err(err) => return Err(err),
        };
        if facts(&ex).positive() != Some(true) {
            return Ok(None);
        }
        let newn = self.to_int(&self.ceiling_(&self.div_(n, &ex))?)?;
        let o = self.order_x(&self.pow_(x, n), x)?;
        let r = self.remove_o(&self.eval_nseries(z, x, n, logx, cdir)?);
        if r.is_zero() {
            return Ok(Some(o));
        }
        let mut term = r.clone();
        let mut s = vec![term.clone()];
        for k in 2..newn {
            term = self.m2(&term, &r);
            s.push(self.div_(&term, &self.pow_(&self.int(k), nu)));
        }
        Ok(Some(self.a2(&self.add_(s), &o)))
    }
    fn hyper_nseries(
        &self,
        e: &Expr,
        args: &[Expr],
        x: &Expr,
        n: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        let arg = &args[2];
        let x0 = self.limit(arg, x, &self.zero(), "+")?;
        if x0.is_one() {
            let (upper, lower, _) = super::hyper::hyper_parts(args);
            let found = super::hyper_at_one::nseries(self, e, (upper, lower, arg), x, n, logx)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        if !(arg == x && x0.is_zero()) {
            let s = self.function_eval_nseries(e, x, n, logx)?;
            return Ok(Some(self.hyperexpand_(&s)));
        }
        let (ap, bq, _) = super::hyper::hyper_parts(args);
        let mut terms = vec![];
        for i in 0..self.to_int(n)? {
            let k = self.int(i);
            let rf = |v: &[Expr]| {
                self.mul_(
                    v.iter()
                        .map(|a| self.sf2(Func::RisingFactorial, a, &k))
                        .collect(),
                )
            };
            let c = self.div_(&rf(ap), &rf(bq));
            terms.push(self.div_(&self.m2(&c, &self.pow_(arg, &k)), &self.fact_int(i)));
        }
        let o = self.order_x(&self.pow_(x, n), x)?;
        Ok(Some(self.a2(&self.add_(terms), &o)))
    }
    fn o_inv(&self, z: &Expr, n: &Expr, x: &Expr) -> Result<Expr> {
        self.order_x(&self.div_(&self.one(), &self.pow_(z, n)), x)
    }
    fn fact2_odd(&self, k: i64) -> Expr {
        if k == 0 {
            return self.one();
        }
        self.big(bela_core::build::exact_coefficients::int_factorial2(
            (2 * k - 1) as u64,
        ))
    }
    fn sf_aseries(
        &self,
        e: &Expr,
        n: &Expr,
        args0: &[Expr],
        x: &Expr,
        logx: Logx,
    ) -> Result<Option<Expr>> {
        use Func as F;
        let Node::Func(f, args) = e.node() else {
            return Ok(None);
        };
        if f.is_bessel() || matches!(f, F::BesseliTractable | F::BesselkTractable) {
            let n = self.to_int(n)?;
            return super::bessel::bessel_aseries(self, *f, args, n, &args0[1], x);
        }
        let point = &args0[0];
        let at_inf = is_oo(point) || is_neg_oo(point);
        let z = &args[0];
        let ni = self.to_int(n)?;
        let sqrt_pi = self.sqrt_pi();
        let neg1 = |k: i64| self.int(if k % 2 == 0 { 1 } else { -1 });
        Ok(Some(match f {
            F::Erf | F::Erfc if at_inf => {
                let ex = match self.leadterm(z, x, None, &self.zero()) {
                    Ok((_, ex)) => ex,
                    Err(Error::Unsupported(_) | Error::InvalidArgument(_)) => {
                        return Ok(Some(e.clone()));
                    }
                    Err(err) => return Err(err),
                };
                let ex = self.neg_(&ex);
                if facts(&ex).positive() != Some(true) {
                    return Ok(None);
                }
                let newn = self.to_int(&self.ceiling_(&self.div_(n, &ex))?)?;
                let mut s: Vec<Expr> = (0..newn)
                    .map(|k| {
                        let den = self.m2(
                            &self.pow_(z, &self.int(2 * k + 1)),
                            &self.pow_(&self.int(2), &self.int(k)),
                        );
                        self.div_(&self.m2(&neg1(k), &self.fact2_odd(k)), &den)
                    })
                    .collect();
                s.push(self.o_inv(z, &self.int(newn), x)?);
                let r = self.m2(
                    &self.div_(&self.exp1(&self.neg_(&self.sqr(z))), &sqrt_pi),
                    &self.add_(s),
                );
                if *f == F::Erf {
                    self.sub_(&self.one(), &r)
                } else {
                    r
                }
            }
            F::Erfi if is_oo(point) => {
                let mut s: Vec<Expr> = (0..ni)
                    .map(|k| {
                        let den = self.m2(
                            &self.pow_(&self.int(2), &self.int(k)),
                            &self.pow_(z, &self.int(2 * k + 1)),
                        );
                        self.div_(&self.fact2_odd(k), &den)
                    })
                    .collect();
                s.push(self.o_inv(z, n, x)?);
                let r = self.m2(
                    &self.div_(&self.exp1(&self.sqr(z)), &sqrt_pi),
                    &self.add_(s),
                );
                self.sub_(&r, &self.i_unit())
            }
            F::Ei if at_inf => {
                let mut s: Vec<Expr> = (0..ni)
                    .map(|k| self.div_(&self.fact_int(k), &self.pow_(z, &self.int(k))))
                    .collect();
                s.push(self.o_inv(z, n, x)?);
                self.m2(&self.div_(&self.exp1(z), z), &self.add_(s))
            }
            F::Expint if is_oo(&args0[1]) => {
                let (nu, z) = (&args[0], &args[1]);
                let mut s: Vec<Expr> = (0..ni)
                    .map(|k| {
                        let rf = self.sf2(F::RisingFactorial, nu, &self.int(k));
                        self.div_(&self.m2(&neg1(k), &rf), &self.pow_(z, &self.int(k)))
                    })
                    .collect();
                s.push(self.o_inv(z, n, x)?);
                self.m2(&self.div_(&self.exp1(&self.neg_(z)), z), &self.add_(s))
            }
            F::Si if is_oo(point) => {
                let (p, q) = self.trig_integral_pq(z, ni, x)?;
                let pi2 = self.div_(&self.pi_(), &self.int(2));
                self.add_(vec![
                    pi2,
                    self.neg_(&self.m2(&self.sf1(F::Cos, z), &p)),
                    self.neg_(&self.m2(&self.sf1(F::Sin, z), &q)),
                ])
            }
            F::Ci if at_inf => {
                let (p, q) = self.trig_integral_pq(z, ni, x)?;
                let r = self.sub_(
                    &self.m2(&self.sf1(F::Sin, z), &p),
                    &self.m2(&self.sf1(F::Cos, z), &q),
                );
                if is_neg_oo(point) {
                    self.a2(&r, &self.i_pi())
                } else {
                    r
                }
            }
            F::Fresnels | F::Fresnelc if at_inf => self.fresnel_aseries(*f, z, ni, point, x)?,
            F::Erfs => {
                let t = self.extract_multiplicatively(point, &self.i_unit());
                if !(is_oo(point) || t.as_ref().is_some_and(is_oo)) {
                    return Ok(None);
                }
                let l: Vec<Expr> = (0..ni)
                    .map(|k| {
                        let c = self.mul_(vec![
                            self.div_(&self.one(), &sqrt_pi),
                            self.fact_int(2 * k),
                            self.pow_(&self.int(-4), &self.int(-k)),
                            self.pow_(&self.fact_int(k), &self.int(-1)),
                        ]);
                        self.m2(
                            &c,
                            &self.pow_(&self.div_(&self.one(), z), &self.int(2 * k + 1)),
                        )
                    })
                    .collect();
                let o = self.o_inv(z, &self.int(2 * ni + 1), x)?;
                let s = self.eval_nseries(&self.add_(l), x, n, logx, &self.zero())?;
                self.a2(&s, &o)
            }
            F::Eis if at_inf => {
                let l: Vec<Expr> = (0..ni)
                    .map(|k| {
                        self.m2(
                            &self.fact_int(k),
                            &self.pow_(&self.div_(&self.one(), z), &self.int(k + 1)),
                        )
                    })
                    .collect();
                let o = self.o_inv(z, &self.int(ni + 1), x)?;
                let s = self.eval_nseries(&self.add_(l), x, n, logx, &self.zero())?;
                self.a2(&s, &o)
            }
            F::Lowergamma if is_oo(point) && !self.free_symbols(&args[1]).contains(x) => {
                // coeff*sum(z**k/rf(s, k + 1) for k in range(n - 1)) + O(z**s*s**(-n))
                let (s, z) = (&args[0], &args[1]);
                let coeff = self.m2(&self.pow_(z, s), &self.exp1(&self.neg_(z)));
                let sum = self.add_(
                    (0..ni - 1)
                        .map(|k| {
                            self.div_(
                                &self.pow_(z, &self.int(k)),
                                &self.sf2(F::RisingFactorial, s, &self.int(k + 1)),
                            )
                        })
                        .collect(),
                );
                let o = self.order(
                    &self.m2(&self.pow_(z, s), &self.pow_(s, &self.neg_(n))),
                    None,
                )?;
                self.a2(&self.m2(&coeff, &sum), &o)
            }
            _ => return Ok(None),
        }))
    }
    fn trig_integral_pq(&self, z: &Expr, n: i64, x: &Expr) -> Result<(Expr, Expr)> {
        let neg1 = |k: i64| self.int(if k % 2 == 0 { 1 } else { -1 });
        let o = self.o_inv(z, &self.int(n), x)?;
        let mut p: Vec<Expr> = (0..n / 2 + 1)
            .map(|k| {
                self.div_(
                    &self.m2(&neg1(k), &self.fact_int(2 * k)),
                    &self.pow_(z, &self.int(2 * k + 1)),
                )
            })
            .collect();
        p.push(o.clone());
        let mut q: Vec<Expr> = (0..n / 2)
            .map(|k| {
                self.div_(
                    &self.m2(&neg1(k), &self.fact_int(2 * k + 1)),
                    &self.pow_(z, &self.int(2 * (k + 1))),
                )
            })
            .collect();
        q.push(o);
        Ok((self.add_(p), self.add_(q)))
    }
    fn fresnel_aseries(&self, f: Func, z: &Expr, n: i64, point: &Expr, x: &Expr) -> Result<Expr> {
        let neg1 = |k: i64| self.int(if k % 2 == 0 { 1 } else { -1 });
        let two = self.int(2);
        let pw2 = |k: i64| self.pow_(&two, &self.int(k));
        // S.NegativeOne**k*factorial(4*k + 1)
        //     / (2**(2*k + 2)*z**(4*k + 3)*2**(2*k)*factorial(2*k))
        let p: Vec<Expr> = (0..n)
            .filter(|k| 4 * k + 3 < n)
            .map(|k| {
                let den = self.mul_(vec![
                    pw2(2 * k + 2),
                    self.pow_(z, &self.int(4 * k + 3)),
                    pw2(2 * k),
                    self.fact_int(2 * k),
                ]);
                self.div_(&self.m2(&neg1(k), &self.fact_int(4 * k + 1)), &den)
            })
            .collect();
        // [1/(2*z)] + [S.NegativeOne**k*factorial(4*k - 1)
        //     / (2**(2*k + 1)*z**(4*k + 1)*2**(2*k - 1)*factorial(2*k - 1))]
        let mut q = vec![self.div_(&self.one(), &self.m2(&two, z))];
        q.extend((1..n).filter(|k| 4 * k + 1 < n).map(|k| {
            let den = self.mul_(vec![
                pw2(2 * k + 1),
                self.pow_(z, &self.int(4 * k + 1)),
                pw2(2 * k - 1),
                self.fact_int(2 * k - 1),
            ]);
            self.div_(&self.m2(&neg1(k), &self.fact_int(4 * k - 1)), &den)
        }));
        let s2pi = self.sqrt1(&self.div_(&two, &self.pi_()));
        let ms2pi = self.neg_(&s2pi);
        let p: Vec<Expr> = p.iter().map(|t| self.m2(&ms2pi, t)).collect();
        let qs = if f == Func::Fresnels { &ms2pi } else { &s2pi };
        let q: Vec<Expr> = q.iter().map(|t| self.m2(qs, t)).collect();
        let s = if is_oo(point) { 1 } else { -1 };
        let z2 = self.sqr(z);
        let (a, b) = if f == Func::Fresnels {
            (self.sf1(Func::Sin, &z2), self.sf1(Func::Cos, &z2))
        } else {
            (self.sf1(Func::Cos, &z2), self.sf1(Func::Sin, &z2))
        };
        let body = self.a2(&self.m2(&a, &self.add_(p)), &self.m2(&b, &self.add_(q)));
        let body = self.subs1(&body, x, &self.m2(&s2pi, x))?;
        Ok(self.add_(vec![self.ratq(s, 2), body, self.o_inv(z, &self.int(n), x)?]))
    }
    fn leading_term_at_one(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Option<Expr>> {
        for n in 1..=4 {
            let s = self.eval_nseries(e, x, &self.int(n), logx, cdir)?;
            let s = self.remove_o(&s);
            if s == *e {
                return Ok(None);
            }
            if !s.is_zero() {
                return self.lterm(&s, x, logx, cdir).map(Some);
            }
        }
        Ok(None)
    }
    fn incomplete_elliptic_value(&self, f: Func, args: &[Expr], x: &Expr) -> Result<Option<Expr>> {
        let (z, m) = (&args[0], &args[1]);
        if self.free_symbols(z).contains(x) {
            return Ok(None);
        }
        let m = self.limit(m, x, &self.zero(), "+")?;
        let sine = self.sf1(Func::Sin, z);
        let cut = self.sub_(&self.m2(&m, &self.sqr(&sine)), &self.one());
        if facts(&m).finite() != Some(true)
            || facts(z).finite() != Some(true)
            || facts(&cut).zero() != Some(false)
        {
            return Ok(None);
        }
        let value = self.sf2(f, z, &m);
        Ok((facts(&value).zero() != Some(true)).then_some(value))
    }
    fn hyper_expand_func(&self, e: &Expr, a: &[Expr]) -> Option<Expr> {
        let (ap, bq, z) = super::hyper::hyper_parts(a);
        if ap.len() == 2 && bq.len() == 1 && z.is_one() {
            let (x, y, c) = (&ap[0], &ap[1], &bq[0]);
            let g = |v: &Expr| self.sf1(Func::Gamma, v);
            let num = self.m2(&g(c), &g(&self.sub_(&self.sub_(c, x), y)));
            let den = self.m2(&g(&self.sub_(c, x)), &g(&self.sub_(c, y)));
            return Some(self.div_(&num, &den));
        }
        let r = self.hyperexpand_(e);
        (r != *e).then_some(r)
    }
}
