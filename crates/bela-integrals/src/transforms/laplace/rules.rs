//! `_laplace_build_rules` and `_laplace_apply_simple_rules`: the table of
//! Laplace transforms from Bateman's tables, matched against the
//! deep-collected time function.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/laplace.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::Lt;
use crate::Error;
use crate::Result;
use crate::expr::{Compound, Expr, Func, Special};
use bela_solvers::ode_helpers as u;

/// One rule: `(time domain pattern, frequency-domain replacement,
/// condition, convergence plane)`; every preparation function is
/// `_laplace_deep_collect`.
pub(super) struct Rule {
    t_dom: Expr,
    s_dom: Expr,
    check: Expr,
    plane: Expr,
}

/// The table and its dummies `t` and `s`.
pub(crate) struct Rules {
    rules: Vec<Rule>,
    t: Expr,
    s: Expr,
}

/// Fixed dummy indices for the table's `t` and `s` (SymPy builds the
/// table once, `@cacheit`).
const T_INDEX: u64 = 0x4c54_5f74_0000_0001;
const S_INDEX: u64 = 0x4c54_5f73_0000_0001;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceRulesContextInternal {
    /// `_laplace_build_rules()`.
    fn laplace_build_rules(&self) -> Result<Rules>;
    /// `_laplace_apply_simple_rules(f, t, s)`.
    fn laplace_apply_simple_rules(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>>;
}

impl TransformsLaplaceRulesContextInternal for crate::Context {
    fn laplace_build_rules(&self) -> Result<Rules> {
        let c = self;
        let t = c.dummy(Some("t"), &[], Some(T_INDEX))?;
        let s = c.dummy(Some("s"), &[], Some(S_INDEX))?;
        let w = |n: &str| u::wild(c, n, std::slice::from_ref(&t));
        let (a, b, n, tau, omega) = (w("a")?, w("b")?, w("n")?, w("tau")?, w("omega")?);
        let f1 = |f: Func, x: Expr| c.func(f, &[x]);
        let f2 = |f: Func, x: Expr, y: Expr| c.func(f, &[x, y]);
        let i = |v: i64| c.int(v);
        let r = |p: i64, q: i64| u::rat(c, p, q);
        let rel = |k: Compound, x: &Expr, y: Expr| c.relational(k, x, &y);
        let gt = |x: &Expr, y: Expr| rel(Compound::StrictGreaterThan, x, y);
        let ge = |x: &Expr, y: Expr| rel(Compound::GreaterThan, x, y);
        let lt = |x: &Expr, y: Expr| rel(Compound::StrictLessThan, x, y);
        let le = |x: &Expr, y: Expr| rel(Compound::LessThan, x, y);
        let and = |v: Vec<Expr>| c.and_or(true, v);
        let or = |v: Vec<Expr>| c.and_or(false, v);
        let tru = c.special(Special::True);
        let zero = c.zero();
        let noo = c.special(Special::NegativeInfinity);
        let pi = c.special(Special::Pi);
        let eg = c.special(Special::EulerGamma);
        let sqrt = |x: Expr| x.sqrt();
        let exp = |x: Expr| x.exp();
        let log = |x: Expr| x.log();
        let abs = |x: Expr| x.abs();
        let re = |x: &Expr| f1(Func::Re, x.clone());
        let im = |x: &Expr| f1(Func::Im, x.clone());
        let arg = |x: Expr| f1(Func::Arg, x);
        let gamma = |x: Expr| f1(Func::Gamma, x);
        let erfc = |x: Expr| f1(Func::Erfc, x);
        let ei = |x: Expr| f1(Func::Ei, x);
        let at = &a * &t;
        // Abs(arg(x)) < pi
        let argpi = |x: Expr| -> Result<Expr> { lt(&abs(arg(x)?), pi.clone()) };
        let s2 = s.powi(2);
        let mut rules = vec![];
        let mut push = |t_dom: Expr, s_dom: Expr, check: Expr, plane: Expr| {
            rules.push(Rule {
                t_dom,
                s_dom,
                check,
                plane,
            })
        };
        let at_b = &at - &b;
        // 4.2.1
        push(a.clone(), &a / &s, tru.clone(), zero.clone());
        // Not in Bateman54
        push(
            f1(Func::DiracDelta, at_b.clone())?,
            exp(-(&s * &b) / &a) / abs(a.clone()),
            or(vec![
                and(vec![gt(&a, i(0))?, ge(&b, i(0))?])?,
                and(vec![lt(&a, i(0))?, le(&b, i(0))?])?,
            ])?,
            noo.clone(),
        );
        push(
            f1(Func::DiracDelta, at_b.clone())?,
            i(0),
            or(vec![
                and(vec![lt(&a, i(0))?, ge(&b, i(0))?])?,
                and(vec![gt(&a, i(0))?, le(&b, i(0))?])?,
            ])?,
            noo.clone(),
        );
        // 4.4.1
        let hv = c.heaviside1(&at_b)?;
        push(
            hv.clone(),
            exp(-(&s * &b) / &a) / &s,
            and(vec![gt(&a, i(0))?, gt(&b, i(0))?])?,
            zero.clone(),
        );
        push(
            hv.clone(),
            (1 - exp(-(&s * &b) / &a)) / &s,
            and(vec![lt(&a, i(0))?, lt(&b, i(0))?])?,
            zero.clone(),
        );
        push(
            hv.clone(),
            1 / &s,
            and(vec![gt(&a, i(0))?, le(&b, i(0))?])?,
            zero.clone(),
        );
        push(
            hv,
            i(0),
            and(vec![lt(&a, i(0))?, gt(&b, i(0))?])?,
            zero.clone(),
        );
        // 4.2.3
        push(t.clone(), 1 / s.powi(2), tru.clone(), zero.clone());
        let atb = &at + &b;
        let boa = &b / &a;
        // 4.2.6
        push(
            1 / &atb,
            -exp(-(&boa * &s)) * ei(-(&boa * &s))? / &a,
            argpi(boa.clone())?,
            zero.clone(),
        );
        // 4.2.18
        push(
            1 / sqrt(atb.clone()),
            sqrt(&a * &pi / &s) * exp(&boa * &s) * erfc(sqrt(&boa * &s))? / &a,
            argpi(boa.clone())?,
            zero.clone(),
        );
        // 4.2.20
        push(
            atb.pow(&r(-3, 2)),
            2 * b.pow(&r(-1, 2))
                - 2 * (&pi * &s / &a).pow(&r(1, 2)) * exp(&boa * &s) * erfc(sqrt(&boa * &s))? / &a,
            argpi(boa.clone())?,
            zero.clone(),
        );
        // 4.2.22
        push(
            sqrt(t.clone()) / (&t + &b),
            sqrt(&pi / &s) - &pi * sqrt(b.clone()) * exp(&b * &s) * erfc(sqrt(&b * &s))?,
            argpi(b.clone())?,
            zero.clone(),
        );
        // Substitution t=u**2 gives 2*integral(exp(-s*u**2)/(a+u**2), u).
        // Keep the Python float spelling as well as the exact rational power.
        for power in [r(3, 2), c.float(1.5)] {
            push(
                1 / (&a * sqrt(t.clone()) + t.pow(&power)),
                &pi / sqrt(a.clone()) * exp(&a * &s) * erfc(sqrt(&a * &s))?,
                gt(&a, zero.clone())?,
                zero.clone(),
            );
        }
        // 4.3.1
        push(
            t.pow(&n),
            gamma(&n + 1)? / s.pow(&(&n + 1)),
            gt(&n, i(-1))?,
            zero.clone(),
        );
        // 4.3.4
        push(
            atb.pow(&n),
            a.pow(&n) * f2(Func::Uppergamma, &n + 1, &boa * &s)? * exp(&boa * &s)
                / s.pow(&(&n + 1)),
            // A positive real scale can be pulled through a principal power
            // without rotating across its branch cut.
            and(vec![
                gt(&a, zero.clone())?,
                gt(&n, i(-1))?,
                argpi(boa.clone())?,
            ])?,
            zero.clone(),
        );
        // 4.3.7
        push(
            t.pow(&n) / (&t + &a),
            a.pow(&n) * gamma(&n + 1)? * exp(&a * &s) * f2(Func::Uppergamma, -&n, &a * &s)?,
            and(vec![gt(&a, zero.clone())?, gt(&n, i(-1))?])?,
            zero.clone(),
        );
        // 4.5.1
        push(
            exp(&at - &tau),
            exp(-&tau) / (&s - &a),
            tru.clone(),
            re(&a)?,
        );
        // 4.5.2
        push(
            &t * exp(&at - &tau),
            exp(-&tau) / (&s - &a).powi(2),
            tru.clone(),
            re(&a)?,
        );
        // 4.5.3
        push(
            t.pow(&n) * exp(at.clone()),
            gamma(&n + 1)? / (&s - &a).pow(&(&n + 1)),
            gt(&re(&n)?, i(-1))?,
            re(&a)?,
        );
        let t2 = t.powi(2);
        // 4.5.21
        push(
            exp(-(&a * &t2)),
            sqrt(&pi / 4 / &a) * exp(&s2 / 4 / &a) * erfc(&s / sqrt(4 * &a))?,
            gt(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.22
        push(
            &t * exp(-(&a * &t2)),
            1 / (2 * &a)
                - 2 / sqrt(pi.clone()) / (4 * &a).pow(&r(3, 2)) * &s * erfc(&s / sqrt(4 * &a))?,
            gt(&re(&a)?, i(0))?,
            zero.clone(),
        );
        let aot = &a / &t;
        let sas = sqrt(&a * &s);
        // 4.5.25
        push(
            exp(-&aot),
            2 * sqrt(&a / &s) * f2(Func::Besselk, i(1), 2 * &sas)?,
            ge(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.26
        push(
            sqrt(t.clone()) * exp(-&aot),
            r(1, 2) * sqrt(&pi / s.powi(3)) * (1 + 2 * &sas) * exp(-2 * &sas),
            ge(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.27
        push(
            exp(-&aot) / sqrt(t.clone()),
            sqrt(&pi / &s) * exp(-2 * &sas),
            ge(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.28
        push(
            exp(-&aot) / (&t * sqrt(t.clone())),
            sqrt(&pi / &a) * exp(-2 * &sas),
            gt(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.29
        push(
            t.pow(&n) * exp(-&aot),
            2 * (&a / &s).pow(&((&n + 1) / 2)) * f2(Func::Besselk, &n + 1, 2 * &sas)?,
            gt(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.5.36
        push(
            exp(-(&a * exp(-&t))),
            a.pow(&-&s) * f2(Func::Lowergamma, s.clone(), a.clone())?,
            tru.clone(),
            zero.clone(),
        );
        // 4.5.37
        push(
            exp(-(&a * exp(t.clone()))),
            a.pow(&s) * f2(Func::Uppergamma, -&s, a.clone())?,
            gt(&re(&a)?, i(0))?,
            zero.clone(),
        );
        // 4.6.1
        push(
            log(at.clone()),
            -log(exp(eg.clone()) * &s / &a) / &s,
            gt(&a, i(0))?,
            zero.clone(),
        );
        // 4.6.4
        push(
            log(1 + &at),
            -exp(&s / &a) / &s * ei(-&s / &a)?,
            argpi(a.clone())?,
            zero.clone(),
        );
        // 4.6.5
        push(
            log(atb.clone()),
            (log(b.clone()) - exp(&s / &b / &a) / &s * &a * ei(-&s / &b)?) / &s * &a,
            and(vec![gt(&a, i(0))?, argpi(b.clone())?])?,
            zero.clone(),
        );
        // 4.6.9
        push(
            log(t.clone()) / sqrt(t.clone()),
            -sqrt(&pi / &s) * log(4 * &s * exp(eg.clone())),
            tru.clone(),
            zero.clone(),
        );
        // 4.6.11
        push(
            t.pow(&n) * log(t.clone()),
            gamma(&n + 1)? * s.pow(&(-&n - 1)) * (f1(Func::Digamma, &n + 1)? - log(s.clone())),
            gt(&re(&n)?, i(-1))?,
            zero.clone(),
        );
        // 4.6.13
        push(
            log(at.clone()).powi(2),
            (log(exp(eg.clone()) * &s / &a).powi(2) + pi.powi(2) / 6) / &s,
            gt(&a, i(0))?,
            zero.clone(),
        );
        let wt = &omega * &t;
        let sin = |x: Expr| f1(Func::Sin, x);
        let cos = |x: Expr| f1(Func::Cos, x);
        let w2 = omega.powi(2);
        let imw = abs(im(&omega)?);
        // 4.7.1
        push(
            sin(wt.clone())?,
            &omega / (&s2 + &w2),
            tru.clone(),
            imw.clone(),
        );
        // 4.7.2
        push(
            abs(sin(wt.clone())?),
            &omega / (&s2 + &w2) * f1(Func::Coth, &pi * &s / 2 / &omega)?,
            gt(&omega, i(0))?,
            zero.clone(),
        );
        // 4.7.16
        push(
            sin(wt.clone())? / &t,
            f1(Func::Atan, &omega / &s)?,
            tru.clone(),
            imw.clone(),
        );
        let l4 = log(1 + 4 * &w2 / &s2);
        // 4.7.17
        push(
            sin(wt.clone())?.powi(2) / &t,
            &l4 / 4,
            tru.clone(),
            2 * &imw,
        );
        // 4.7.20
        push(
            sin(wt.clone())?.powi(2) / &t2,
            &omega * f1(Func::Atan, 2 * &omega / &s)? - &s * &l4 / 4,
            tru.clone(),
            2 * &imw,
        );
        // 4.7.43
        push(cos(wt.clone())?, &s / (&s2 + &w2), tru.clone(), imw.clone());
        // 4.7.45
        push(
            cos(wt.clone())?.powi(2),
            (&s2 + 2 * &w2) / (&s2 + 4 * &w2) / &s,
            tru.clone(),
            2 * &imw,
        );
        let (a2, b2) = (a.powi(2), b.powi(2));
        let imab = abs(im(&a)?) + abs(im(&b)?);
        let bt = &b * &t;
        // 4.7.78
        push(
            sin(at.clone())? * sin(bt.clone())?,
            2 * &a * &b * &s / (&s2 + (&a + &b).powi(2)) / (&s2 + (&a - &b).powi(2)),
            tru.clone(),
            imab.clone(),
        );
        // 4.7.79
        push(
            cos(at.clone())? * sin(bt.clone())?,
            &b * (&s2 - &a2 + &b2) / (&s2 + (&a + &b).powi(2)) / (&s2 + (&a - &b).powi(2)),
            tru.clone(),
            imab.clone(),
        );
        // 4.7.80
        push(
            cos(at.clone())? * cos(bt.clone())?,
            &s * (&s2 + &a2 + &b2) / (&s2 + (&a + &b).powi(2)) / (&s2 + (&a - &b).powi(2)),
            tru.clone(),
            imab,
        );
        let rea = abs(re(&a)?);
        let sinh = |x: Expr| f1(Func::Sinh, x);
        let cosh = |x: Expr| f1(Func::Cosh, x);
        // 4.9.1
        push(
            sinh(at.clone())?,
            &a / (&s2 - &a2),
            tru.clone(),
            rea.clone(),
        );
        // 4.9.2
        push(
            cosh(at.clone())?,
            &s / (&s2 - &a2),
            tru.clone(),
            rea.clone(),
        );
        // 4.9.3
        push(
            sinh(at.clone())?.powi(2),
            2 * &a2 / (s.powi(3) - 4 * &a2 * &s),
            tru.clone(),
            2 * &rea,
        );
        // 4.9.4
        push(
            cosh(at.clone())?.powi(2),
            (&s2 - 2 * &a2) / (s.powi(3) - 4 * &a2 * &s),
            tru.clone(),
            2 * &rea,
        );
        // 4.9.12
        push(
            sinh(at.clone())? / &t,
            log((&s + &a) / (&s - &a)) / 2,
            tru.clone(),
            rea.clone(),
        );
        let mn1 = -&n - 1;
        // 4.9.18
        push(
            t.pow(&n) * sinh(at.clone())?,
            gamma(&n + 1)? / 2 * ((&s - &a).pow(&mn1) - (&s + &a).pow(&mn1)),
            gt(&n, i(-2))?,
            abs(a.clone()),
        );
        // 4.9.19
        push(
            t.pow(&n) * cosh(at.clone())?,
            gamma(&n + 1)? / 2 * ((&s - &a).pow(&mn1) + (&s + &a).pow(&mn1)),
            gt(&n, i(-1))?,
            abs(a.clone()),
        );
        // 4.12.2
        push(
            f1(Func::Erf, at.clone())?,
            exp(&s2 / (2 * &a).powi(2)) * erfc(&s / (2 * &a))? / &s,
            lt(&(4 * abs(arg(a.clone())?)), pi.clone())?,
            zero.clone(),
        );
        let half = r(1, 2);
        let ima = abs(im(&a)?);
        let sqp = sqrt(&s2 + &a2);
        // 4.14.1
        push(
            f2(Func::Besselj, n.clone(), at.clone())?,
            a.pow(&n) / (sqp.clone() * (&s + &sqp).pow(&n)),
            gt(&re(&n)?, i(-1))?,
            ima.clone(),
        );
        // 4.14.7
        push(
            t.pow(&b) * f2(Func::Besselj, n.clone(), at.clone())?,
            i(2).pow(&n) / sqrt(pi.clone())
                * gamma(&n + &half)?
                * a.pow(&n)
                * (&s2 + &a2).pow(&(-&n - &half)),
            and(vec![gt(&re(&n)?, -&half)?, u::eq(c, &b, &n)?])?,
            ima.clone(),
        );
        // 4.14.8
        push(
            t.pow(&b) * f2(Func::Besselj, n.clone(), at.clone())?,
            i(2).pow(&(&n + 1)) / sqrt(pi.clone())
                * gamma(&n + r(3, 2))?
                * a.pow(&n)
                * &s
                * (&s2 + &a2).pow(&(-&n - r(3, 2))),
            and(vec![gt(&re(&n)?, i(-1))?, u::eq(c, &b, &(&n + 1))?])?,
            ima.clone(),
        );
        // 4.15.19
        push(
            f2(Func::Besselj, i(0), &a * sqrt(&t2 + &b * &t))?,
            exp(&b * &s - &b * &sqp) / &sqp,
            argpi(b.clone())?,
            ima.clone(),
        );
        let sqm = sqrt(&s2 - &a2);
        // 4.16.1
        push(
            f2(Func::Besseli, n.clone(), at.clone())?,
            a.pow(&n) / (sqm.clone() * (&s + &sqm).pow(&n)),
            gt(&re(&n)?, i(-1))?,
            rea.clone(),
        );
        // 4.16.6
        push(
            t.pow(&b) * f2(Func::Besseli, n.clone(), at.clone())?,
            i(2).pow(&n) / sqrt(pi.clone())
                * gamma(&n + &half)?
                * a.pow(&n)
                * (&s2 - &a2).pow(&(-&n - &half)),
            and(vec![gt(&re(&n)?, -&half)?, u::eq(c, &b, &n)?])?,
            rea.clone(),
        );
        // 4.16.7
        push(
            t.pow(&b) * f2(Func::Besseli, n.clone(), at.clone())?,
            i(2).pow(&(&n + 1)) / sqrt(pi.clone())
                * gamma(&n + r(3, 2))?
                * a.pow(&n)
                * &s
                * (&s2 - &a2).pow(&(-&n - r(3, 2))),
            and(vec![gt(&re(&n)?, i(-1))?, u::eq(c, &b, &(&n + 1))?])?,
            rea.clone(),
        );
        // 4.15.44
        push(
            f2(Func::Bessely, i(0), at.clone())?,
            i(-2) / &pi * f1(Func::Asinh, &s / &a)? / &sqp,
            tru.clone(),
            ima,
        );
        // 4.16.23
        push(
            f2(Func::Besselk, i(0), at.clone())?,
            log((&s + &sqm) / &a) / &sqm,
            tru,
            -re(&a)?,
        );
        Ok(Rules { rules, t, s })
    }
    fn laplace_apply_simple_rules(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Option<Lt>> {
        let rules = self.laplace_build_rules()?;
        let prep_f = self.laplace_deep_collect(&self.subs(f, t, &rules.t)?, &rules.t)?;
        for rule in &rules.rules {
            let Some(ma) = super::prog::mtch(self, &prep_f, &rule.t_dom)? else {
                continue;
            };
            let c = match u::xreplace(&rule.check, &ma.0) {
                Ok(c) => c,
                Err(Error::Type(_) | Error::RelationalTruth(_)) => continue,
                Err(e) => return Err(e),
            };
            if u::is_true(&c) {
                let r = self.subs(&u::xreplace(&rule.s_dom, &ma.0)?, &rules.s, s)?;
                return Ok(Some((
                    r,
                    u::xreplace(&rule.plane, &ma.0)?,
                    self.special(Special::True),
                )));
            }
        }
        Ok(None)
    }
}
