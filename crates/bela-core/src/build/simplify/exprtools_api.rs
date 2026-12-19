//! `sympy.core.exprtools`' helpers that SymPy exposes: `decompose_power`,
//! `_monotonic_sign`, `_gcd_terms`, `sub_pre`, and `_mexpand`
//! (`sympy.core.function`).

use crate::error::Result;
use crate::expr::{Context, Expr, Node};
use crate::number::Integer;

impl Context {
    /// Rational-exponent decomposition using the existing power/coefficient rules.
    pub fn decompose_power_rat_pub(&self, e: &Expr) -> Result<(Expr, Expr)> {
        self.check(e)?;
        let (b, x) = self.as_base_exp(e);
        if x.as_number().and_then(crate::Number::as_fraction).is_some() {
            return Ok((b, x));
        }
        let (coef, rest) = self.as_coeff_mul_rational(&x);
        Ok((self.pow(&b, &rest)?, coef.expr(self)))
    }

    /// The existing continued-fraction limiter, for a rational receiver.
    pub fn rational_limit_denominator(&self, e: &Expr, max: &Integer) -> Result<Expr> {
        self.check(e)?;
        let (p, q) = e
            .as_number()
            .and_then(crate::Number::as_fraction)
            .ok_or_else(|| crate::Error::Type("expected a Rational".into()))?;
        let (p, q) =
            bela_ntheory::rational::limit_denominator(&p.to_big(), &q.to_big(), &max.to_big());
        self.rational(Integer::from_big(p), Integer::from_big(q))
    }

    /// `decompose_power(expr)`: `expr` as `base**e` with an integer `e`.
    pub fn decompose_power_pub(&self, e: &Expr) -> Result<(Expr, Integer)> {
        self.check(e)?;
        Ok(self.decompose_power(e))
    }

    /// `_monotonic_sign(e)`: a value of the sign `e` takes at its extremum
    /// (`2` for a prime, `1 + p` positive for a positive `p`), or None.
    pub fn monotonic_sign(&self, e: &Expr) -> Result<Option<Expr>> {
        self.check(e)?;
        Ok(crate::assume::monotonic_sign(e))
    }

    /// `_mexpand(expr, recursive)`: `expand_mul(expand_multinomial(expr))`,
    /// repeated until it no longer changes with `recursive`.
    pub fn mexpand_pub(&self, e: &Expr, recursive: bool) -> Result<Expr> {
        self.check(e)?;
        let mut expr = self.mexpand_(e);
        if recursive {
            let mut was = e.clone();
            while was != expr {
                was = expr.clone();
                expr = self.mexpand_(&expr);
            }
        }
        Ok(expr)
    }

    /// `_gcd_terms(terms, isprimitive, fraction)`: `(cont, numer, denom)`,
    /// the terms' common content, the sum of their remainders over the
    /// common denominator `denom` (with `fraction`), and with
    /// `isprimitive` False, the sum's numeric content moved into `cont`.
    pub fn gcd_terms_parts(
        &self,
        terms: &[Expr],
        isprimitive: bool,
        fraction: bool,
    ) -> Result<(Expr, Expr, Expr)> {
        self.check_all(terms)?;
        let (mut cont, mut numer, denom) = self.gcd_terms_unmasked_pub(terms, fraction);
        if !isprimitive && matches!(numer.node(), Node::Add(_)) {
            let (c, p) = self.primitive(&numer);
            cont = self.mul_(vec![cont, self.number(c)]);
            numer = p;
        }
        Ok((cont, numer, denom))
    }

    /// `cse_opts.sub_pre(e)`: each sum `y - x` from which -1 can be
    /// extracted as `-(x - y)`, an unevaluated product.
    pub fn sub_pre_pub(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        Ok(self.sub_pre(e))
    }

    /// `cse_opts.sub_post(e)`: those products made sums again.
    pub fn sub_post_pub(&self, e: &Expr) -> Result<Expr> {
        self.check(e)?;
        Ok(self.sub_post(e))
    }
}
