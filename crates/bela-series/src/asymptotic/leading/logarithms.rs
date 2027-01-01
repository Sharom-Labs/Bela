use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::text::Excerpt;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsymptoticLeadingLogarithmsContextInternal {
    /// `log._eval_as_leading_term`.
    fn log_eval_as_leading_term(
        &self,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr>;
    /// `self.rewrite(log)._eval_as_leading_term(...)`.
    fn log_form_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
        expand: bool,
    ) -> Result<Expr>;
    /// The branch-cut term of `log`'s leading term and series:
    /// `-2*I*pi*Heaviside(-im(coeff), 0)` from the first non-real term of
    /// `z.asymptotic_lseries(t)` (among the first five), or 0.
    fn log_branch_term(&self, z: &Expr, t: &Expr) -> Result<Expr>;
}

impl AsymptoticLeadingLogarithmsContextInternal for crate::Context {
    fn log_eval_as_leading_term(
        &self,
        arg: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
    ) -> Result<Expr> {
        let arg0 = self.together_(arg);
        let t = self.new_dummy(Some("t"), &[(crate::assume::Fact::Positive, true)]);
        let cdir = if cdir.is_zero() {
            self.one()
        } else {
            cdir.clone()
        };
        let z = self.subs1(&arg0, x, &self.mul_r(vec![cdir.clone(), t.clone()])?)?;
        let (mut c, ex) = match self.asymptotic_leadterm(&z, &t, logx, &self.one()) {
            Ok(r) => r,
            Err(e) if exc(&e) == Exc::Value => {
                let a = self.asymptotic_lterm(&arg0, x, logx, &cdir)?;
                if a.is_one() {
                    // The logarithm is as small as the rest, and not 0.
                    let rest = self.sub_r(&arg0, &self.one())?;
                    return self.asymptotic_lterm(&rest, x, logx, &cdir);
                }
                return self.log_(&a);
            }
            Err(e) if exc(&e) == Exc::NotImpl && cdir.is_one() => {
                // Even without an ordering of the exponents, a positive
                // sum of powers lies between c_min*t^m and c_sum*t^m for
                // 0 < t <= 1, where m is their minimum. Its logarithm
                // differs from m*log(t) by a bounded term.
                let Node::Add(terms) = arg.node() else {
                    return Err(e);
                };
                let mut powers = Vec::with_capacity(terms.len());
                for term in terms.iter() {
                    let (coef, power) =
                        self.as_independent(term, std::slice::from_ref(x), Some(false));
                    if positive(&coef) != Some(true) || finite(&coef) != Some(true) {
                        return Err(e);
                    }
                    if power.is_one() {
                        powers.push(self.zero());
                    } else {
                        let (base, exp) = self.as_base_exp_strict(&power);
                        if base != *x || has(&exp, x) || facts(&exp).real() != Some(true) {
                            return Err(e);
                        }
                        powers.push(exp);
                    }
                }
                let min = self.func_r(Func::Min, powers)?;
                if negative(&min) != Some(true) && positive(&min) != Some(true) {
                    return Err(e);
                }
                let log = match logx {
                    Some(l) => l.clone(),
                    None => self.log_(x)?,
                };
                return self.mul_r(vec![min, log]);
            }
            Err(e) => return Err(e),
        };
        if has(&c, &t) {
            c = self.subs1(&c, &t, &self.div_r(x, &cdir)?)?;
            if !ex.is_zero() {
                return Err(pole(format!(
                    "Cannot expand log({}) around 0",
                    Excerpt(arg)
                )));
            }
            return self.log_(&c);
        }
        if c.is_one() && ex.is_zero() {
            return self.asymptotic_lterm(&self.sub_r(&arg0, &self.one())?, x, logx, &self.zero());
        }
        let mut res = self.sub_r(
            &self.log_(&c)?,
            &self.mul_r(vec![ex.clone(), self.log_(&cdir)?])?,
        )?;
        let lx = match logx {
            Some(l) => l.clone(),
            None => self.log_(x)?,
        };
        res = self.add_r(vec![res, self.mul_r(vec![ex, lx])?])?;
        if branch_side::is_negative(self, &c) && self.im_(&z) != self.zero() {
            res = self.add_r(vec![res, self.log_branch_term(&z, &t)?])?;
        }
        Ok(res)
    }
    fn log_form_leading_term(
        &self,
        e: &Expr,
        x: &Expr,
        logx: Logx,
        cdir: &Expr,
        expand: bool,
    ) -> Result<Expr> {
        let r = self.rewrite(e, crate::rewrite::Target::Log)?;
        let r = self.asymptotic_eval_as_leading_term(&r, x, logx, cdir)?;
        Ok(if expand { self.expand_(&r) } else { r })
    }
    fn log_branch_term(&self, z: &Expr, t: &Expr) -> Result<Expr> {
        match branch_side::side(self, z, t, &self.one()) {
            Some(-1) => {
                let pi = self.special(Special::Pi);
                return self.mul_r(vec![self.int(-2), self.imaginary_unit(), pi]);
            }
            Some(_) => return Ok(self.zero()),
            None => {}
        }
        let terms = self.lseries_first(z, t, 6)?;
        let mut pick = None;
        for (i, term) in terms.iter().enumerate() {
            if facts(term).real() != Some(true) || i == 5 {
                pick = Some((i, term.clone()));
                break;
            }
        }
        let (i, term) = match pick {
            Some(p) => p,
            None => match terms.last() {
                Some(l) => (terms.len() - 1, l.clone()),
                None => {
                    return Err(not_impl("local variable 'i' referenced before assignment"));
                }
            },
        };
        if i >= 5 {
            return Ok(self.zero());
        }
        let (coeff, _) = self.asymptotic_as_coeff_exponent(&term, t)?;
        // Multiplied out: `(1 - I)**2` has no real part.
        let below = self.expand_r(&self.neg_(&self.im_(&self.expand_r(&coeff)?)))?;
        let h = self.func_r(Func::Heaviside, vec![below, self.zero()])?;
        let pi = self.special(Special::Pi);
        self.mul_r(vec![self.int(-2), self.imaginary_unit(), pi, h])
    }
}
