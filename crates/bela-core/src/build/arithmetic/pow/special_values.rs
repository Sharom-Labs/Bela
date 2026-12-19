use super::*;

impl Context {
    /// `_eval_power` of the special values and constants.
    pub(super) fn special_power(&self, s: Special, e: &Expr) -> Option<Expr> {
        match s {
            Special::E if crate::parameters::exp_is_pow() => self.exp1_power(e),
            Special::E => Some(self.func_(Func::Exp, vec![e.clone()])),
            Special::ImaginaryUnit => match Coeff::of(e) {
                Some(Coeff::Num(Number::Integer(k))) => {
                    let k = k.div_mod_floor(&Integer::Small(4)).1.to_i64().unwrap();
                    Some(match k {
                        0 => self.one(),
                        1 => self.imaginary_unit(),
                        2 => self.int(-1),
                        _ => self.neg_(&self.imaginary_unit()),
                    })
                }
                Some(Coeff::Num(Number::Rational(r))) => {
                    // divmod(expt, 2)
                    let (p, q) = (r.numer().clone(), r.denom().clone());
                    let two_q = q.mul(&Integer::Small(2));
                    let (i, rem) = p.div_mod_floor(&two_q);
                    let rv = self.raw_pow(&self.imaginary_unit(), &self.rat(rem, q));
                    if !i.is_even() {
                        return Some(self.raw_mul(vec![self.int(-1), rv]));
                    }
                    Some(rv)
                }
                _ => None,
            },
            Special::Infinity => self.infinity_base_power(e),
            Special::NegativeInfinity => {
                if !crate::assume::is_number(e) {
                    return None;
                }
                if matches!(Coeff::of(e), Some(Coeff::NaN | Coeff::Inf | Coeff::NegInf)) {
                    return Some(self.nan());
                }
                if let Some(Coeff::Num(Number::Integer(k))) = Coeff::of(e) {
                    if !k.is_negative() && !k.is_zero() {
                        return Some(self.special(if k.is_even() {
                            Special::Infinity
                        } else {
                            Special::NegativeInfinity
                        }));
                    }
                }
                let inf_part = self.pow_(&self.special(Special::Infinity), e);
                let s_part = self.pow_(&self.int(-1), e);
                let fs = facts(&s_part);
                if inf_part.is_zero() && fs.finite() == Some(true) {
                    return Some(inf_part);
                }
                if is_special(&inf_part, Special::ComplexInfinity)
                    && fs.finite() == Some(true)
                    && fs.zero() == Some(false)
                {
                    return Some(inf_part);
                }
                Some(self.mul_(vec![s_part, inf_part]))
            }
            Special::ComplexInfinity => {
                if is_special(e, Special::ComplexInfinity) {
                    return Some(self.nan());
                }
                let c = Coeff::of(e).filter(Coeff::is_number_class)?;
                Some(if c.is_zero() {
                    self.nan()
                } else if c.is_positive() && c.is_finite() == Some(true) {
                    self.zoo()
                } else {
                    self.zero()
                })
            }
            _ => None,
        }
    }
}
