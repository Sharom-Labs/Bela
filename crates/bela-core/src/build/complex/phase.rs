use super::*;

impl Context {
    /// `arg.eval`.
    pub(crate) fn eval_arg(&self, a0: &Expr) -> Option<Expr> {
        let mut a = a0.clone();
        for i in 0..3 {
            if let Node::Func(Func::Arg, inner) = a.node() {
                let next = inner[0].clone();
                a = next;
                if i == 2 {
                    return Some(self.nan());
                }
            } else {
                if i == 2 && facts(&a).extended_real() == Some(true) {
                    return Some(self.nan());
                }
                break;
            }
        }
        let arg = a0;
        if let Node::Func(Func::ExpPolar, _) = arg.node() {
            // periodic_argument(arg, oo)
            let oo = self.special(Special::Infinity);
            return Some(self.func_(Func::PeriodicArgument, vec![arg.clone(), oo]));
        }
        if let Node::Func(Func::Exp, x) = arg.node() {
            let i_ = self.im_(&x[0]);
            if crate::build::is_comparable(&i_) {
                // `i_ %= 2*pi; if i_ > pi: i_ -= 2*pi`. Mod and the
                // comparison are exact, so the branch is right however
                // large the angle is or however close it is to the cut.
                let pi = self.special(Special::Pi);
                let two_pi = self.mul_(vec![self.int(2), pi.clone()]);
                let mut r = self.mod_(&i_, &two_pi);
                let above = self.relational(crate::expr::Compound::StrictGreaterThan, &r, &pi);
                if matches!(above, Ok(t) if t == self.boolean(true)) {
                    r = self.sub_(&r, &two_pi);
                }
                return Some(r);
            }
        }
        let arg_ = if matches!(
            arg.node(),
            Node::Number(_) | Node::Symbol(_) | Node::Special(_)
        ) {
            arg.clone()
        } else {
            if !super::super::logic::is_expr(arg) {
                super::super::defer_error(crate::Error::Attribute(format!(
                    "'{}' object has no attribute 'as_coeff_Mul'",
                    crate::order::class_name(arg)
                )));
                return None;
            }
            let ft = self.factor_terms(arg, false, false, true);
            let (c, rest) = self.as_coeff_mul(&ft);
            let rest = if let Node::Mul(_) = rest.node() {
                let fs = sympy_args(&rest)
                    .into_iter()
                    .map(|t| {
                        let s = self.f1(Func::Sign, &t);
                        if s.is_one() || s.as_number().is_some_and(Number::is_minus_one) {
                            s
                        } else {
                            t
                        }
                    })
                    .collect();
                self.mul_(fs)
            } else {
                rest
            };
            let sc = self.f1(Func::Sign, &c.expr(self));
            self.mul_(vec![sc, rest])
        };
        let (x, y) = self.as_real_imag_full(&arg_, true);
        let rv = self.func_(Func::Atan2, vec![y, x]);
        if !rv.is_zero()
            && !is_special(&rv, Special::Pi)
            && let Some(angle) = self.angle_on_real_axis(arg)
        {
            return Some(angle);
        }
        if crate::assume::is_number_deep(&rv) {
            return Some(rv);
        }
        if arg_ != *arg {
            return Some(self.intern(Node::Func(Func::Arg, Box::new([arg_]))));
        }
        None
    }

    /// The argument, 0 or pi, of a number proved real though its parts are
    /// not known to be: they are written with the parts of roots, say. (Of
    /// one proved zero, it is `arg(0)`.)
    fn angle_on_real_axis(&self, e: &Expr) -> Option<Expr> {
        if e.args().is_empty() || !crate::assume::is_number(e) || facts(e).extended_real().is_some()
        {
            return None;
        }
        let near = crate::numeric::complex_value(e)?;
        let zero = |e: &Expr| crate::ext::certified_sign::algebraic_zero(e) == Ok(Some(true));
        if near.norm() < 1e-9 && zero(e) {
            return Some(self.nan());
        }
        if near.im.abs() > 1e-9 * near.re.abs() {
            return None;
        }
        let part = |f: Func| self.intern(Node::Func(f, Box::new([e.clone()])));
        if !zero(&part(Func::Im)) {
            return None;
        }
        let options = crate::build::evalf::EvalfOptions::default();
        let value = self.evalf(&part(Func::Re), 15, &options).ok()?;
        match value.as_number()? {
            Number::Float(f) if f.prec() > 1 && !f.is_zero() => {}
            _ => return None,
        }
        Some(if value.as_number()?.is_negative() {
            self.special(Special::Pi)
        } else {
            self.zero()
        })
    }

    /// `sign.eval`.
    pub(crate) fn eval_sign(&self, arg: &Expr) -> Option<Expr> {
        let i = self.imaginary_unit();
        if let Node::Mul(_) = arg.node() {
            let (c, rest) = self.as_coeff_mul_rational(arg);
            let args = self.make_mul_args(&rest);
            let mut unk = Vec::new();
            let mut s = self.f1(Func::Sign, &c.expr(self));
            for a in &args {
                let fa = facts(a);
                if fa.extended_negative() == Some(true) {
                    s = self.neg_(&s);
                } else if fa.extended_positive() == Some(true) {
                } else if fa.imaginary() == Some(true) {
                    let ai = self.im_(a);
                    if ai.is_constant() && crate::numeric::complex_value(&ai).is_some() {
                        s = self.mul_(vec![s, i.clone()]);
                        if facts(&ai).extended_negative() == Some(true) {
                            s = self.neg_(&s);
                        }
                    } else {
                        unk.push(a.clone());
                    }
                } else {
                    unk.push(a.clone());
                }
            }
            if c.is_one() && unk.len() == args.len() {
                return None;
            }
            let inner = self.f1(Func::Sign, &self.raw_mul(unk));
            return Some(self.mul_(vec![s, inner]));
        }
        if is_special(arg, Special::NaN) {
            return Some(self.nan());
        }
        let f = facts(arg);
        if f.zero() == Some(true) {
            return Some(self.zero());
        }
        if f.extended_positive() == Some(true) {
            return Some(self.one());
        }
        if f.extended_negative() == Some(true) {
            return Some(self.int(-1));
        }
        if let Node::Func(Func::Sign, _) = arg.node() {
            return Some(arg.clone());
        }
        if f.imaginary() == Some(true) {
            if let Node::Pow([_, x]) = arg.node() {
                if matches!(x.as_number(), Some(Number::Rational(r)) if r.numer().is_one() && r.denom() == &Integer::Small(2))
                {
                    return Some(i);
                }
            }
            let arg2 = self.mul_(vec![self.neg_(&i), arg.clone()]);
            let f2 = facts(&arg2);
            if f2.extended_positive() == Some(true) {
                return Some(i);
            }
            if f2.extended_negative() == Some(true) {
                return Some(self.neg_(&i));
            }
        }
        None
    }
}
