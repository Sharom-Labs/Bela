//! The `Expr.round(2)` step of `Expr.__int__`, used by Mod's quotient.
//! Unlike rounding an arbitrarily accurate approximation, this respects the
//! Float atoms' decimal precision, the intermediate Float arithmetic and
//! the final conversion back to Float (SymPy 1.14 core/expr.py).

use crate::expr::{Context, Expr};
use crate::number::{Float, Integer, Number};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};

fn ten(power: i64) -> Option<BigRational> {
    let n = BigInt::from(10).pow(power.unsigned_abs().try_into().ok()?);
    if power >= 0 {
        Some(BigRational::from_integer(n))
    } else {
        Some(BigRational::new(1.into(), n))
    }
}

fn nearest(v: &BigRational) -> BigInt {
    let floor = v.floor().to_integer();
    let diff = v - BigRational::from_integer(floor.clone());
    match diff.cmp(&BigRational::new(1.into(), 2.into())) {
        std::cmp::Ordering::Less => floor,
        std::cmp::Ordering::Greater => floor + 1,
        std::cmp::Ordering::Equal if num_integer::Integer::is_even(&floor) => floor,
        std::cmp::Ordering::Equal => floor + 1,
    }
}

fn number(v: BigRational) -> Number {
    Number::rational(
        Integer::from_big(v.numer().clone()),
        Integer::from_big(v.denom().clone()),
    )
    .expect("nonzero rational denominator")
}

fn as_float(v: BigRational, digits: i64) -> Number {
    let prec = crate::dps_to_prec(digits);
    let v = number(v);
    Number::Float(Float::from_mpf(v.to_mpf(prec), prec).expect("finite decimal"))
}

fn magnitude(value: &BigRational) -> Option<i64> {
    let mut digits =
        value.numer().to_string().len() as i64 - value.denom().to_string().len() as i64;
    if *value >= ten(digits)? {
        digits += 1;
    }
    Some(digits)
}

impl Context {
    fn int_round_eval(&self, r: &Expr, digits: i64) -> Option<Number> {
        // EvalfMixin's Sage compatibility case: a Number evaluated at one
        // digit is evaluated at two digits and then rounded in decimal.
        if digits == 1 && r.as_number().is_some() {
            let rv = self.int_round_eval(r, 2)?;
            if rv.is_zero() {
                return Some(rv);
            }
            let places = 1 - magnitude(&rv.exact_value().abs())?;
            return self.expr_round_for_int(&self.number(rv), places);
        }
        match self.evalf(r, digits, &super::super::evalf::EvalfOptions::default()) {
            Ok(value) => value.as_number().cloned(),
            Err(super::super::evalf::EvalfError::Value(message)) => {
                crate::build::defer_error(crate::Error::InvalidArgument(message));
                None
            }
            Err(_) => None,
        }
    }

    pub(super) fn expr_int_round(&self, r: &Expr) -> Option<Number> {
        self.expr_int_round_at(r, 2)
    }

    pub(super) fn expr_int_round_at(&self, r: &Expr, places: i64) -> Option<Number> {
        // Expr.round validates non-atomic numeric expressions with n(2)
        // before consulting their real/imaginary assumptions. A numeric
        // exception here is not int's catchable conversion TypeError.
        let approx = match self.evalf(r, 2, &super::super::evalf::EvalfOptions::default()) {
            Ok(value) => value,
            Err(super::super::evalf::EvalfError::Value(message)) => {
                crate::build::defer_error(crate::Error::InvalidArgument(message));
                return None;
            }
            Err(_) => return None,
        };
        if !crate::build::numeric_construction::is_number_class(&approx)
            && self.pure_complex(&approx).is_none()
        {
            return None;
        }
        self.expr_round_for_int(r, places)
    }

    fn expr_round_for_int(&self, r: &Expr, places: i64) -> Option<Number> {
        crate::recursion::nested_or(|| None, || self.expr_round_for_int_guarded(r, places))
    }

    fn expr_round_for_int_guarded(&self, r: &Expr, places: i64) -> Option<Number> {
        // Atomic illegal numbers round to themselves. __int__ rejects the
        // resulting nonfinite Number with its catchable TypeError; unlike
        // a non-atomic expression they never enter _mag.
        if matches!(
            r.node(),
            crate::expr::Node::Special(
                crate::Special::NaN
                    | crate::Special::Infinity
                    | crate::Special::NegativeInfinity
                    | crate::Special::ComplexInfinity
            )
        ) {
            return None;
        }
        // Master separates _round_real from round: unknown realness first
        // tries numerical real rounding, rather than recursively retrying
        // an unchanged real component. The latter can recurse through gamma
        // assumptions even when numerical evaluation is already available.
        let realness = crate::assume::facts(r).extended_real();
        if realness == Some(true) {
            return self.expr_round_real_for_int(r, places);
        }
        if realness.is_none() {
            if let Some(value) = self.expr_round_real_for_int(r, places) {
                return Some(value);
            }
            // Only a failed real conversion permits the complex fallback;
            // concrete numerical errors must retain their original identity.
            if let Some(error) = crate::build::take_deferred_error() {
                crate::build::defer_error(error);
                return None;
            }
        }
        let (re, im) = self.as_real_imag(r, true, None)?;
        if !self.expr_round_real_for_int(&im, places)?.is_zero() {
            return None;
        }
        self.expr_round_real_for_int(&re, places)
    }

    fn expr_round_real_for_int(&self, r: &Expr, places: i64) -> Option<Number> {
        // _mag first takes abs(x.n()), not the unmodified complex
        // approximation. NaN and infinity retry via the missing _mpf_
        // attribute after Python log10/ceil fail.
        let value = self
            .evalf(r, 15, &super::super::evalf::EvalfOptions::default())
            .ok()?;
        let absolute = self.func_(crate::Func::Abs, vec![value]);
        if let crate::expr::Node::Special(s @ (crate::Special::NaN | crate::Special::Infinity)) =
            absolute.node()
        {
            let class = if *s == crate::Special::NaN {
                "NaN"
            } else {
                "Infinity"
            };
            crate::build::defer_error(crate::Error::Attribute(format!(
                "'{class}' object has no attribute '_mpf_'",
            )));
            return None;
        }
        let approx = absolute.as_number()?.exact_value().abs();
        if approx.is_zero() {
            return Some(Number::zero());
        }
        let digits = magnitude(&approx)?;
        let max_prec = crate::traverse::post_order(std::slice::from_ref(r))
            .iter()
            .filter_map(|e| match e.as_number() {
                Some(Number::Float(f)) => Some(f.prec()),
                _ => None,
            })
            .max();
        let mut allow = digits + places;
        let dps = if let Some(prec) = max_prec {
            let dps = crate::prec_to_dps(prec);
            allow = allow.min(dps);
            dps
        } else {
            allow.max(15)
        };
        let shift = dps - digits;
        let scale = ten(shift)?;
        let xf = self
            .int_round_eval(r, dps + 1)?
            .mul(&number(scale.clone()))?;
        let mut xi = xf.exact_value().trunc().to_integer();
        // Use the already evaluated scaled number, as _round_real does;
        // asking the original expression's sign can re-enter assumptions.
        let sign = if xf.is_positive() { 1 } else { -1 };
        let difference = xf.add(&Number::Integer(Integer::from_big(-xi.clone())))?;
        let diff = self
            .int_round_eval(&self.number(difference), 1)?
            .exact_value()
            * BigInt::from(sign);
        // Expr.round compares this 1-digit Float with Python's 0.5
        // using structural equality, not equal_valued. A 7-bit Float
        // is not equal to a 53-bit Float even at the exact same value,
        // so its `elif dif2 == .5` branch is not taken.
        if diff > BigRational::new(1.into(), 2.into()) {
            xi += sign;
        }
        // Python round(xi, 2-shift), then restore the decimal scale.
        let ip = places - shift;
        let xr = if ip < 0 {
            let unit = ten(-ip)?.to_integer();
            nearest(&BigRational::new(xi, unit.clone())) * unit
        } else {
            xi
        };
        let rounded = BigRational::from_integer(xr) / scale;
        if rounded.is_integer() {
            return Some(as_float(rounded, dps));
        }
        if allow == 0 && self.is_gt(&self.number(number(rounded.clone())), r) == Some(true) {
            allow += 1;
        }
        Some(as_float(rounded, allow))
    }
}
