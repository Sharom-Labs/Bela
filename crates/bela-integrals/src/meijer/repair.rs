//! bela correction (not in SymPy 1.14): rebuild a Meijer-G antiderivative
//! that branch_check.rs found wrong, by a route that avoids the polar
//! assumption on `x` responsible for the error.
//!
//! meijerint treats `x` as a polar number: it denests `sqrt(x**2)` to `x`
//! and takes the `(x**3*exp_polar(I*pi))**(1/3)` hidden in
//! `lowergamma(1/3, x**3*exp_polar(I*pi))` as `x*exp(I*pi/3)`. Unpolarified,
//! such a result is right only near the positive real axis
//! (docs/known-differences-index.md, bug 9). Two repairs, each accepted only when the
//! rebuilt result differentiates back to the integrand at every probe inside
//! each piece's own region:
//!
//! - **Power substitution.** For `f = x**m*g(x**n)` with `n` dividing
//!   `m + 1` (the largest such `n` dividing every power of `x` in `g`), `u = x**n` turns the integral into `int u**k*g(u) du/n` with
//!   integer `k`, whose antiderivative `H(u)` gives `H(x**n)` exactly: no
//!   power of `x` is ever denested. `1/(x*sqrt(x**2 + 3))` gets
//!   `-sqrt(3)*atanh(sqrt(3)*sqrt(x**2 + 3)/3)/3` instead of
//!   `-sqrt(3)*asinh(sqrt(3)/x)/3`, which is wrong for every `x < 0`.
//! - **Lower gamma polar factor.** `lowergamma(s, W) = W**s*g(s, W)` with
//!   `g` entire in `W`. The polar factor `W**s` is denested as meijerint
//!   intends, while `g(s, w) = w**(-s)*lowergamma(s, w)` for the
//!   unpolarified `w` is kept whole, so `exp(x**3)` gets
//!   `-x*lowergamma(1/3, -x**3)/(3*(-x**3)**(1/3))` up to a constant factor.
//! - **Logarithm over a linear factor.** For `f = k*log(u)/(a + b*x)` with
//!   `u = c*x + d` and `u0 = d - a*c/b != 0` (the zero of `a + b*x` in
//!   `u`), `F = k*(log(u)*log(1 - u/u0) + polylog(2, u/u0))/b`: its
//!   derivative is `k*log(u)/(a + b*x)` using only `log' = 1/z` and
//!   `polylog(2, z)' = -log(1 - z)/z` on the principal branches, so it
//!   holds on the whole plane off the cuts. meijerint's splitting-point
//!   shift writes `log(t - 1)` as `log(1 - t) + I*pi`, true on one
//!   half-plane only (`log(t)/(1 + t)`, Apostol #156, gets
//!   `log(t)*log(t + 1) + polylog(2, -t)`).
//! - **Polar parameters.** meijerint's lookup lifts each symbolic
//!   parameter to a polar number, so `sqrt(c + d*x**2)` becomes
//!   `sqrt(c)*sqrt(1 + d*x**2/c)` and `1/(x**2*sqrt(c + d*x**2))` gets
//!   `-sqrt(1 + d*x**2/c)/(sqrt(c)*x)`, right only for `c > 0`. Writing each
//!   power `(N/D)**e` with an `x`-free denominator as `N**e*D**(-e)` lets
//!   the powers of `D` combine with the outer factors, giving
//!   `-sqrt(c + d*x**2)/(c*x)`, right for every `c` and `d`. Tried only on
//!   results right exactly when the parameters are positive (bug 8's
//!   Conditional verdict), so declined results keep their next method.
//! - **Nested square root over a quartic.** For
//!   `f = k*sqrt(c*x**2 + d*S)/S` with `S = sqrt(a + b*x**4)` and
//!   `c**2 = b*d**2`, `F = k*d*atanh(sqrt(2*c)*x/W)/sqrt(2*c)` with
//!   `W = sqrt(c*x**2 + d*S)`. Differentiating uses only `W**2 = c*x**2 +
//!   d*S`, `S**2 = a + b*x**4` and `atanh' = 1/(1 - z**2)`:
//!   `F' = k*d**2*a/(S*W*(W**2 - 2*c*x**2))` and `W**2*(W**2 - 2*c*x**2) =
//!   d**2*S**2 - c**2*x**4 = d**2*a`, so `F' = k*W/S` for every choice of
//!   the square roots. meijerint's unexpanded `x*meijerg(..., x**4)` is
//!   right only for `Abs(arg(x)) < pi/4` and the real line (Welz #14, #15).
use super::super::has_node;
use super::rewrite::integer;
use super::*;
use crate::assume::facts;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerRepairContextInternal {
    /// A result right everywhere for the integrand `f` whose Meijer-G
    /// antiderivative from rewrite `r` was found wrong, or None.
    fn meijer_repair(&self, f: &Expr, x: &Expr, r: &Rewrite1) -> Result<Option<Expr>>;
    /// Each `lowergamma(s, W)` in `h` (`W` depending on `x`, `s` not an
    /// integer) as `W**s*d` for a fresh symbol `d` standing for the entire
    /// part `w**(-s)*lowergamma(s, w)`, `w` the unpolarified `W`; `held`
    /// collects `(d, entire part)` for substitution after cleaning.
    fn meijer_hold_lowergamma(
        &self,
        h: &Expr,
        x: &Expr,
        held: &mut Vec<(Expr, Expr)>,
    ) -> Result<Expr>;
    /// `f = x**m*g(x**n)` (`n >= 2` the gcd of `m + 1` and every other
    /// occurrence of `x`, each a power `x**k`): the
    /// integrand in `u = x**n`, `u**((m + 1)/n - 1)*g(u)/n`, and `n`.
    fn meijer_power_substitution(&self, f: &Expr, x: &Expr, u: &Expr) -> Option<(Expr, i64)>;
    /// The power-substitution repair: `H(x**n)` when meijerint finds a
    /// closed form `H(u)` for the substituted integrand, or else when
    /// manualintegrate does (meijerint's own `H(u)` can be wrong, as for
    /// `1/sqrt(u**2 - 2)` from `x**4/sqrt(x**10 - 2)`).
    fn meijer_repair_power(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `(slope, value at 0)` when `e` is `p*x + q` with `p != 0` free of `x`.
    fn meijer_line_in_x(&self, e: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>>;
    /// The parts `(k, u, b, u0)` of `f = k*log(u)/(a + b*x)` with
    /// `u = c*x + d` and `u0 = d - a*c/b` not identically zero, or None.
    fn meijer_log_linear_parts(&self, f: &Expr, x: &Expr) -> Result<Option<[Expr; 4]>>;
    /// The logarithm-over-linear repair (see the module comment): `F` for
    /// `f = k*log(c*x + d)/(a + b*x)` with `u0 = d - a*c/b` not identically
    /// zero, or None. The probes take `u0 != 0`; meijer_log_linear_guard
    /// adds the case `u0 = 0` when it is possible.
    fn meijer_repair_log_linear(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// The validated log-over-linear result `F`, or, when `u0` may vanish
    /// (`log(t)/(t + a)`, `u0 = -a`), `Piecewise((F, Ne(u0, 0)),
    /// (k*log(u)**2/(2*b), True))`: for `u0 = 0`, `a + b*x = b*u/c` and
    /// `f = k*c*log(u)/(b*u)`, whose antiderivative is `k*log(u)**2/(2*b)`.
    fn meijer_log_linear_guard(&self, f: &Expr, x: &Expr, res: Expr) -> Result<Expr>;
    /// The polar-parameter repair (see the module comment): `res` with each
    /// power `B**e` (`e` a non-integer rational, `B` depending on `x`)
    /// whose base is `N/D` over an `x`-free `D` written `N**e*D**(-e)`, or
    /// None when there is no such power or no parameter.
    fn meijer_repair_param_denominators(
        &self,
        f: &Expr,
        x: &Expr,
        res: &Expr,
    ) -> Result<Option<Expr>>;
    /// `(a, b)` when `q` is `a + b*x**4` with `a, b != 0` free of `x`.
    fn meijer_quartic_in_x(&self, q: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>>;
    /// The nested-square-root repair (see the module comment): `F` for
    /// `f = k*sqrt(c*x**2 + d*sqrt(a + b*x**4))/sqrt(a + b*x**4)` with
    /// `c**2 = b*d**2`, or None.
    fn meijer_repair_nested_sqrt(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

impl MeijerRepairContextInternal for crate::Context {
    fn meijer_repair(&self, f: &Expr, x: &Expr, r: &Rewrite1) -> Result<Option<Expr>> {
        type Repair = fn(&Context, &Expr, &Expr) -> Result<Option<Expr>>;
        let repairs: [Repair; 4] = [
            Context::meijer_repair_log_linear,
            Context::meijer_repair_nested_sqrt,
            Context::meijer_repair_power,
            Context::meijer_repair_binomial,
        ];
        for (i, repair) in repairs.into_iter().enumerate() {
            let saved = super::branch_check::counters();
            let candidate = repair(self, f, x);
            super::branch_check::restore_counters(saved);
            match candidate {
                Ok(Some(e)) if self.meijer_valid_everywhere(f, x, &e) => {
                    if i == 0 {
                        // meijer_repair_log_linear
                        return Ok(Some(self.meijer_log_linear_guard(f, x, e)?));
                    }
                    return Ok(Some(e));
                }
                Err(e) if crate::recursion::is_recursion_error(&e) => return Err(e),
                _ => {}
            }
        }
        let held = self.meijer_indefinite_assemble(f, x, r, true);
        match held {
            Ok(e) if self.meijer_valid_everywhere(f, x, &e) => Ok(Some(e)),
            Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
            _ => Ok(None),
        }
    }
    fn meijer_hold_lowergamma(
        &self,
        h: &Expr,
        x: &Expr,
        held: &mut Vec<(Expr, Expr)>,
    ) -> Result<Expr> {
        self.replace_bottom_up(h, &mut |n| {
            let Node::Func(Func::Lowergamma, a) = n.node() else {
                return Ok(None);
            };
            if !super::super::has(&a[1], x) || integer(&a[0]).is_some() {
                return Ok(None);
            }
            let w = self.unpolarify(&a[1], false)?;
            let order = self.unpolarify(&a[0], false)?;
            let d = self.dummy(Some("g"), &[], None)?;
            let entire = self.mul_(vec![
                self.pow_(&w, &self.neg_(&order)),
                self.func_(Func::Lowergamma, vec![order, w]),
            ]);
            held.push((d.clone(), entire));
            Ok(Some(self.mul_(vec![self.pow_(&a[1], &a[0]), d])))
        })
    }
    fn meijer_power_substitution(&self, f: &Expr, x: &Expr, u: &Expr) -> Option<(Expr, i64)> {
        let mut m: i64 = 0;
        let mut rest = vec![];
        for factor in self.make_mul_args(f) {
            if factor == *x {
                m = m.checked_add(1)?;
                continue;
            }
            if let Node::Pow([base, exponent]) = factor.node()
                && base == x
                && let Some(k) = integer(exponent)
            {
                m = m.checked_add(k)?;
                continue;
            }
            rest.push(factor);
        }
        let rest = self.mul_(rest);
        // Exponents of x in the rest; None when x appears otherwise.
        fn exponents(e: &Expr, x: &Expr, out: &mut Vec<i64>) -> bool {
            if e == x {
                return false;
            }
            if let Node::Pow([base, exponent]) = e.node()
                && base == x
            {
                return match integer(exponent) {
                    Some(k) => {
                        out.push(k);
                        true
                    }
                    None => false,
                };
            }
            e.args().iter().all(|a| exponents(a, x, out))
        }
        let mut ks = vec![];
        if !exponents(&rest, x, &mut ks) || ks.is_empty() {
            return None;
        }
        // The largest `n` dividing every exponent and `m + 1`: `x**4` with
        // `x**10` takes `u = x**5` (Stewart #363).
        let n = ks
            .iter()
            .fold(0i64, |g, k| gcd(g, k.checked_abs().unwrap_or(0)));
        let n = gcd(n, m.checked_add(1)?.checked_abs()?);
        // Only negative powers in the rest: `u = 1/x` for `sqrt(1 + 1/x)`.
        let n = if ks.iter().all(|k| *k < 0) { -n } else { n };
        if (0..2).contains(&n) {
            return None;
        }
        let g = self
            .replace_bottom_up(&rest, &mut |e| {
                Ok(match e.node() {
                    Node::Pow([base, exponent]) if base == x => {
                        integer(exponent).map(|k| self.pow_(u, &self.int(k / n)))
                    }
                    _ => None,
                })
            })
            .ok()?;
        if super::super::has(&g, x) {
            return None;
        }
        let k = (m + 1) / n - 1;
        let fu = self.div_(
            &self.mul_(vec![self.pow_(u, &self.int(k)), g]),
            &self.int(n),
        );
        Some((fu, n))
    }
    fn meijer_repair_power(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let u = self.dummy(Some("u"), &[], None)?;
        let Some((fu, n)) = self.meijer_power_substitution(f, x, &u) else {
            return Ok(None);
        };
        let closed = |h: &Expr| {
            !has_node(h, |e| {
                matches!(
                    e.node(),
                    Node::Func(Func::Hyper | Func::Meijerg, _)
                        | Node::Compound(
                            crate::expr::Compound::Integral
                                | crate::expr::Compound::NonElementaryIntegral,
                            _
                        )
                )
            })
        };
        let xn = self.pow_(x, &self.int(n));
        if let Some(h) = self.meijerint_indefinite(&fu, &u)?
            && closed(&h)
        {
            let e = self.subs(&h, &u, &xn)?;
            if self.meijer_valid_everywhere(f, x, &e) {
                return Ok(Some(e));
            }
        }
        let h = match self.manualintegrate_hook(&fu, &u)? {
            crate::methods::Attempt::Done(h) if closed(&h) => h,
            _ => return Ok(None),
        };
        Ok(Some(self.subs(&h, &u, &xn)?))
    }
    fn meijer_line_in_x(&self, e: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
        let slope = self.expand(&crate::diff::diff(e, x)?)?;
        if slope.is_zero() || super::super::has(&slope, x) {
            return Ok(None);
        }
        let value = self.expand(&self.subs(e, x, &self.zero())?)?;
        let line = self.add_(vec![
            self.mul_(vec![slope.clone(), x.clone()]),
            value.clone(),
        ]);
        if super::super::has(&value, x) || !self.expand(&self.sub_(e, &line))?.is_zero() {
            return Ok(None);
        }
        Ok(Some((slope, value)))
    }
    fn meijer_log_linear_parts(&self, f: &Expr, x: &Expr) -> Result<Option<[Expr; 4]>> {
        let mut log_arg = None;
        let mut linear = None;
        let mut rest = vec![];
        for factor in self.make_mul_args(f) {
            match factor.node() {
                Node::Func(Func::Log, a) if a.len() == 1 && log_arg.is_none() => {
                    log_arg = Some(a[0].clone());
                    continue;
                }
                Node::Pow([base, exponent])
                    if linear.is_none()
                        && integer(exponent) == Some(-1)
                        && super::super::has(base, x) =>
                {
                    linear = Some(base.clone());
                    continue;
                }
                _ => {}
            }
            if super::super::has(&factor, x) {
                return Ok(None);
            }
            rest.push(factor);
        }
        let (Some(u), Some(l)) = (log_arg, linear) else {
            return Ok(None);
        };
        let (Some((c, d)), Some((b, a))) =
            (self.meijer_line_in_x(&u, x)?, self.meijer_line_in_x(&l, x)?)
        else {
            return Ok(None);
        };
        let u0 = self.expand(&self.sub_(&d, &self.div_(&self.mul_(vec![a, c]), &b)))?;
        if u0.is_zero() {
            return Ok(None);
        }
        Ok(Some([self.mul_(rest), u, b, u0]))
    }
    fn meijer_repair_log_linear(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let Some([k, u, b, u0]) = self.meijer_log_linear_parts(f, x)? else {
            return Ok(None);
        };
        let ratio = self.div_(&u, &u0);
        let log_u = self.func_(Func::Log, vec![u.clone()]);
        let log_rest = self.func_(Func::Log, vec![self.sub_(&self.one(), &ratio)]);
        let dilog = self.func_(Func::Polylog, vec![self.int(2), ratio]);
        Ok(Some(self.div_(
            &self.mul_(vec![
                k,
                self.add_(vec![self.mul_(vec![log_u, log_rest]), dilog]),
            ]),
            &b,
        )))
    }
    fn meijer_log_linear_guard(&self, f: &Expr, x: &Expr, res: Expr) -> Result<Expr> {
        let Some([k, u, b, u0]) = self.meijer_log_linear_parts(f, x)? else {
            return Ok(res);
        };
        if facts(&u0).zero() == Some(false) {
            return Ok(res);
        }
        let log_u = self.func_(Func::Log, vec![u]);
        let degenerate = self.div_(
            &self.mul_(vec![k, self.pow_(&log_u, &self.int(2))]),
            &self.mul_(vec![self.int(2), b]),
        );
        let ne = self.relational(crate::expr::Compound::Unequality, &u0, &self.zero())?;
        Ok(self.piecewise(vec![(res, ne), (degenerate, truth(self))], true))
    }
    fn meijer_repair_param_denominators(
        &self,
        f: &Expr,
        x: &Expr,
        res: &Expr,
    ) -> Result<Option<Expr>> {
        if !self.free_symbols(f).iter().any(|s| s != x) {
            return Ok(None);
        }
        let mut changed = false;
        let r = self.replace_bottom_up(res, &mut |n| {
            let Node::Pow([base, e]) = n.node() else {
                return Ok(None);
            };
            if !matches!(e.node(), Node::Number(_))
                || integer(e).is_some()
                || !super::super::has(base, x)
            {
                return Ok(None);
            }
            let (num, den) = self.as_numer_denom(&self.together(base)?);
            if den.is_one() || super::super::has(&den, x) {
                return Ok(None);
            }
            changed = true;
            Ok(Some(self.mul_(vec![
                self.pow_(&num, e),
                self.pow_(&den, &self.neg_(e)),
            ])))
        })?;
        Ok(changed.then_some(r))
    }
    fn meijer_quartic_in_x(&self, q: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
        let a = self.expand(&self.subs(q, x, &self.zero())?)?;
        let x4 = self.pow_(x, &self.int(4));
        let b = self.expand(&self.div_(&self.sub_(q, &a), &x4))?;
        if a.is_zero() || b.is_zero() || super::super::has(&a, x) || super::super::has(&b, x) {
            return Ok(None);
        }
        Ok(Some((a, b)))
    }
    fn meijer_repair_nested_sqrt(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let half = self.rat(1.into(), 2.into());
        let neg_half = self.rat((-1).into(), 2.into());
        let mut quartic = None;
        let mut nested = None;
        let mut rest = vec![];
        for factor in self.make_mul_args(f) {
            if let Node::Pow([base, exponent]) = factor.node() {
                if *exponent == neg_half && quartic.is_none() {
                    quartic = Some(base.clone());
                    continue;
                }
                if *exponent == half && nested.is_none() {
                    nested = Some(base.clone());
                    continue;
                }
            }
            if super::super::has(&factor, x) {
                return Ok(None);
            }
            rest.push(factor);
        }
        let (Some(q), Some(n)) = (quartic, nested) else {
            return Ok(None);
        };
        let Some((_, b)) = self.meijer_quartic_in_x(&q, x)? else {
            return Ok(None);
        };
        let s = self.pow_(&q, &half);
        // n = c*x**2 + d*S: the term holding S gives d, the rest c*x**2.
        let mut d = None;
        let mut others = vec![];
        for term in self.make_add_args(&n) {
            let ratio = self.div_(&term, &s);
            if d.is_none() && !super::super::has(&ratio, x) {
                d = Some(ratio);
            } else {
                others.push(term);
            }
        }
        let Some(d) = d else {
            return Ok(None);
        };
        let c = self.expand(&self.div_(&self.add_(others), &self.pow_(x, &self.int(2))))?;
        if c.is_zero() || super::super::has(&c, x) {
            return Ok(None);
        }
        let condition = self.expand(&self.sub_(
            &self.pow_(&c, &self.int(2)),
            &self.mul_(vec![b, self.pow_(&d, &self.int(2))]),
        ))?;
        if !condition.is_zero() {
            return Ok(None);
        }
        let k = self.pow_(&self.mul_(vec![self.int(2), c]), &half);
        let w = self.pow_(&n, &half);
        let atanh = self.func_(
            Func::Atanh,
            vec![self.div_(&self.mul_(vec![k.clone(), x.clone()]), &w)],
        );
        let mut factors = rest;
        factors.push(d);
        factors.push(atanh);
        Ok(Some(self.div_(&self.mul_(factors), &k)))
    }
}
