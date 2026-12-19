//! Sums of rational functions with rational poles, by partial fractions.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

/// The largest number of leading terms added one by one.
const MAX_LEADING_TERMS: i64 = 1000;

/// `c/(k - r)**m`.
pub(crate) struct PartialFraction {
    c: Expr,
    r: Expr,
    m: i64,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SummationsDigammaContext {
    /// The sum of a rational function of `i` whose poles are all rational,
    /// for an integer `a` and `b` infinite or a symbolic integer:
    /// `c/(k - r)` sums to `c*(digamma(b + 1 - r) - digamma(a - r))`, and
    /// higher powers to differences of Hurwitz zeta functions. At `b = oo`
    /// the first coefficients must add up to 0. `None` for other terms, and
    /// when a pole is in the range.
    fn digamma_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// The partial fractions of `f`, if all its poles are rational and it
    /// has no polynomial part.
    fn rational_pole_parts(&self, f: &Expr, i: &Expr) -> Result<Option<Vec<PartialFraction>>>;
}

impl SummationsDigammaContext for crate::Context {
    fn digamma_sum(&self, f: &Expr, i: &Expr, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        let Some(from) = a.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
            return Ok(None);
        };
        let infinite = is_special(b, Special::Infinity);
        if !infinite && (b.as_number().is_some() || facts(b).integer() != Some(true))
            || self.free_symbols(f).len() != 1
        {
            return Ok(None);
        }
        let Some(parts) = self.rational_pole_parts(f, i)? else {
            return Ok(None);
        };
        let residues = self.add_(
            parts
                .iter()
                .filter(|p| p.m == 1)
                .map(|p| p.c.clone())
                .collect(),
        );
        if infinite && !residues.is_zero() {
            return Ok(None);
        }
        // Start after the last pole.
        let mut start = from;
        for p in &parts {
            let floor = self.func_(Func::Floor, vec![p.r.clone()]);
            let Some(floor) = floor.as_number().and_then(|n| n.as_integer()?.to_i64()) else {
                return Ok(None);
            };
            if facts(&p.r).integer() == Some(true) && floor >= from {
                return Ok(None);
            }
            start = start.max(floor.saturating_add(1));
        }
        if start - from > MAX_LEADING_TERMS || start != from && !infinite {
            return Ok(None);
        }
        let mut terms = vec![];
        for k in from..start {
            terms.push(self.subs_(f, i, &self.int(k))?);
        }
        let at = |p: &PartialFraction, x: Expr| -> Result<Expr> {
            let x = self.sub_(&x, &p.r);
            if p.m > 1 {
                return Ok(self.neg_(&self.func_(Func::Zeta, vec![self.int(p.m), x])));
            }
            let psi = self.func_(Func::Polygamma, vec![self.zero(), x.clone()]);
            // Gauss's formula has only square roots for these denominators.
            let short = match x.as_number() {
                Some(Number::Integer(_)) => true,
                Some(Number::Rational(q)) => {
                    matches!(q.denom().to_i64(), Some(2 | 3 | 4 | 6))
                }
                _ => false,
            };
            if short {
                self.expand_func(&psi, true)
            } else {
                Ok(psi)
            }
        };
        for p in &parts {
            let mut value = self.neg_(&at(p, self.int(start))?);
            if !infinite {
                let end = self.add_(vec![b.clone(), self.one()]);
                value = self.add_(vec![at(p, end)?, value]);
            }
            terms.push(self.mul_(vec![p.c.clone(), value]));
        }
        Ok(Some(self.expand_(&self.add_(terms))))
    }
    fn rational_pole_parts(&self, f: &Expr, i: &Expr) -> Result<Option<Vec<PartialFraction>>> {
        if self.is_expr_kind(
            f,
            std::slice::from_ref(i),
            crate::build::predicates::ExprKind::RationalFunction,
        ) != Some(true)
        {
            return Ok(None);
        }
        let mut parts = vec![];
        for t in self.make_add_args(&self.apart_or_keep(f, i)?) {
            let (_, den) = self.as_numer_denom(&t);
            if !has(&den, i) {
                return Ok(None);
            }
            let p = self.poly_new(&den, std::slice::from_ref(i), None)?;
            let (_, factors) = self.poly_factor_list(&p)?;
            let [(factor, m)] = factors.as_slice() else {
                return Ok(None);
            };
            if self.poly_degree(factor, 0) != Some(1) {
                return Ok(None);
            }
            let cs = self.poly_all_coeffs(factor)?;
            let r = self.neg_(&self.div_(&cs[1], &cs[0]));
            if !matches!(
                r.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                return Ok(None);
            }
            let m = *m as i64;
            let c = self.subs_(&t, i, &self.add_(vec![r.clone(), self.one()]))?;
            // `t` may have more of `i` in its numerator.
            let whole = self.mul_(vec![c.clone(), self.pow_(&self.sub_(i, &r), &self.int(-m))]);
            if !self.together_(&self.sub_(&t, &whole)).is_zero() {
                return Ok(None);
            }
            parts.push(PartialFraction { c, r, m });
        }
        Ok(Some(parts))
    }
}
