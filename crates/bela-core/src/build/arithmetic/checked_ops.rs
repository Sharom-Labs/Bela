use super::*;
use crate::dimension::units::{
    coherent, function_arguments, power_dimension, product_dimension, product_kind, quantity_kind,
    sum_dimension, temperature_class,
};

impl Context {
    #[inline]
    fn check_unit_operands(&self, args: &[Expr]) -> Result<bool> {
        let mut has_units = false;
        for e in args {
            self.check(e)?;
            has_units |= e.has_units();
        }
        Ok(has_units)
    }

    /// A scalar operator at the native expression boundary. Formula
    /// callbacks hold the syntax so cancellations cannot erase a pole.
    pub fn native_binary(&self, op: char, a: &Expr, b: &Expr) -> Result<Expr> {
        if !crate::parameters::evaluate() {
            return match op {
                '+' => self.add_unevaluated(vec![a.clone(), b.clone()]),
                '-' => {
                    let neg = self.mul_unevaluated(vec![self.integer(-1), b.clone()])?;
                    self.add_unevaluated(vec![a.clone(), neg])
                }
                '*' => self.mul_unevaluated(vec![a.clone(), b.clone()]),
                '/' => {
                    let inv = self.pow_unevaluated(b, &self.integer(-1))?;
                    self.mul_unevaluated(vec![a.clone(), inv])
                }
                '^' => self.pow_unevaluated(a, b),
                _ => unreachable!("not a scalar operator"),
            };
        }
        match op {
            '+' => self.add([a.clone(), b.clone()]),
            '-' => self.sub(a, b),
            '*' => self.mul([a.clone(), b.clone()]),
            '/' => self.div(a, b),
            '^' => self.pow(a, b),
            _ => unreachable!("not a scalar operator"),
        }
    }

    /// `Add(*args)`.
    pub fn add(&self, args: impl IntoIterator<Item = Expr>) -> Result<Expr> {
        let args: Vec<Expr> = args.into_iter().collect();
        if self.check_unit_operands(&args)? {
            let args: Vec<_> = args.iter().map(|e| coherent(e).clone()).collect();
            let d = sum_dimension(&args)?;
            let result = crate::ext::required::checked(self.add_(args.clone()))?;
            return Ok(
                if !result.has_units()
                    && (d.powers().is_some()
                        || args.iter().any(|e| quantity_kind(e) == Some("angle")))
                {
                    self.raw_add(args)
                } else {
                    result
                },
            );
        }
        crate::ext::required::checked(self.add_(args))
    }

    /// `Mul(*args)`.
    pub fn mul(&self, args: impl IntoIterator<Item = Expr>) -> Result<Expr> {
        let args: Vec<Expr> = args.into_iter().collect();
        if self.check_unit_operands(&args)? {
            let args: Vec<_> = args.iter().map(|e| coherent(e).clone()).collect();
            let d = product_dimension(&args)?;
            let result = crate::ext::required::checked(self.mul_(args.clone()))?;
            return Ok(
                if !result.has_units()
                    && (d.powers().is_some() || product_kind(&args) == Some("angle"))
                {
                    self.raw_mul(args)
                } else {
                    result
                },
            );
        }
        crate::ext::required::checked(self.mul_(args))
    }

    /// `Pow(base, exp)`.
    pub fn pow(&self, base: &Expr, exp: &Expr) -> Result<Expr> {
        self.check_all([base, exp])?;
        if base.has_units() || exp.has_units() {
            let (base, exp) = (coherent(base), coherent(exp));
            let d = power_dimension(base, exp)?;
            let result = crate::ext::required::checked(self.pow_(base, exp))?;
            return Ok(if !result.has_units() && d.powers().is_some() {
                self.raw_pow(base, exp)
            } else {
                result
            });
        }
        crate::ext::required::checked(self.pow_(base, exp))
    }

    /// `-e`.
    pub fn neg(&self, e: &Expr) -> Result<Expr> {
        if e.has_units() {
            return self.mul([self.integer(-1), e.clone()]);
        }
        self.check(e)?;
        crate::ext::required::checked(self.neg_(e))
    }

    /// `a - b`.
    pub fn sub(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.check_all([a, b])?;
        if a.has_units() || b.has_units() {
            let difference =
                temperature_class(a) == Some(true) && temperature_class(b) == Some(true);
            let result = self.add([a.clone(), self.neg(b)?])?;
            return if difference {
                self.mark_temperature_difference(result)
            } else {
                Ok(result)
            };
        }
        crate::ext::required::checked(self.sub_(a, b))
    }

    /// `a / b`.
    pub fn div(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        self.check_all([a, b])?;
        if a.has_units() || b.has_units() {
            return self.mul([a.clone(), self.pow(b, &self.integer(-1))?]);
        }
        // `Float.__truediv__`: mpmath's division by a zero Float (one that
        // is `!= 0`, unlike the Integer zero).
        if let (Some(Number::Float(_)), Some(Number::Float(z))) = (a.as_number(), b.as_number())
            && z.is_zero()
        {
            return Err(Error::ZeroDivision("float division by zero".into()));
        }
        // `Rational._new(0, 0)` under `seterr(divide=True)`.
        if b.is_zero() && a.is_zero() && divide_raises() {
            let rational = |e: &Expr| {
                matches!(
                    e.as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                )
            };
            if rational(a) && rational(b) {
                return Err(Error::InvalidArgument("Indeterminate 0/0".into()));
            }
        }
        crate::ext::required::checked(self.div_(a, b))
    }

    /// `sqrt(e)`, which is `Pow(e, 1/2)`.
    pub fn sqrt(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        if e.has_units() {
            return self.pow(e, &self.half());
        }
        crate::ext::required::checked(self.pow_(e, &self.rat(Integer::ONE, Integer::Small(2))))
    }

    /// Apply a built-in function, as SymPy's `f(*args)`.
    pub fn func(&self, f: Func, args: &[Expr]) -> Result<Expr> {
        if f == Func::Heaviside && args.len() == 1 {
            return self.func(f, &[args[0].clone(), self.half()]);
        }
        if args.len() < f.arity() || args.len() > f.max_arity() {
            return Err(Error::Arity {
                func: f,
                expected: f.arity(),
                got: args.len(),
            });
        }
        let args = if self.check_unit_operands(args)? {
            function_arguments(self, f, args)?
        } else {
            args.to_vec()
        };
        // Every error slot is empty while `error_maybe_pending` is clear
        // (one thread-local test instead of taking each slot).
        if bela_mp::mpf::error_maybe_pending() {
            let _ = func::take_eval_error();
        }
        let r = self.func_(f, args);
        if !bela_mp::mpf::error_maybe_pending() {
            return Ok(r);
        }
        let evaluation_error = func::take_eval_error();
        // A numerical assumption handler can fail before a later argument
        // check does. Preserve that first exception instead of discarding it
        // in favour of the secondary validation error.
        match take_deferred_error().or(evaluation_error) {
            Some(error) => Err(error),
            None => Ok(r),
        }
    }
}
