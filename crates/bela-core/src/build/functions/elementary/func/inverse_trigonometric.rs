use super::*;

impl Context {
    /// `asin._asin_table()`.
    fn asin_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let r = |p, q| self.rat(Integer::Small(p), Integer::Small(q));
        let (s2, s3, s5, s6) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)), sqrt(&i(6)));
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let five_m = sub(&i(5), &s5);
        let five_p = add(&i(5), &s5);
        let two_m = sub(&i(2), &s2);
        let two_p = add(&i(2), &s2);
        let s2_4 = div(&s2, &i(4));
        let s6_4 = div(&s6, &i(4));
        let sqrt8 = sqrt(&i(8));
        vec![
            (div(&s3, &i(2)), self.pi_frac(1, 3)),
            (div(&s2, &i(2)), self.pi_frac(1, 4)),
            (div(&i(1), &s2), self.pi_frac(1, 4)),
            (sqrt(&div(&five_m, &i(8))), self.pi_frac(1, 5)),
            (
                div(&self.mul_(vec![s2.clone(), sqrt(&five_m)]), &i(4)),
                self.pi_frac(1, 5),
            ),
            (sqrt(&div(&five_p, &i(8))), self.pi_frac(2, 5)),
            (
                div(&self.mul_(vec![s2.clone(), sqrt(&five_p)]), &i(4)),
                self.pi_frac(2, 5),
            ),
            (r(1, 2), self.pi_frac(1, 6)),
            (div(&sqrt(&two_m), &i(2)), self.pi_frac(1, 8)),
            (sqrt(&sub(&r(1, 2), &s2_4)), self.pi_frac(1, 8)),
            (div(&sqrt(&two_p), &i(2)), self.pi_frac(3, 8)),
            (sqrt(&add(&r(1, 2), &s2_4)), self.pi_frac(3, 8)),
            (div(&sub(&s5, &i(1)), &i(4)), self.pi_frac(1, 10)),
            (div(&sub(&i(1), &s5), &i(4)), self.pi_frac(-1, 10)),
            (div(&add(&s5, &i(1)), &i(4)), self.pi_frac(3, 10)),
            (sub(&s6_4, &s2_4), self.pi_frac(1, 12)),
            (add(&self.neg_(&s6_4), &s2_4), self.pi_frac(-1, 12)),
            (div(&sub(&s3, &i(1)), &sqrt8), self.pi_frac(1, 12)),
            (div(&sub(&i(1), &s3), &sqrt8), self.pi_frac(-1, 12)),
            (add(&s6_4, &s2_4), self.pi_frac(5, 12)),
            (div(&add(&i(1), &s3), &sqrt8), self.pi_frac(5, 12)),
        ]
    }

    /// `atan._atan_table()`.
    fn atan_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let (s2, s3, s5) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)));
        let two_s5 = self.mul_(vec![i(2), s5.clone()]);
        let two_s5_5 = self.div_(&two_s5, &i(5));
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        vec![
            (self.div_(&s3, &i(3)), self.pi_frac(1, 6)),
            (self.div_(&i(1), &s3), self.pi_frac(1, 6)),
            (s3.clone(), self.pi_frac(1, 3)),
            (sub(&s2, &i(1)), self.pi_frac(1, 8)),
            (sub(&i(1), &s2), self.pi_frac(-1, 8)),
            (add(&i(1), &s2), self.pi_frac(3, 8)),
            (sqrt(&sub(&i(5), &two_s5)), self.pi_frac(1, 5)),
            (sqrt(&add(&i(5), &two_s5)), self.pi_frac(2, 5)),
            (sqrt(&sub(&i(1), &two_s5_5)), self.pi_frac(1, 10)),
            (sqrt(&add(&i(1), &two_s5_5)), self.pi_frac(3, 10)),
            (sub(&i(2), &s3), self.pi_frac(1, 12)),
            (add(&i(-2), &s3), self.pi_frac(-1, 12)),
            (add(&i(2), &s3), self.pi_frac(5, 12)),
        ]
    }

    pub(super) fn eval_asin(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf => {
                    return Some(self.mul_(vec![
                        self.special(Special::NegativeInfinity),
                        self.imaginary_unit(),
                    ]));
                }
                Coeff::NegInf => {
                    return Some(
                        self.mul_(vec![self.special(Special::Infinity), self.imaginary_unit()]),
                    );
                }
                c if c.is_zero() => return Some(self.zero()),
                c if c.is_one() => return Some(self.pi_frac(1, 2)),
                c if c.is_minus_one() => return Some(self.pi_frac(-1, 2)),
                _ => {}
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zoo());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Asin, arg, true));
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup(&self.asin_table(), arg) {
                return Some(v);
            }
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let a = self.func_(Func::Asinh, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), a]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        match arg.node() {
            Node::Func(Func::Sin, a) if is_comparable(&a[0]) => {
                let pi = self.pi();
                let mut ang = self.mod_pi(&a[0], 2);
                if self.gt(&ang, &pi) {
                    ang = self.sub_(&pi, &ang);
                }
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&pi, &ang);
                }
                if self.gt(&self.pi_frac(-1, 2), &ang) {
                    ang = self.sub_(&self.neg_(&pi), &ang);
                }
                Some(ang)
            }
            Node::Func(Func::Cos, a) if is_comparable(&a[0]) => {
                let acos = self.func_(Func::Acos, vec![arg.clone()]);
                Some(self.sub_(&self.pi_frac(1, 2), &acos))
            }
            _ => None,
        }
    }

    pub(super) fn eval_acos(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf => {
                    return Some(
                        self.mul_(vec![self.special(Special::Infinity), self.imaginary_unit()]),
                    );
                }
                Coeff::NegInf => {
                    return Some(self.mul_(vec![
                        self.special(Special::NegativeInfinity),
                        self.imaginary_unit(),
                    ]));
                }
                c if c.is_zero() => return Some(self.pi_frac(1, 2)),
                c if c.is_one() => return Some(self.zero()),
                c if c.is_minus_one() => return Some(self.pi()),
                _ => {}
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zoo());
        }
        if is_number(arg) {
            let table = self.asin_table();
            if let Some(v) = Self::lookup(&table, arg) {
                return Some(self.sub_(&self.pi_frac(1, 2), &v));
            }
            if let Some(v) = Self::lookup(&table, &self.neg_(arg)) {
                return Some(self.add_(vec![self.pi_frac(1, 2), v]));
            }
        }
        if self.imaginary_coefficient(arg).is_some() {
            let asin = self.func_(Func::Asin, vec![arg.clone()]);
            return Some(self.sub_(&self.pi_frac(1, 2), &asin));
        }
        let args = sympy_args(arg);
        let (narg, minus) = match arg.node() {
            Node::Mul(_)
                if args.len() == 2 && args[0].as_number().is_some_and(Number::is_minus_one) =>
            {
                (args[1].clone(), true)
            }
            _ => (arg.clone(), false),
        };
        match narg.node() {
            Node::Func(Func::Cos, a) if is_comparable(&a[0]) => {
                let pi = self.pi();
                let mut ang = a[0].clone();
                if minus {
                    ang = self.sub_(&pi, &ang);
                }
                ang = self.mod_pi(&ang, 2);
                if self.gt(&ang, &pi) {
                    ang = self.sub_(&self.mul_(vec![self.int(2), pi]), &ang);
                }
                Some(ang)
            }
            Node::Func(Func::Sin, a) if is_comparable(&a[0]) => {
                let asin = self.func_(Func::Asin, vec![narg.clone()]);
                Some(if minus {
                    self.add_(vec![self.pi_frac(1, 2), asin])
                } else {
                    self.sub_(&self.pi_frac(1, 2), &asin)
                })
            }
            _ => None,
        }
    }

    pub(super) fn eval_atan(&self, arg: &Expr) -> Option<Expr> {
        if is_special(arg, Special::ComplexInfinity) {
            // No approach direction: the real approaches already give two
            // distinct finite limits. Do not manufacture an interval value.
            return None;
        }
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf => return Some(self.pi_frac(1, 2)),
                Coeff::NegInf => return Some(self.pi_frac(-1, 2)),
                c if c.is_zero() => return Some(self.zero()),
                c if c.is_one() => return Some(self.pi_frac(1, 4)),
                c if c.is_minus_one() => return Some(self.pi_frac(-1, 4)),
                _ => {}
            }
        }
        if let Node::Mul(factors) = arg.node()
            && let Some(i) = factors.iter().position(|e| {
                is_special(e, Special::Infinity) || is_special(e, Special::NegativeInfinity)
            })
        {
            // For principal atan(t*z) with t -> +oo, every ray strictly
            // inside a real half-plane selects the limit on that side.
            let z = self.mul_(
                factors
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, e)| e.clone())
                    .collect(),
            );
            if facts(&z).finite() == Some(true)
                && let Some((re, _)) = self.as_real_imag(&z, false, None)
            {
                let direction = if is_special(&factors[i], Special::NegativeInfinity) {
                    -1
                } else {
                    1
                };
                if facts(&re).positive() == Some(true) {
                    return Some(self.pi_frac(direction, 2));
                }
                if facts(&re).negative() == Some(true) {
                    return Some(self.pi_frac(-direction, 2));
                }
            }
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Atan, arg, true));
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup(&self.atan_table(), arg) {
                return Some(v);
            }
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let a = self.func_(Func::Atanh, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), a]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        if let Node::Func(Func::Tan, a) = arg.node() {
            if is_comparable(&a[0]) {
                let mut ang = self.mod_pi(&a[0], 1);
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&ang, &self.pi());
                }
                return Some(ang);
            }
        }
        if let Node::Func(Func::Cot, a) = arg.node() {
            if is_comparable(&a[0]) {
                let acot = self.func_(Func::Acot, vec![arg.clone()]);
                let mut ang = self.sub_(&self.pi_frac(1, 2), &acot);
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&ang, &self.pi());
                }
                return Some(ang);
            }
        }
        None
    }

    pub(super) fn eval_acot(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                Coeff::Inf | Coeff::NegInf => return Some(self.zero()),
                c if c.is_zero() => return Some(self.pi_frac(1, 2)),
                c if c.is_one() => return Some(self.pi_frac(1, 4)),
                c if c.is_minus_one() => return Some(self.pi_frac(-1, 4)),
                _ => {}
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.zero());
        }
        // acot(0) = pi/2: odd reflection loses the branch-point value
        // when a symbolic argument can become zero (SymPy #30590).
        if facts(arg).nonzero() == Some(true) && self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Acot, arg, true));
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup(&self.atan_table(), arg) {
                let mut ang = self.sub_(&self.pi_frac(1, 2), &v);
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&ang, &self.pi());
                }
                return Some(ang);
            }
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let a = self.func_(Func::Acoth, vec![i]);
            return Some(self.mul_(vec![self.neg_(&self.imaginary_unit()), a]));
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.pi_frac(1, 2));
        }
        match arg.node() {
            Node::Func(Func::Cot, a) if is_comparable(&a[0]) => {
                let mut ang = self.mod_pi(&a[0], 1);
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&ang, &self.pi());
                }
                Some(ang)
            }
            Node::Func(Func::Tan, a) if is_comparable(&a[0]) => {
                let atan = self.func_(Func::Atan, vec![arg.clone()]);
                let mut ang = self.sub_(&self.pi_frac(1, 2), &atan);
                if self.gt(&ang, &self.pi_frac(1, 2)) {
                    ang = self.sub_(&ang, &self.pi());
                }
                Some(ang)
            }
            _ => None,
        }
    }

    /// `_acsc_table()`.
    fn acsc_table(&self) -> Vec<(Expr, Expr)> {
        let i = |v| self.int(v);
        let sqrt = |e: &Expr| self.pow_(e, &self.half());
        let r = |p, q| self.rat(Integer::Small(p), Integer::Small(q));
        let (s2, s3, s5, s6) = (sqrt(&i(2)), sqrt(&i(3)), sqrt(&i(5)), sqrt(&i(6)));
        let div = |a: &Expr, b: &Expr| self.div_(a, b);
        let sub = |a: &Expr, b: &Expr| self.sub_(a, b);
        let add = |a: &Expr, b: &Expr| self.add_(vec![a.clone(), b.clone()]);
        let mul = |a: &Expr, b: &Expr| self.mul_(vec![a.clone(), b.clone()]);
        let two_s5_5 = div(&mul(&i(2), &s5), &i(5));
        let s5_8 = div(&s5, &i(8));
        let two_s2 = mul(&i(2), &s2);
        vec![
            (div(&mul(&i(2), &s3), &i(3)), self.pi_frac(1, 3)),
            (s2.clone(), self.pi_frac(1, 4)),
            (sqrt(&add(&i(2), &two_s5_5)), self.pi_frac(1, 5)),
            (div(&i(1), &sqrt(&sub(&r(5, 8), &s5_8))), self.pi_frac(1, 5)),
            (sqrt(&sub(&i(2), &two_s5_5)), self.pi_frac(2, 5)),
            (div(&i(1), &sqrt(&add(&r(5, 8), &s5_8))), self.pi_frac(2, 5)),
            (i(2), self.pi_frac(1, 6)),
            (sqrt(&add(&i(4), &two_s2)), self.pi_frac(1, 8)),
            (div(&i(2), &sqrt(&sub(&i(2), &s2))), self.pi_frac(1, 8)),
            (sqrt(&sub(&i(4), &two_s2)), self.pi_frac(3, 8)),
            (div(&i(2), &sqrt(&add(&i(2), &s2))), self.pi_frac(3, 8)),
            (add(&i(1), &s5), self.pi_frac(1, 10)),
            (sub(&s5, &i(1)), self.pi_frac(3, 10)),
            (self.neg_(&sub(&s5, &i(1))), self.pi_frac(-3, 10)),
            (add(&s6, &s2), self.pi_frac(1, 12)),
            (sub(&s6, &s2), self.pi_frac(5, 12)),
            (self.neg_(&sub(&s6, &s2)), self.pi_frac(-5, 12)),
        ]
    }

    /// A dict lookup: the value of the last entry with this key.
    pub(super) fn lookup_last(table: &[(Expr, Expr)], key: &Expr) -> Option<Expr> {
        table
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    /// `ang % (2*pi)` for a comparable `ang`.
    fn mod_two_pi(&self, ang: &Expr) -> Expr {
        let two_pi = self.mul_(vec![self.int(2), self.pi()]);
        self.mod_eval(ang, &two_pi)
            .unwrap_or_else(|| self.mod_pi(ang, 2))
    }

    pub(super) fn eval_asec(&self, arg: &Expr) -> Option<Expr> {
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                c if c.is_one() => return Some(self.zero()),
                c if c.is_minus_one() => return Some(self.pi()),
                _ => {}
            }
        }
        if matches!(
            arg.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity)
        ) {
            return Some(self.pi_frac(1, 2));
        }
        if is_number(arg) {
            let table = self.acsc_table();
            if let Some(v) = Self::lookup_last(&table, arg) {
                return Some(self.sub_(&self.pi_frac(1, 2), &v));
            }
            if let Some(v) = Self::lookup_last(&table, &self.neg_(arg)) {
                return Some(self.add_(vec![self.pi_frac(1, 2), v]));
            }
        }
        if facts(arg).infinite() == Some(true) {
            return Some(self.pi_frac(1, 2));
        }
        let args = sympy_args(arg);
        let (narg, minus) = if matches!(arg.node(), Node::Mul(_))
            && args.len() == 2
            && args[0].as_number().is_some_and(Number::is_minus_one)
        {
            (args[1].clone(), true)
        } else {
            (arg.clone(), false)
        };
        match narg.node() {
            Node::Func(Func::Sec, a) if super::super::compare::is_comparable(&a[0]) => {
                let pi = self.pi();
                let mut ang = a[0].clone();
                if minus {
                    ang = self.sub_(&pi, &ang);
                }
                ang = self.mod_two_pi(&ang);
                if self.is_gt(&ang, &pi) == Some(true) {
                    ang = self.sub_(&self.mul_(vec![self.int(2), pi]), &ang);
                }
                Some(ang)
            }
            Node::Func(Func::Csc, a) if super::super::compare::is_comparable(&a[0]) => {
                // asec(-csc(x)) = pi/2 + acsc(csc(x)); the sign
                // must be retained to select the correct principal value.
                let acsc = self.func_(Func::Acsc, vec![narg.clone()]);
                Some(if minus {
                    self.add_(vec![self.pi_frac(1, 2), acsc])
                } else {
                    self.sub_(&self.pi_frac(1, 2), &acsc)
                })
            }
            _ => None,
        }
    }

    pub(super) fn eval_acsc(&self, arg: &Expr) -> Option<Expr> {
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            match c {
                Coeff::NaN => return Some(self.nan()),
                c if c.is_one() => return Some(self.pi_frac(1, 2)),
                c if c.is_minus_one() => return Some(self.pi_frac(-1, 2)),
                _ => {}
            }
        }
        if matches!(
            arg.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity)
        ) {
            return Some(self.zero());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Acsc, arg, true));
        }
        if facts(arg).infinite() == Some(true) {
            return Some(self.zero());
        }
        if is_number(arg) {
            if let Some(v) = Self::lookup_last(&self.acsc_table(), arg) {
                return Some(v);
            }
        }
        match arg.node() {
            Node::Func(Func::Csc, a) if super::super::compare::is_comparable(&a[0]) => {
                let pi = self.pi();
                let mut ang = self.mod_two_pi(&a[0]);
                if self.is_gt(&ang, &pi) == Some(true) {
                    ang = self.sub_(&pi, &ang);
                }
                if self.is_gt(&ang, &self.pi_frac(1, 2)) == Some(true) {
                    ang = self.sub_(&pi, &ang);
                }
                if self.is_lt(&ang, &self.pi_frac(-1, 2)) == Some(true) {
                    ang = self.sub_(&self.neg_(&pi), &ang);
                }
                Some(ang)
            }
            Node::Func(Func::Sec, a) if super::super::compare::is_comparable(&a[0]) => {
                let asec = self.func_(Func::Asec, vec![arg.clone()]);
                Some(self.sub_(&self.pi_frac(1, 2), &asec))
            }
            _ => None,
        }
    }

    pub(super) fn eval_atan2(&self, y0: &Expr, x0: &Expr) -> Option<Expr> {
        let x_infinite =
            is_special(x0, Special::Infinity) || is_special(x0, Special::NegativeInfinity);
        if x_infinite && (is_special(y0, Special::NaN) || facts(y0).infinite() == Some(true)) {
            // Both coordinates unbounded leaves the direction open, and nan
            // stays nan. The values below assume a finite y; SymPy's for a
            // symbolic y are kept, as documented in
            // docs/known-differences/constructors-apply-generic-parameter-values-at-special-parameters.md.
            return Some(self.nan());
        }
        if x_infinite && y0.has_extended_symbol() && facts(y0).finite() != Some(true) {
            return None;
        }
        if is_special(x0, Special::NegativeInfinity) {
            if facts(y0).zero() == Some(true) {
                return Some(self.pi());
            }
            // The sign of re(y) picks the side of the cut. SymPy's
            // 2*pi*Heaviside(re(y)) - pi is 0 instead of pi at re(y) = 0.
            let side = self.re_(y0);
            let side = facts(&side);
            return if side.negative() == Some(true) {
                Some(self.neg_(&self.pi()))
            } else if side.nonnegative() == Some(true) {
                Some(self.pi())
            } else {
                None
            };
        }
        if is_special(x0, Special::Infinity) {
            return Some(self.zero());
        }
        let (mut x, mut y) = (x0.clone(), y0.clone());
        if facts(&x).imaginary() == Some(true)
            && facts(&y).imaginary() == Some(true)
            && is_number(&x)
            && is_number(&y)
        {
            x = self.im_(&x);
            y = self.im_(&y);
        }
        let (x, y) = (&x, &y);
        let (fx, fy) = (facts(x), facts(y));
        if fx.extended_real() == Some(true) && fy.extended_real() == Some(true) {
            let pi = self.pi();
            if fx.positive() == Some(true) {
                return Some(self.func_(Func::Atan, vec![self.div_(y, x)]));
            } else if fx.negative() == Some(true) {
                let a = self.func_(Func::Atan, vec![self.div_(y, x)]);
                if fy.negative() == Some(true) {
                    return Some(self.sub_(&a, &pi));
                } else if fy.nonnegative() == Some(true) {
                    return Some(self.add_(vec![a, pi]));
                }
            } else if fx.zero() == Some(true) {
                if fy.positive() == Some(true) {
                    return Some(self.pi_times(&self.half()));
                } else if fy.negative() == Some(true) {
                    return Some(self.pi_times(&self.rat(Integer::Small(-1), Integer::Small(2))));
                } else if fy.zero() == Some(true) {
                    return Some(self.nan());
                }
            }
        }
        if fy.zero() == Some(true) {
            if fx.extended_nonzero() == Some(true) {
                // pi*(1 - Heaviside(x))
                let h = self.heaviside(x)?;
                let d = self.sub_(&self.one(), &h);
                return Some(self.mul_(vec![self.pi(), d]));
            }
            if crate::assume::is_number_deep(x) {
                // Construct the actual relations: `is_lt` alone bypasses
                // Relational's argument validation (notably NaN and zoo).
                let less = self
                    .relational(
                        crate::expr::Compound::StrictLessThan,
                        &self.re_(x),
                        &self.zero(),
                    )
                    .map_err(raise_eval)
                    .ok()?;
                let nonzero = self
                    .relational(crate::expr::Compound::Unequality, x, &self.zero())
                    .map_err(raise_eval)
                    .ok()?;
                return Some(self.piecewise(
                    vec![
                        (self.pi(), less),
                        (self.zero(), nonzero),
                        (self.nan(), self.boolean(true)),
                    ],
                    true,
                ));
            }
            return None;
        }
        if fx.zero() == Some(true) && crate::assume::is_number_deep(y) {
            // For a real y the square root below would ask for this argument
            // again.
            let parts = self.parts_of_value(y);
            if let Some((value, imaginary)) = &parts
                && imaginary.is_zero()
                && let Some(value) = value.as_number()
            {
                if value.is_zero() || value.prec() == 1 {
                    return None;
                }
                let sign = if value.is_negative() { -1 } else { 1 };
                return Some(self.pi_times(&self.rat(Integer::Small(sign), Integer::Small(2))));
            }
        }
        if crate::assume::is_number_deep(x) && crate::assume::is_number_deep(y) {
            // -I*log((x + I*y)/sqrt(x**2 + y**2))
            let i = self.imaginary_unit();
            let num = self.add_(vec![x.clone(), self.mul_(vec![i.clone(), y.clone()])]);
            let two = self.int(2);
            let r = self.pow_(
                &self.add_(vec![self.pow_(x, &two), self.pow_(y, &two)]),
                &self.half(),
            );
            let l = self.func_(Func::Log, vec![self.div_(&num, &r)]);
            return Some(self.mul_(vec![self.neg_(&i), l]));
        }
        None
    }
}
