use super::*;

impl Context {
    // -- floor and ceiling --------------------------------------------------

    /// `RoundFunction.eval` for `floor` (`ceil = false`) and `ceiling`.
    pub(crate) fn eval_round(&self, ceil: bool, arg: &Expr) -> Option<Expr> {
        if let Some(v) = self.round_eval_number(ceil, arg) {
            return Some(v);
        }
        if let Some(v) = self.round_eval_const_number(ceil, arg) {
            return Some(v);
        }
        let fa = facts(arg);
        if fa.integer() == Some(true) || fa.finite() == Some(false) {
            return Some(arg.clone());
        }
        let i_unit = self.imaginary_unit();
        let imaginary_like = |e: &Expr| {
            facts(e).imaginary() == Some(true)
                || facts(&self.mul_(vec![i_unit.clone(), e.clone()])).real() == Some(true)
        };
        if imaginary_like(arg) {
            let i = self.im_(arg);
            if !has_i(&i) {
                return Some(self.mul_(vec![self.round_(ceil, i), i_unit]));
            }
            return Some(self.round_raw(ceil, arg.clone()));
        }

        // Integral, numerical and symbolic parts.
        let (mut ipart, mut npart, mut spart) = (self.zero(), self.zero(), self.zero());
        // int(x) for an int-valued number, x for an integer, else None
        let intof = |x: &Expr| -> Option<Expr> {
            if int_valued(x) {
                let n = x.as_number().expect("number");
                return Some(match number_round_int(n, false) {
                    Ok(v) => self.number(Number::Integer(v)),
                    Err(e) => {
                        super::super::defer_error(e);
                        self.zero()
                    }
                });
            }
            (facts(x).integer() == Some(true)).then(|| x.clone())
        };
        for t in self.make_add_args(arg) {
            if facts(&t).imaginary() == Some(true) {
                if let Some(i) = intof(&self.im_(&t)) {
                    ipart = self.add_(vec![ipart, self.mul_(vec![i, i_unit.clone()])]);
                    continue;
                }
            }
            if let Some(i) = intof(&t) {
                ipart = self.add_(vec![ipart, i]);
            } else if is_number(&t) {
                npart = self.add_(vec![npart, t]);
            } else {
                // `spart += t`: an AccumulationBounds adds as its `__radd__`.
                // Basic-only objects do not have scalar Expr arithmetic.
                if !super::super::logic::is_expr(&t) {
                    super::super::defer_error(Error::Type(format!(
                        "unsupported operand type(s) for +=: '{}' and '{}'",
                        crate::order::class_name(&spart),
                        crate::order::class_name(&t)
                    )));
                    return None;
                }
                spart = match self.py_add(&spart, &t) {
                    Ok(value) => value,
                    Err(error) => {
                        super::super::defer_error(error);
                        return None;
                    }
                };
            }
        }
        if is_zero_number(&npart) && is_zero_number(&spart) {
            return Some(ipart);
        }

        // Evaluate npart numerically if it is independent of spart.
        if !is_zero_number(&npart) {
            let fnp = facts(&npart);
            let independent = is_zero_number(&spart)
                || (fnp.real() == Some(true) && imaginary_like(&spart))
                || (fnp.imaginary() == Some(true) && facts(&spart).real() == Some(true));
            if independent {
                let parts = match self.integer_part_ints(&npart, if ceil { 1 } else { -1 }) {
                    Ok(p) => p,
                    Err(
                        super::super::evalf::EvalfError::Value(m)
                        | super::super::evalf::EvalfError::PrecisionExhausted(m)
                        | super::super::evalf::EvalfError::NotImplemented(m),
                    ) => {
                        // SymPy raises the ValueError.
                        super::super::defer_error(Error::InvalidArgument(m));
                        None
                    }
                    Err(super::super::evalf::EvalfError::Type(m)) => {
                        super::super::defer_error(Error::Type(m));
                        None
                    }
                    Err(super::super::evalf::EvalfError::Unsupported(m)) => {
                        super::super::defer_error(Error::Unsupported(m));
                        None
                    }
                };
                if let Some((r, i)) = parts {
                    let r = self.number(Number::Integer(Integer::from_big(r)));
                    let i = self.number(Number::Integer(Integer::from_big(i)));
                    ipart = self.add_(vec![ipart, r, self.mul_(vec![i, i_unit.clone()])]);
                    npart = self.zero();
                }
            }
        }

        let spart = self.py_add(&spart, &npart).ok()?;
        if is_zero_number(&spart) {
            Some(ipart)
        } else if imaginary_like(&spart) {
            let r = self.mul_(vec![self.round_raw(ceil, self.im_(&spart)), i_unit]);
            Some(self.add_(vec![ipart, r]))
        } else if is_round(&spart) {
            Some(self.add_(vec![ipart, spart]))
        } else {
            Some(self.add_(vec![ipart, self.round_raw(ceil, spart)]))
        }
    }

    /// `floor._eval_number` and `ceiling._eval_number`.
    fn round_eval_number(&self, ceil: bool, arg: &Expr) -> Option<Expr> {
        if let Some(v) = number_round(self, arg, ceil) {
            return Some(v);
        }
        if is_round(arg) {
            return Some(arg.clone());
        }
        let negative = match self.py_neg(arg) {
            Ok(value) => value,
            Err(error) => {
                super::super::defer_error(error);
                return Some(self.nan());
            }
        };
        if is_round(&negative) {
            return Some(arg.clone());
        }
        if let Node::Special(s) = arg.node() {
            let (lo, hi) = approximation_interval(*s)?;
            return Some(self.int(if ceil { hi } else { lo }));
        }
        None
    }

    /// `floor._eval_const_number` and `ceiling._eval_const_number`.
    fn round_eval_const_number(&self, ceil: bool, arg: &Expr) -> Option<Expr> {
        let fa = facts(arg);
        if fa.real() != Some(true) {
            return None;
        }
        if fa.zero() == Some(true) {
            return Some(self.zero());
        }
        let num_den = || {
            let (num, den) = self.as_numer_denom(arg);
            let s = facts(&den).negative()?;
            Some(if s {
                (self.neg_(&num), self.neg_(&den))
            } else {
                (num, den)
            })
        };
        let times = |k: i64, e: &Expr| self.mul_(vec![self.int(k), e.clone()]);
        if fa.positive() == Some(true) {
            let (num, den) = num_den()?;
            if ceil {
                // 0 < num/den <= 1 -> 1
                if self.is_le(&num, &den) == Some(true) {
                    return Some(self.one());
                }
                // 1 < num/den <= 2 -> 2
                if fuzzy_and([self.is_lt(&den, &num), self.is_le(&num, &times(2, &den))])
                    == Some(true)
                {
                    return Some(self.int(2));
                }
            } else {
                // 0 <= num/den < 1 -> 0
                if self.is_lt(&num, &den) == Some(true) {
                    return Some(self.zero());
                }
                // 1 <= num/den < 2 -> 1
                if fuzzy_and([self.is_le(&den, &num), self.is_lt(&num, &times(2, &den))])
                    == Some(true)
                {
                    return Some(self.one());
                }
            }
        }
        if fa.negative() == Some(true) {
            let (num, den) = num_den()?;
            let mden = self.neg_(&den);
            if ceil {
                // -1 < num/den <= 0 -> 0
                if self.is_lt(&mden, &num) == Some(true) {
                    return Some(self.zero());
                }
                // -2 < num/den <= -1 -> -1
                if fuzzy_and([self.is_lt(&times(-2, &den), &num), self.is_le(&num, &mden)])
                    == Some(true)
                {
                    return Some(self.int(-1));
                }
            } else {
                // -1 <= num/den < 0 -> -1
                if self.is_le(&mden, &num) == Some(true) {
                    return Some(self.int(-1));
                }
                // -2 <= num/den < -1 -> -2
                if fuzzy_and([self.is_le(&times(-2, &den), &num), self.is_lt(&num, &mden)])
                    == Some(true)
                {
                    return Some(self.int(-2));
                }
            }
        }
        None
    }
}
