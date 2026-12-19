use super::*;

impl Context {
    /// `acosh._acosh_table()`.
    fn acosh_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let r = |p, q| self.rat(Integer::Small(p), Integer::Small(q));
        let neg = |e: &Expr| self.neg_(e);
        let (s2, s3, s5) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)));
        let im = self.imaginary_unit();
        let one_s2 = self.add_(vec![i(1), s2.clone()]);
        let a = self.div_(&s2, &i(2));
        let b = self.div_(&i(1), &s2);
        let c = self.div_(&s3, &i(2));
        let d = self.div_(&self.sub_(&s3, &i(1)), &sqrt(&i(8)));
        let e = self.div_(&sqrt(&self.add_(vec![i(2), s2.clone()])), &i(2));
        let f = self.div_(&sqrt(&self.sub_(&i(2), &s2)), &i(2));
        let g = self.div_(
            &self.add_(vec![i(1), s3.clone()]),
            &self.mul_(vec![i(2), s2.clone()]),
        );
        let h = self.div_(&self.add_(vec![s5.clone(), i(1)]), &i(4));
        vec![
            (
                im.clone(),
                self.func_(Func::Log, vec![self.mul_(vec![im.clone(), one_s2.clone()])]),
            ),
            (
                neg(&im),
                self.func_(Func::Log, vec![self.mul_(vec![neg(&im), one_s2])]),
            ),
            (r(1, 2), self.pi_frac(1, 3)),
            (r(-1, 2), self.pi_frac(2, 3)),
            (a.clone(), self.pi_frac(1, 4)),
            (neg(&a), self.pi_frac(3, 4)),
            (b.clone(), self.pi_frac(1, 4)),
            (neg(&b), self.pi_frac(3, 4)),
            (c.clone(), self.pi_frac(1, 6)),
            (neg(&c), self.pi_frac(5, 6)),
            (d.clone(), self.pi_frac(5, 12)),
            // SymPy writes -(sqrt(3) - 1)/sqrt(2**3): the numerator is
            // negated before the division, which is a different product.
            (
                self.div_(&neg(&self.sub_(&s3, &i(1))), &sqrt(&i(8))),
                self.pi_frac(7, 12),
            ),
            (e.clone(), self.pi_frac(1, 8)),
            (neg(&e), self.pi_frac(7, 8)),
            (f.clone(), self.pi_frac(3, 8)),
            (neg(&f), self.pi_frac(5, 8)),
            (g.clone(), self.pi_frac(1, 12)),
            (
                self.div_(
                    &neg(&self.add_(vec![i(1), s3.clone()])),
                    &self.mul_(vec![i(2), s2.clone()]),
                ),
                self.pi_frac(11, 12),
            ),
            (h.clone(), self.pi_frac(1, 5)),
            (neg(&h), self.pi_frac(4, 5)),
        ]
    }

    pub(super) fn eval_acoth(&self, arg: &Expr) -> Option<Expr> {
        let ipi_half = || self.mul_(vec![self.pi(), self.imaginary_unit(), self.half()]);
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                Coeff::Inf | Coeff::NegInf => Some(self.zero()),
                c if c.is_zero() => Some(ipi_half()),
                c if c.is_one() => Some(self.special(Special::Infinity)),
                c if c.is_minus_one() => Some(self.special(Special::NegativeInfinity)),
                c if c.is_negative() => Some(self.reflect(Func::Acoth, arg, true)),
                _ => None,
            };
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zero());
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            // acoth(I*z) = -I*acot(z) excludes z=0. Preserve the original
            // function there rather than introducing the new zero-substitution
            // regression in upstream #30590 for acoth(-I*z).
            if facts(&i).zero() == Some(false) {
                let a = self.func_(Func::Acot, vec![i]);
                return Some(self.mul_(vec![self.neg_(&self.imaginary_unit()), a]));
            }
        }
        if facts(arg).nonzero() == Some(true) && self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Acoth, arg, true));
        }
        if facts(arg).zero() == Some(true) {
            return Some(ipi_half());
        }
        None
    }

    pub(super) fn eval_asinh(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                Coeff::Inf => Some(self.special(Special::Infinity)),
                Coeff::NegInf => Some(self.special(Special::NegativeInfinity)),
                c if c.is_zero() => Some(self.zero()),
                c if c.is_one() => {
                    let s2 = self.pow_(&self.int(2), &self.half());
                    Some(self.func_(Func::Log, vec![self.add_(vec![s2, self.one()])]))
                }
                c if c.is_minus_one() => {
                    let s2 = self.pow_(&self.int(2), &self.half());
                    Some(self.func_(Func::Log, vec![self.sub_(&s2, &self.one())]))
                }
                c if c.is_negative() => Some(self.reflect(Func::Asinh, arg, true)),
                _ => None,
            };
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zoo());
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let a = self.func_(Func::Asin, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), a]));
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Asinh, arg, true));
        }
        if let Node::Func(Func::Sinh, a) = arg.node() {
            let z = &a[0];
            if is_number(z) && facts(z).real() == Some(true) {
                return Some(z.clone());
            }
            if is_number(z) {
                let (_, i) = self.match_real_imag(z)?;
                // f = floor((i + pi/2)/pi), m = z - I*pi*f
                let q = self.div_(&self.add_(vec![i, self.pi_frac(1, 2)]), &self.pi());
                let f = self.floor_real(&q)?;
                let m = self.sub_(
                    z,
                    &self.mul_(vec![
                        self.imaginary_unit(),
                        self.pi(),
                        self.number(Number::Integer(f.clone())),
                    ]),
                );
                return Some(if f.is_even() { m } else { self.neg_(&m) });
            }
        }
        None
    }

    pub(super) fn eval_acosh(&self, arg: &Expr) -> Option<Expr> {
        let ipi = || self.mul_(vec![self.pi(), self.imaginary_unit()]);
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf | Coeff::NegInf => return Some(self.special(Special::Infinity)),
                c if c.is_zero() => return Some(self.mul_(vec![ipi(), self.half()])),
                c if c.is_one() => return Some(self.zero()),
                c if c.is_minus_one() => return Some(ipi()),
                _ => {}
            }
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup(&self.acosh_table(), arg) {
                if facts(arg).extended_real() == Some(true) {
                    return Some(self.mul_(vec![v, self.imaginary_unit()]));
                }
                return Some(v);
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zoo());
        }
        let ioo = self.mul_(vec![self.imaginary_unit(), self.special(Special::Infinity)]);
        if *arg == ioo || *arg == self.neg_(&ioo) {
            let h = self.mul_(vec![ipi(), self.half()]);
            let h = if *arg == ioo { h } else { self.neg_(&h) };
            return Some(self.add_(vec![self.special(Special::Infinity), h]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.mul_(vec![ipi(), self.half()]));
        }
        if let Node::Func(Func::Cosh, a) = arg.node() {
            let z = &a[0];
            if is_number(z) && facts(z).real() == Some(true) {
                return Some(self.func_(Func::Abs, vec![z.clone()]));
            }
            if is_number(z) {
                let (r, i) = self.match_real_imag(z)?;
                let f = self.floor_real(&self.div_(&i, &self.pi()))?;
                let ipi = self.mul_(vec![self.imaginary_unit(), self.pi()]);
                let mut m = self.sub_(
                    z,
                    &self.mul_(vec![ipi.clone(), self.number(Number::Integer(f.clone()))]),
                );
                let fr = facts(&r);
                if f.is_even() {
                    if fr.nonnegative() == Some(true) {
                        return Some(m);
                    } else if fr.negative() == Some(true) {
                        return Some(self.neg_(&m));
                    }
                } else {
                    m = self.sub_(&m, &ipi);
                    if fr.nonpositive() == Some(true) {
                        return Some(self.neg_(&m));
                    } else if fr.positive() == Some(true) {
                        return Some(m);
                    }
                }
            }
        }
        None
    }

    pub(super) fn eval_atanh(&self, arg: &Expr) -> Option<Expr> {
        if is_special(arg, Special::ComplexInfinity) {
            let b = self.half_pi_bounds()?;
            return Some(self.mul_(vec![self.imaginary_unit(), b]));
        }
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            return match c {
                Coeff::NaN => Some(self.nan()),
                c if c.is_zero() => Some(self.zero()),
                c if c.is_one() => Some(self.special(Special::Infinity)),
                c if c.is_minus_one() => Some(self.special(Special::NegativeInfinity)),
                Coeff::Inf => {
                    let a = self.func_(Func::Atan, vec![arg.clone()]);
                    Some(self.mul_(vec![self.neg_(&self.imaginary_unit()), a]))
                }
                Coeff::NegInf => {
                    let a = self.func_(Func::Atan, vec![self.neg_(arg)]);
                    Some(self.mul_(vec![self.imaginary_unit(), a]))
                }
                c if c.is_negative() => Some(self.reflect(Func::Atanh, arg, true)),
                _ => None,
            };
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let a = self.func_(Func::Atan, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), a]));
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Atanh, arg, true));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        if let Node::Func(Func::Tanh, a) = arg.node() {
            let z = &a[0];
            // tanh is a bijection from the finite reals to (-1, 1).
            // This inverse identity does not require a numerical argument.
            if facts(z).real() == Some(true) {
                return Some(z.clone());
            }
            if is_number(z) {
                let (_, i) = self.match_real_imag(z)?;
                // f = floor(2*i/pi), m = z - I*f*pi/2
                let q = self.div_(&self.mul_(vec![self.int(2), i]), &self.pi());
                let f = self.floor_real(&q)?;
                let m = self.sub_(
                    z,
                    &self.mul_(vec![
                        self.imaginary_unit(),
                        self.number(Number::Integer(f.clone())),
                        self.pi_frac(1, 2),
                    ]),
                );
                return Some(if f.is_even() {
                    m
                } else {
                    self.sub_(
                        &m,
                        &self.mul_(vec![self.imaginary_unit(), self.pi_frac(1, 2)]),
                    )
                });
            }
        }
        None
    }

    /// `_asech_table()`.
    fn asech_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let (s2, s3, s5, s6) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)), sqrt(&i(6)));
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let neg = |a: &Expr| self.neg_(a);
        let im = self.imaginary_unit();
        let pi_i_2 = div(&self.mul_(vec![self.pi(), im.clone()]), &i(2));
        let log_1_s2 = self.func_(Func::Log, vec![add(&i(1), &s2)]);
        let two_s5 = div(&i(2), &s5);
        let a = sqrt(&sub(&i(2), &two_s5));
        let b = div(&i(2), &sqrt(&add(&i(2), &s2)));
        let b_neg = div(&i(-2), &sqrt(&add(&i(2), &s2)));
        let c = div(&i(2), &s3);
        let c_neg = div(&i(-2), &s3);
        let d = sqrt(&add(&i(2), &two_s5));
        let e = sqrt(&self.mul_(vec![i(2), add(&i(2), &s2)]));
        vec![
            (im.clone(), add(&neg(&pi_i_2), &log_1_s2)),
            (neg(&im), add(&pi_i_2, &log_1_s2)),
            (sub(&s6, &s2), self.pi_frac(1, 12)),
            (sub(&s2, &s6), self.pi_frac(11, 12)),
            (a.clone(), self.pi_frac(1, 10)),
            (neg(&a), self.pi_frac(9, 10)),
            (b, self.pi_frac(1, 8)),
            (b_neg, self.pi_frac(7, 8)),
            (c, self.pi_frac(1, 6)),
            (c_neg, self.pi_frac(5, 6)),
            (sub(&s5, &i(1)), self.pi_frac(1, 5)),
            (sub(&i(1), &s5), self.pi_frac(4, 5)),
            (s2.clone(), self.pi_frac(1, 4)),
            (neg(&s2), self.pi_frac(3, 4)),
            (d.clone(), self.pi_frac(3, 10)),
            (neg(&d), self.pi_frac(7, 10)),
            (i(2), self.pi_frac(1, 3)),
            (i(-2), self.pi_frac(2, 3)),
            (e.clone(), self.pi_frac(3, 8)),
            (neg(&e), self.pi_frac(5, 8)),
            (add(&i(1), &s5), self.pi_frac(2, 5)),
            (sub(&i(-1), &s5), self.pi_frac(3, 5)),
            (add(&s6, &s2), self.pi_frac(5, 12)),
            (sub(&neg(&s6), &s2), self.pi_frac(7, 12)),
            (
                self.mul_(vec![im.clone(), self.special(Special::Infinity)]),
                neg(&pi_i_2),
            ),
            (
                self.mul_(vec![im.clone(), self.special(Special::NegativeInfinity)]),
                pi_i_2.clone(),
            ),
        ]
    }

    /// `_acsch_table()`.
    fn acsch_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let (s2, s3, s5, s6) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)), sqrt(&i(6)));
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let im = self.imaginary_unit();
        let imul = |a: &Expr| self.mul_(vec![im.clone(), a.clone()]);
        let two_i = imul(&i(2));
        let two_s5 = div(&i(2), &s5);
        let phi = div(&add(&i(1), &s5), &i(2));
        let log_phi = self.func_(Func::Log, vec![phi]);
        vec![
            (im.clone(), self.pi_frac(-1, 2)),
            (imul(&add(&s2, &s6)), self.pi_frac(-1, 12)),
            (imul(&add(&i(1), &s5)), self.pi_frac(-1, 10)),
            (div(&two_i, &sqrt(&sub(&i(2), &s2))), self.pi_frac(-1, 8)),
            (two_i.clone(), self.pi_frac(-1, 6)),
            (imul(&sqrt(&add(&i(2), &two_s5))), self.pi_frac(-1, 5)),
            (imul(&s2), self.pi_frac(-1, 4)),
            (imul(&sub(&s5, &i(1))), self.pi_frac(-3, 10)),
            (div(&two_i, &s3), self.pi_frac(-1, 3)),
            (div(&two_i, &sqrt(&add(&i(2), &s2))), self.pi_frac(-3, 8)),
            (imul(&sqrt(&sub(&i(2), &two_s5))), self.pi_frac(-2, 5)),
            (imul(&sub(&s6, &s2)), self.pi_frac(-5, 12)),
            (i(2), self.neg_(&imul(&log_phi))),
        ]
    }

    pub(super) fn eval_asech(&self, arg: &Expr) -> Option<Expr> {
        let im = self.imaginary_unit();
        let pi_i_2 = self.div_(&self.mul_(vec![self.pi(), im.clone()]), &self.int(2));
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf | Coeff::NegInf => return Some(pi_i_2),
                c if c.is_zero() => return Some(self.special(Special::Infinity)),
                c if c.is_one() => return Some(self.zero()),
                c if c.is_minus_one() => return Some(self.mul_(vec![self.pi(), im])),
                _ => {}
            }
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup_last(&self.asech_table(), arg) {
                if facts(arg).extended_real() == Some(true) {
                    return Some(self.mul_(vec![v, im]));
                }
                return Some(v);
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            let b = self.half_pi_bounds()?;
            return Some(self.mul_(vec![self.imaginary_unit(), b]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.special(Special::Infinity));
        }
        None
    }

    pub(super) fn eval_acsch(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf | Coeff::NegInf => return Some(self.zero()),
                c if c.is_zero() => return Some(self.zoo()),
                c if c.is_one() || c.is_minus_one() => {
                    let s2 = self.pow_(&self.int(2), &self.half());
                    let l = self.func_(Func::Log, vec![self.add_(vec![self.one(), s2])]);
                    return Some(if c.is_one() { l } else { self.neg_(&l) });
                }
                _ => {}
            }
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup_last(&self.acsch_table(), arg) {
                return Some(self.mul_(vec![v, self.imaginary_unit()]));
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zero());
        }
        if facts(arg).infinite() == Some(true) {
            return Some(self.zero());
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Acsch, arg, true));
        }
        None
    }
}
