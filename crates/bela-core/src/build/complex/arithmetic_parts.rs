use super::*;

impl Context {
    /// `Mul.as_real_imag`.
    pub(super) fn mul_real_imag(&self, e: &Expr, ignore: Option<&Expr>) -> Option<(Expr, Expr)> {
        self.mul_real_imag_with(e, ignore, &|xs| self.mul_(xs))
    }

    /// `Mul.as_real_imag(e, ignore=ignore)` on an object `e` of another
    /// class (SymPy's unbound method): the body runs over `e.args`, and
    /// `self.func` rebuilds with `e`'s own class (`Add` for a sum).
    pub fn mul_real_imag_foreign(
        &self,
        e: &Expr,
        ignore: Option<&Expr>,
    ) -> crate::Result<Option<(Expr, Expr)>> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        let error = std::cell::RefCell::new(None);
        let func = |xs: Vec<Expr>| match self.func_call(e, xs) {
            Ok(x) => x,
            Err(err) => {
                error.borrow_mut().get_or_insert(err);
                self.zero()
            }
        };
        let result = self.mul_real_imag_with(e, ignore, &func);
        match error.into_inner() {
            Some(err) => Err(err),
            None => Ok(result),
        }
    }

    fn mul_real_imag_with(
        &self,
        e: &Expr,
        ignore: Option<&Expr>,
        func: &dyn Fn(Vec<Expr>) -> Expr,
    ) -> Option<(Expr, Expr)> {
        let i_unit = self.imaginary_unit();
        let mut other: Vec<Expr> = Vec::new();
        let mut coeffr: Vec<Expr> = Vec::new();
        let mut coeffi: Vec<Expr> = Vec::new();
        let mut addterms = self.one();
        for a in sympy_args(e) {
            let (r, i) = self.as_real_imag_full(&a, true);
            if facts(&i).zero() == Some(true) {
                coeffr.push(r);
            } else if facts(&r).zero() == Some(true) {
                coeffi.push(self.op_mul(&i, &i_unit));
            } else if !crate::assume::commutes(&a) {
                // No conjugate pairs among noncommutative factors.
                other.push(a);
            } else {
                let aconj = if other.is_empty() {
                    None
                } else {
                    Some(self.conjugate_(&a))
                };
                if let Some(pos) = aconj
                    .as_ref()
                    .and_then(|c| other.iter().position(|x| x == c))
                {
                    let x = other.remove(pos);
                    coeffr.push(self.pow_(&self.f1(Func::Abs, &x), &self.int(2)));
                } else if let Node::Add(_) = a.node() {
                    addterms = self.op_mul(&addterms, &a);
                } else {
                    other.push(a);
                }
            }
        }
        let m = func(other);
        if ignore == Some(&m) {
            return None;
        }
        let imco = if coeffi.len() % 2 == 1 {
            Some(self.im_(&coeffi.remove(0)))
        } else {
            None
        };
        let mut rc = coeffr;
        rc.extend(coeffi);
        let reco = func(rc);
        let (r, i) = (
            self.op_mul(&reco, &self.re_(&m)),
            self.op_mul(&reco, &self.im_(&m)),
        );
        if addterms.is_one() {
            if m.is_one() {
                return Some(match &imco {
                    Some(c) if facts(c).zero() != Some(true) => {
                        (self.zero(), self.op_mul(&reco, c))
                    }
                    _ => (reco, self.zero()),
                });
            }
            return Some(match imco {
                None => (r, i),
                Some(c) => (self.op_mul(&self.neg_(&c), &i), self.op_mul(&c, &r)),
            });
        }
        let expanded = self.expand_mul_shallow_top(&addterms);
        let (addre, addim) = self.as_real_imag_full(&expanded, true);
        let (r, i) = match imco {
            None => (r, i),
            Some(c) => (self.op_mul(&self.neg_(&c), &i), self.op_mul(&c, &r)),
        };
        let re = self.op_sub(&self.op_mul(&r, &addre), &self.op_mul(&i, &addim));
        let im = self.op_add(&self.op_mul(&i, &addre), &self.op_mul(&r, &addim));
        Some((re, im))
    }

    /// `expand_mul(e, deep=False)`.
    fn expand_mul_shallow_top(&self, e: &Expr) -> Expr {
        if let Node::Mul(_) = e.node() {
            self.expand_mul_method(e)
        } else {
            e.clone()
        }
    }

    /// `Pow.as_real_imag`.
    pub(super) fn pow_real_imag(
        &self,
        e: &Expr,
        base: &Expr,
        exp: &Expr,
        deep: bool,
        ignore: Option<&Expr>,
        hints: Option<&Hints>,
    ) -> Option<(Expr, Expr)> {
        let i_unit = self.imaginary_unit();
        if let Some(Number::Integer(n)) = exp.as_number() {
            if n.is_negative() && facts(base).zero() == Some(true) {
                return Some((self.nan(), self.nan()));
            }
            let (mut re_e, mut im_e) = self.as_real_imag_full(base, deep);
            if im_e.is_zero() {
                return Some((e.clone(), self.zero()));
            }
            let is_num = |x: &Expr| Coeff::of(x).is_some_and(|c| c.is_number_class());
            let k = if !n.is_negative() {
                if is_num(&re_e) && is_num(&im_e) {
                    let ex = self.expand_multinomial(&self.pow_(base, exp));
                    if ex != *e {
                        return self.as_real_imag(&ex, true, None);
                    }
                }
                n.clone()
            } else {
                let two = self.int(2);
                let mag = self.add_(vec![self.pow_(&re_e, &two), self.pow_(&im_e, &two)]);
                re_e = self.div_(&re_e, &mag);
                // `-im_e/mag`: the negation distributes over a sum first.
                im_e = self.div_(&self.neg_(&im_e), &mag);
                if is_num(&re_e) && is_num(&im_e) {
                    let z = self.add_(vec![
                        re_e.clone(),
                        self.mul_(vec![im_e.clone(), i_unit.clone()]),
                    ]);
                    let ex = self
                        .expand_multinomial(&self.pow_(&z, &self.number(Number::Integer(n.neg()))));
                    if ex != *e {
                        return self.as_real_imag(&ex, true, None);
                    }
                }
                n.neg()
            };
            let k = k.to_u32()?;
            // (a + b)**k = sum C(k, j) a**(k-j) b**j
            let mut re_part = Vec::new();
            let mut im1 = Vec::new();
            let mut im3 = Vec::new();
            let ib = self.mul_(vec![i_unit.clone(), im_e.clone()]);
            let nim = self.neg_(&im_e);
            let mut c = Integer::ONE;
            for j in 0..=k {
                let term = |b: &Expr| {
                    let mut f = vec![self.number(Number::Integer(c.clone()))];
                    if k - j > 0 {
                        f.push(self.pow_(&re_e, &self.int((k - j) as i64)));
                    }
                    if j > 0 {
                        f.push(self.pow_(b, &self.int(j as i64)));
                    }
                    self.mul_(f)
                };
                match j % 4 {
                    0 | 2 => re_part.push(term(&ib)),
                    1 => im1.push(term(&im_e)),
                    _ => im3.push(term(&nim)),
                }
                // C(k, j+1) = C(k, j) * (k - j) / (j + 1)
                c = c
                    .mul(&Integer::from((k - j) as i64))
                    .div_mod_floor(&Integer::from((j + 1) as i64))
                    .0;
            }
            let re = self.add_(re_part);
            let im = self.add_(vec![self.add_(im1), self.add_(im3)]);
            return Some((re, im));
        }
        if let Some(r) = exp.as_number().filter(|n| n.is_exact()) {
            let (re_e, im_e) = self.as_real_imag_full(base, deep);
            let half = matches!(r, Number::Rational(q) if q.numer().is_one() && q.denom() == &Integer::Small(2));
            if facts(&im_e).zero() == Some(true) && half {
                if facts(&re_e).extended_nonnegative() == Some(true) {
                    return Some((e.clone(), self.zero()));
                }
                if facts(&re_e).extended_nonpositive() == Some(true) {
                    return Some((self.zero(), self.pow_(&self.neg_(base), exp)));
                }
            }
            let two = self.int(2);
            let half_e = self.rat(Integer::ONE, Integer::Small(2));
            let rr = self.pow_(
                &self.add_(vec![self.pow_(&re_e, &two), self.pow_(&im_e, &two)]),
                &half_e,
            );
            let t = self.func_(Func::Atan2, vec![im_e, re_e]);
            let rp = self.pow_(&rr, exp);
            let tp = self.mul_(vec![t, exp.clone()]);
            return Some((
                self.mul_(vec![rp.clone(), self.f1(Func::Cos, &tp)]),
                self.mul_(vec![rp, self.f1(Func::Sin, &tp)]),
            ));
        }
        if deep {
            let expanded = self.expand_in(e, hints, false);
            if ignore == Some(&expanded) {
                return None;
            }
            return Some((self.re_(&expanded), self.im_(&expanded)));
        }
        Some((self.re_(e), self.im_(e)))
    }
}
