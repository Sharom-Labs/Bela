//! `clear_coefficients(expr, rhs)` (`sympy.simplify.simplify`), which
//! `Basic.compare`'s `is_eq` and the Diophantine solvers use.

use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::number::Number;

impl Context {
    /// `clear_coefficients(expr, rhs)` (`sympy.simplify.simplify`): `expr`
    /// with its additive and multiplicative coefficients moved to `rhs`,
    /// leading sign positive. Also used by `is_eq`.
    pub fn clear_coefficients(&self, e: &Expr, rhs: &Expr) -> Result<(Expr, Expr)> {
        let free = !self.free_symbols(e).is_empty();
        if matches!(
            e.as_number(),
            Some(Number::Integer(_) | Number::Rational(_))
        ) {
            return Ok((self.zero(), self.sub_(rhs, e)));
        }
        let mut expr = e.clone();
        let mut rhs = rhs.clone();
        let mut was: Option<Expr> = None;
        while !expr.is_zero() && was.as_ref() != Some(&expr) {
            was = Some(expr.clone());
            let (m, rest) = if free {
                self.as_content_primitive(&expr, true)
            } else {
                let ft = self.factor_terms(&expr, false, false, true);
                let (c, r) = self.as_coeff_mul_rational(&ft);
                (c.expr(self), r)
            };
            rhs = self.div_(&rhs, &m);
            let (c, rest) = self.as_coeff_add_rat(&rest);
            expr = rest;
            rhs = self.sub_(&rhs, &c);
        }
        let mut expr = self.signsimp(&expr, false);
        if self.could_extract_minus_sign(&expr) {
            expr = self.neg_(&expr);
            rhs = self.neg_(&rhs);
        }
        Ok((expr, rhs))
    }

    /// `e.as_coeff_Add(rational=True)`.
    fn as_coeff_add_rat(&self, e: &Expr) -> (Expr, Expr) {
        let (c, rest) = self.as_coeff_add(e);
        if c.is_rational() {
            (c.expr(self), rest)
        } else {
            (self.zero(), e.clone())
        }
    }
}
