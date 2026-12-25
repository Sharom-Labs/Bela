use super::*;

impl Context {
    pub(super) fn eval_abs(&self, arg: &Expr) -> Option<Expr> {
        let abs = |e: &Expr| self.func_(Func::Abs, vec![e.clone()]);
        let is_abs = |e: &Expr| matches!(e.node(), Node::Func(Func::Abs, _));
        if crate::matrix_node::is_explicit(arg) {
            let result = crate::matrix_node::map_zero_preserving(self, arg, &mut |entry| {
                self.func(Func::Abs, std::slice::from_ref(entry))
            });
            return match result {
                Ok(matrix) => Some(matrix),
                Err(error) => {
                    super::super::defer_error(error);
                    None
                }
            };
        }
        // `arg._eval_Abs()`
        match arg.node() {
            Node::Func(Func::Conjugate, a) => return Some(abs(&a[0])),
            // exp_polar._eval_Abs and polar_lift._eval_Abs
            Node::Func(Func::ExpPolar, a) => {
                return Some(self.func_(Func::Exp, vec![self.re_(&a[0])]));
            }
            Node::Func(Func::PolarLift, a) => return Some(abs(&a[0])),
            Node::Func(Func::Sign, a)
                if crate::assume::fuzzy_not(facts(&a[0]).zero()) == Some(true) =>
            {
                return Some(self.one());
            }
            _ => {}
        }
        if !super::super::logic::is_expr(arg) && !crate::matrix_node::is_matrix(arg) {
            let msg = format!(
                "Bad argument type for Abs(): {}",
                super::super::logic::non_expr_type_repr(arg)
            );
            raise_eval(crate::Error::Type(msg.clone()));
            super::super::defer_error(crate::Error::Type(msg));
            return None;
        }
        let arg = &self.signsimp(arg, false);
        let (n, d) = self.as_numer_denom(arg);
        if !is_number(&d) && is_number(&n) {
            return Some(self.div_(&abs(&n), &abs(&d)));
        }
        if let Node::Mul(_) = arg.node() {
            let mut known = Vec::new();
            let mut unk = Vec::new();
            for t in sympy_args(arg) {
                if let Node::Pow([b, e]) = t.node() {
                    let fe = facts(e);
                    if fe.integer() == Some(true) && fe.negative() == Some(true) {
                        let bnew = abs(b);
                        if is_abs(&bnew) {
                            unk.push(t);
                        } else {
                            known.push(self.pow_(&bnew, e));
                        }
                        continue;
                    }
                }
                let tnew = abs(&t);
                if is_abs(&tnew) {
                    unk.push(t);
                } else {
                    known.push(tnew);
                }
            }
            let known = self.mul_(known);
            let unk = if unk.is_empty() {
                self.one()
            } else {
                self.intern(Node::Func(Func::Abs, Box::new([self.mul_(unk)])))
            };
            return Some(self.mul_(vec![known, unk]));
        }
        if let Some(c) = Coeff::of(arg) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Zoo => return Some(self.special(Special::Infinity)),
                _ => {}
            }
        }
        if let Node::Pow(_) = arg.node() {
            let (base, exponent) = self.as_base_exp(arg);
            let fb = facts(&base);
            // At a zero base the power can become complex infinity after a
            // substitution. Keep the magnitude until the power is known.
            if fb.zero() == Some(true) {
                let power = self.pow_(&base, &exponent);
                return (power != *arg).then(|| abs(&power));
            }
            if fb.extended_real() == Some(true) {
                let fe = facts(&exponent);
                if fe.integer() == Some(true) {
                    if fe.even() == Some(true) {
                        return Some(arg.clone());
                    }
                    if base.as_number().is_some_and(Number::is_minus_one) {
                        return Some(self.one());
                    }
                    return Some(self.pow_(&abs(&base), &exponent));
                }
                if fb.extended_nonnegative() == Some(true) {
                    return Some(self.pow_(&base, &self.re_(&exponent)));
                }
                if fb.extended_negative() == Some(true) {
                    let p = self.pow_(&self.neg_(&base), &self.re_(&exponent));
                    let e = self.mul_(vec![self.neg_(&self.pi()), self.im_(&exponent)]);
                    return Some(self.mul_(vec![p, self.func_(Func::Exp, vec![e])]));
                }
                return None;
            } else if crate::build::expr_series_support::has_illegal(&base) {
                return None;
            } else if base.is_constant() && facts(&exponent).real() == Some(true) {
                // Only the modulus counts, not the angle, whose real form can
                // be far larger than the base.
                return Some(self.pow_(&abs(&base), &exponent));
            } else if base.is_constant() {
                // A complex base: exp(re(exponent*log(base))).
                let l = self.func_(Func::Log, vec![base.clone()]);
                let (a, b) = self.as_real_imag_full(&l, true);
                let z = self.add_(vec![a, self.mul_(vec![self.imaginary_unit(), b])]);
                let w = self.re_(&self.mul_(vec![exponent, z]));
                return Some(self.func_(Func::Exp, vec![w]));
            }
        }
        if let Node::Func(Func::Exp, a) = arg.node() {
            return Some(self.func_(Func::Exp, vec![self.re_(&a[0])]));
        }
        if let Node::Add(_) = arg.node() {
            let has_inf = crate::traverse::post_order(std::slice::from_ref(arg))
                .iter()
                .any(|n| {
                    is_special(n, Special::Infinity) || is_special(n, Special::NegativeInfinity)
                });
            if has_inf {
                if let Some((r, i)) = self.as_real_imag(arg, true, None) {
                    if facts(&r).infinite() == Some(true) || facts(&i).infinite() == Some(true) {
                        return Some(self.special(Special::Infinity));
                    }
                }
            }
        }
        let f = facts(arg);
        if f.zero() == Some(true) {
            return Some(self.zero());
        }
        if f.extended_nonnegative() == Some(true) {
            return Some(arg.clone());
        }
        if f.extended_nonpositive() == Some(true) {
            return Some(self.neg_(arg));
        }
        if f.imaginary() == Some(true) {
            let arg2 = self.mul_(vec![self.neg_(&self.imaginary_unit()), arg.clone()]);
            if facts(&arg2).extended_nonnegative() == Some(true) {
                return Some(arg2);
            }
        }
        if f.extended_real() == Some(true) {
            return None;
        }
        let conj = self.signsimp(&self.conjugate_(arg), false);
        let conj_atoms = |e: &Expr| -> Vec<Expr> {
            crate::traverse::post_order(std::slice::from_ref(e))
                .into_iter()
                .filter(|n| matches!(n.node(), Node::Func(Func::Conjugate, _)))
                .collect()
        };
        let arg_conj = conj_atoms(arg);
        let new_conj: Vec<Expr> = conj_atoms(&conj)
            .into_iter()
            .filter(|c| !arg_conj.contains(c))
            .collect();
        let has =
            |e: &Expr, x: &Expr| crate::traverse::post_order(std::slice::from_ref(e)).contains(x);
        if !new_conj.is_empty() && new_conj.iter().all(|c| has(arg, &c.args()[0])) {
            return None;
        }
        if conj != *arg && *arg != self.neg_(&conj) {
            // Compare arg with -conj, as the source does: negating a factored
            // conjugate can cancel its outer sign without distributing it.
            // Free symbols of unknown realness outside of Abs.
            let unk = symbols_outside_abs(arg);
            if unk.is_empty() || !unk.iter().all(|u| has(&conj, &self.conjugate_(u))) {
                let prod = self.expand_mul_deep(&self.mul_(vec![arg.clone(), conj]));
                return Some(self.pow_(&prod, &self.half()));
            }
        }
        None
    }
}
