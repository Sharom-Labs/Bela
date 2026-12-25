use super::*;

impl Context {
    /// `Pow._eval_power`: `(b**e)**expt`.
    pub(super) fn pow_power(&self, p: &Expr, expt: &Expr) -> Option<Expr> {
        let (mut b, e) = self.as_base_exp(p);
        if is_special(&b, Special::NaN) {
            return Some(self.pow_(&self.pow_(&b, &e), expt));
        }
        let fe = facts(&e);
        let mut s: Option<Expr> = None;
        if facts(expt).integer() == Some(true) {
            s = Some(self.one());
        } else if is_polar(&b) == Some(true) {
            // e.g. exp_polar, besselj, var('p', polar=True)...
            s = Some(self.one());
        } else if fe.extended_real() == Some(true) {
            let half = is_half(expt);
            if e.as_number().is_some_and(Number::is_minus_one) {
                if half {
                    let bn = facts(&b).negative();
                    if bn == Some(true) {
                        let a = self.pow_(&self.int(-1), expt);
                        let nb = self.neg_(&b);
                        let r = self.pow_(&nb, &self.mul_(vec![e.clone(), expt.clone()]));
                        return Some(self.mul_(vec![a, r]));
                    } else if bn == Some(false) {
                        return Some(self.pow_(&b, &self.neg_(expt)));
                    }
                    if crate::build::expr_series_support::has_illegal(&b) {
                        // The phase of a held nonfinite expression need not
                        // be available; do not force a numerical floor.
                        return None;
                    }
                }
            } else if fe.even() == Some(true) {
                if facts(&b).extended_real() == Some(true) {
                    b = self.func_(Func::Abs, vec![b]);
                }
                if facts(&b).imaginary() == Some(true) {
                    // abs(im(b))*I
                    let a = self.func_(Func::Abs, vec![self.im_(&b)]);
                    b = self.mul_(vec![a, self.imaginary_unit()]);
                }
            }
            let fb = facts(&b);
            // These are SymPy relational decisions, not binary64 estimates:
            // special functions and constants near the boundary need evalf's
            // precision/error protocol too.
            let abs_e = self.func_(Func::Abs, vec![e.clone()]);
            if self.is_lt(&abs_e, &self.one()) == Some(true) || e.is_one() {
                s = Some(self.one());
            } else if fb.extended_nonnegative() == Some(true) {
                s = Some(self.one());
            } else if re_nonnegative(self, &b) == Some(true)
                && self.is_lt(&abs_e, &self.int(2)) == Some(true)
            {
                s = Some(self.one());
            } else if half {
                // Keep the actual branch-correction expression. An f64
                // argument estimate can neither resolve symbolic arguments
                // nor preserve the numeric exceptions raised by floor.
                let arg_b = self.func_(Func::Arg, vec![b.clone()]);
                let two_pi = self.mul_(vec![self.int(2), self.special(Special::Pi)]);
                let quotient = self.div_(&self.mul_(vec![e.clone(), arg_b]), &two_pi);
                let floor_arg = self.sub_(&self.rat(1.into(), 2.into()), &quotient);
                let k = self.func_(Func::Floor, vec![floor_arg]);
                let phase = self.mul_(vec![two_pi, self.imaginary_unit(), expt.clone(), k]);
                let correction = self.func_(Func::Exp, vec![phase]);
                if facts(&correction).extended_real() == Some(true) {
                    let sign = self.func_(Func::Sign, vec![correction.clone()]);
                    if self.is_eq(&sign, &correction) == Some(true) {
                        s = Some(sign);
                    }
                }
            }
        }
        if s.is_none() && fe.extended_real() == Some(false) {
            // Keep the symbolic branch correction: im(e*log(b)) may be
            // constant even when e itself contains real symbols.
            let log_b = self.func_(Func::Log, vec![b.clone()]);
            let imaginary = self.im_(&self.mul_(vec![e.clone(), log_b]));
            let two_pi = self.mul_(vec![self.int(2), self.special(Special::Pi)]);
            // im(e*log(b))/2/S.Pi, in SymPy's order (the floor of an
            // imprecise value depends on the form).
            let quotient = self.div_(
                &self.div_(&imaginary, &self.int(2)),
                &self.special(Special::Pi),
            );
            let floor_arg = self.sub_(&self.rat(1.into(), 2.into()), &quotient);
            let k = self.func_(Func::Floor, vec![floor_arg]);
            let phase = self.mul_(vec![two_pi, self.imaginary_unit(), expt.clone(), k]);
            let correction = self.func_(Func::Exp, vec![phase]);
            if facts(&correction).extended_real() == Some(true) {
                let sign = self.func_(Func::Sign, vec![correction.clone()]);
                if self.is_eq(&sign, &correction) == Some(true) {
                    s = Some(sign);
                }
            }
        }
        let s = s?;
        let p = self.pow_(&b, &self.mul_(vec![e, expt.clone()]));
        Some(self.mul_(vec![s, p]))
    }
}
