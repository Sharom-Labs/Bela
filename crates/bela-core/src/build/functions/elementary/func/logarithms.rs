use super::*;

impl Context {
    pub fn eval_log(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                c if c.is_zero() => return Some(self.zoo()),
                c if c.is_one() => return Some(self.zero()),
                Coeff::Inf | Coeff::NegInf => return Some(self.special(Special::Infinity)),
                Coeff::NaN => return Some(self.nan()),
                Coeff::Num(Number::Rational(r)) if r.numer().is_one() => {
                    let l = self.func_(
                        Func::Log,
                        vec![self.number(Number::Integer(r.denom().clone()))],
                    );
                    return Some(self.neg_(&l));
                }
                // Exact real atoms already tell us their sign. Asking the
                // assumptions engine to infer it can visit Prime/Composite
                // as prerequisites and run BPSW on a huge positive integer.
                Coeff::Num(n @ (Number::Integer(_) | Number::Rational(_))) => {
                    return n.is_negative().then(|| self.log_negative(arg));
                }
                _ => {}
            }
        }
        if let Some(a) = super::super::exp::exp_arg(arg) {
            if facts(a).extended_real() == Some(true) {
                return Some(a.clone());
            }
            if is_number(a) {
                if let Some(r) = self.log_exp_number(a) {
                    return Some(r);
                }
            }
        } else if let Node::Func(Func::ExpPolar, a) = arg.node() {
            return Some(self.unpolarify_(&a[0]));
        }
        if is_number(arg) {
            if facts(arg).negative() == Some(true) {
                return Some(self.log_negative(arg));
            }
            if is_special(arg, Special::ComplexInfinity) {
                return Some(self.zoo());
            }
            if is_special(arg, Special::E) {
                return Some(self.one());
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        let ipi_half = |sign: i64| {
            self.mul_(vec![
                self.rat(Integer::Small(sign), Integer::Small(2)),
                self.pi(),
                self.imaginary_unit(),
            ])
        };
        let log = |e: Expr| self.func_(Func::Log, vec![e]);
        if !matches!(arg.node(), Node::Add(_)) {
            // log.eval calls Expr.as_coefficient here; Basic-only objects
            // (including Boolean atoms and relations) do not have that method.
            if !super::super::logic::is_expr(arg) {
                super::super::defer_error(crate::Error::Attribute(format!(
                    "'{}' object has no attribute 'as_coefficient'",
                    crate::order::class_name(arg)
                )));
                return None;
            }
            if let Some(coeff) = self.as_coefficient(arg, Special::ImaginaryUnit) {
                match Coeff::of(&coeff) {
                    Some(Coeff::Inf | Coeff::NegInf) => {
                        return Some(self.special(Special::Infinity));
                    }
                    Some(Coeff::Num(n)) if n.is_exact() => {
                        return Some(if !n.is_negative() {
                            self.add_(vec![ipi_half(1), log(coeff)])
                        } else {
                            self.add_(vec![ipi_half(-1), log(self.neg_(&coeff))])
                        });
                    }
                    _ => {}
                }
            }
        }
        if is_number(arg) && facts(arg).algebraic() == Some(true) {
            let i = self.imaginary_unit();
            let (mut coeff, mut arg_) = self.independent_mul(arg, &i);
            if facts(&coeff).negative() == Some(true) {
                coeff = self.neg_(&coeff);
                arg_ = self.neg_(&arg_);
            }
            let arg_ = self.expand_mul_shallow(&arg_);
            let (r_, i_) = self.independent_add(&arg_, &i);
            let i_ = self.as_coefficient(&i_, Special::ImaginaryUnit);
            let real = |e: &Expr| facts(e).real() == Some(true);
            if let Some(i_) = i_.filter(|v| !v.is_zero()) {
                if real(&coeff) && real(&i_) && real(&r_) {
                    if facts(&r_).zero() == Some(true) {
                        let fi = facts(&i_);
                        if fi.positive() == Some(true) {
                            return Some(
                                self.add_(vec![ipi_half(1), log(self.mul_(vec![coeff, i_]))]),
                            );
                        } else if fi.negative() == Some(true) {
                            let m = self.mul_(vec![coeff, self.neg_(&i_)]);
                            return Some(self.add_(vec![ipi_half(-1), log(m)]));
                        }
                    } else {
                        // t = (i_/r_).cancel(); t1 = (-t).cancel()
                        let polys = crate::ext::polys::polys();
                        let cancel = |e: Expr| polys.cancel(self, &e, &[]).unwrap_or(e);
                        let t = cancel(self.div_(&i_, &r_));
                        let t1 = cancel(self.neg_(&t));
                        let table = self.log_atan_table();
                        // ratsimp(coeff * Abs(arg_))
                        let modulus = || {
                            let a = self.func_(Func::Abs, vec![arg_.clone()]);
                            let m = self.mul_(vec![coeff.clone(), a]);
                            polys.ratsimp(self, &m).unwrap_or(m)
                        };
                        let r_pos = facts(&r_).positive() == Some(true);
                        let im_part = |v: Expr| self.mul_(vec![self.imaginary_unit(), v]);
                        if let Some(v) = Self::lookup(&table, &t) {
                            let ang = if r_pos { v } else { self.sub_(&v, &self.pi()) };
                            return Some(self.add_(vec![log(modulus()), im_part(ang)]));
                        } else if let Some(v) = Self::lookup(&table, &t1) {
                            let ang = if r_pos {
                                self.neg_(&v)
                            } else {
                                self.sub_(&self.pi(), &v)
                            };
                            return Some(self.add_(vec![log(modulus()), im_part(ang)]));
                        }
                    }
                }
            }
        }
        None
    }

    fn log_negative(&self, arg: &Expr) -> Expr {
        let l = self.func_(Func::Log, vec![self.neg_(arg)]);
        let ipi = self.mul_(vec![self.pi(), self.imaginary_unit()]);
        self.add_(vec![ipi, l])
    }

    /// `e.as_independent(x, as_Add=False)`.
    fn independent_mul(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        let has = |t: &Expr| crate::traverse::post_order(std::slice::from_ref(t)).contains(x);
        if !matches!(e.node(), Node::Mul(_)) {
            return if has(e) {
                (self.one(), e.clone())
            } else {
                (e.clone(), self.one())
            };
        }
        let (dep, indep): (Vec<Expr>, Vec<Expr>) = sympy_args(e).into_iter().partition(|t| has(t));
        (self.mul_(indep), self.unevaluated_mul(dep))
    }

    /// `e.as_independent(x, as_Add=True)`.
    fn independent_add(&self, e: &Expr, x: &Expr) -> (Expr, Expr) {
        let has = |t: &Expr| crate::traverse::post_order(std::slice::from_ref(t)).contains(x);
        if !matches!(e.node(), Node::Add(_)) {
            return if has(e) {
                (self.zero(), e.clone())
            } else {
                (e.clone(), self.zero())
            };
        }
        let (dep, indep): (Vec<Expr>, Vec<Expr>) = sympy_args(e).into_iter().partition(|t| has(t));
        (self.add_(indep), self.unevaluated_add(dep))
    }

    /// `expand_mul(e, deep=False)`: distribute a product over its sums.
    pub(super) fn expand_mul_shallow(&self, e: &Expr) -> Expr {
        let Node::Mul(_) = e.node() else {
            return e.clone();
        };
        let mut terms = vec![self.one()];
        for f in sympy_args(e) {
            let parts = match f.node() {
                Node::Add(_) => sympy_args(&f),
                _ => vec![f.clone()],
            };
            terms = terms
                .iter()
                .flat_map(|t| parts.iter().map(move |p| (t.clone(), p.clone())))
                .map(|(t, p)| self.mul_(vec![t, p]))
                .collect();
        }
        self.add_(terms)
    }

    /// `_log_atan_table()`.
    fn log_atan_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let mul = |a: &Expr, b: &Expr| self.mul_(vec![a.clone(), b.clone()]);
        let (s2, s3, s5, s10) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)), sqrt(&i(10)));
        let two_s5 = mul(&i(2), &s5);
        vec![
            (s3.clone(), self.pi_frac(1, 3)),
            (i(1), self.pi_frac(1, 4)),
            (sqrt(&sub(&i(5), &two_s5)), self.pi_frac(1, 5)),
            (
                div(&mul(&s2, &sqrt(&sub(&i(5), &s5))), &add(&i(1), &s5)),
                self.pi_frac(1, 5),
            ),
            (sqrt(&add(&i(5), &two_s5)), self.pi_frac(2, 5)),
            (
                div(&mul(&s2, &sqrt(&add(&s5, &i(5)))), &add(&i(-1), &s5)),
                self.pi_frac(2, 5),
            ),
            (div(&s3, &i(3)), self.pi_frac(1, 6)),
            (sub(&s2, &i(1)), self.pi_frac(1, 8)),
            (
                div(&sqrt(&sub(&i(2), &s2)), &sqrt(&add(&s2, &i(2)))),
                self.pi_frac(1, 8),
            ),
            (add(&s2, &i(1)), self.pi_frac(3, 8)),
            (
                div(&sqrt(&add(&s2, &i(2))), &sqrt(&sub(&i(2), &s2))),
                self.pi_frac(3, 8),
            ),
            (sqrt(&sub(&i(1), &div(&two_s5, &i(5)))), self.pi_frac(1, 10)),
            (
                div(
                    &add(&self.neg_(&s2), &s10),
                    &mul(&i(2), &sqrt(&add(&s5, &i(5)))),
                ),
                self.pi_frac(1, 10),
            ),
            (sqrt(&add(&i(1), &div(&two_s5, &i(5)))), self.pi_frac(3, 10)),
            (
                div(&add(&s2, &s10), &mul(&i(2), &sqrt(&sub(&i(5), &s5)))),
                self.pi_frac(3, 10),
            ),
            (sub(&i(2), &s3), self.pi_frac(1, 12)),
            (
                div(&add(&i(-1), &s3), &add(&i(1), &s3)),
                self.pi_frac(1, 12),
            ),
            (add(&i(2), &s3), self.pi_frac(5, 12)),
            (
                div(&add(&i(1), &s3), &add(&i(-1), &s3)),
                self.pi_frac(5, 12),
            ),
        ]
    }
}
