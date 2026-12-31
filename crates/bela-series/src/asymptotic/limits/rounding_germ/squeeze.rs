//! Limits that don't depend on a jump that can't be decided: a bounded factor
//! beside one that tends to zero, or a bounded term beside one that grows.

use super::*;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub(in crate::asymptotic::limits) fn squeezed(
    c: &Context,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<Option<Expr>> {
    if (*at != c.oo() && facts(at).real() != Some(true)) || !matches!(dir, "+" | "-") || !open(e, x)
    {
        return Ok(None);
    }
    let side = Side::new(c, x, at, dir)?;
    let found = replace(c, e, x, at, dir).and_then(|found| match found {
        // The jumps that are decided may be what shrinks or grows.
        Replaced::Partly(part) if part != *e => side.tends_to(&part),
        Replaced::Partly(part) | Replaced::All(part) => side.squeezed(&part),
    });
    match found {
        Err(err) if crate::recursion::is_recursion_error(&err) => Err(err),
        Err(Error::Foreign(err)) => Err(Error::Foreign(err)),
        value => Ok(value.unwrap_or(None)),
    }
}

/// Whether `e` has a jump, or a sign that the generic limit doesn't decide.
fn open(e: &Expr, x: &Expr) -> bool {
    jumps(e, x)
        || crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
            matches!(n.node(), Node::Func(Func::Sign, _)) && has(n, x)
        })
}

impl Side<'_> {
    /// A finite limit or a real infinity.
    fn settled(&self, value: Option<Expr>) -> Option<Expr> {
        value.filter(|v| {
            *v == self.c.oo()
                || *v == self.c.neg_oo()
                || (finite(v) == Some(true)
                    && !has_illegal(v)
                    && !crate::traverse::any_post_order(
                        std::slice::from_ref(v),
                        crate::calculus::accumbounds::is_accum,
                    ))
        })
    }
    pub(super) fn tends_to(&self, e: &Expr) -> Result<Option<Expr>> {
        Ok(self.settled(self.limit(e)?))
    }
    /// The limit of `e` from those of its parts.
    fn squeezed(&self, e: &Expr) -> Result<Option<Expr>> {
        let Side { c, x, .. } = *self;
        let infinite = |v: &Expr| *v == c.oo() || *v == c.neg_oo();
        Ok(match e.node() {
            Node::Add(terms) => {
                let mut rest = vec![];
                for term in terms {
                    if !self.is_bounded(term)? {
                        rest.push(term.clone());
                    }
                }
                if !rest.is_empty()
                    && rest.len() < terms.len()
                    && let Some(value) = self.tends_to(&c.add_r(rest)?)?
                    && infinite(&value)
                {
                    return Ok(Some(value));
                }
                let mut sum = vec![];
                for term in terms {
                    let Some(value) = self.tends_to(term)? else {
                        return Ok(None);
                    };
                    sum.push(value);
                }
                self.settled(Some(c.add_r(sum)?))
            }
            Node::Mul(factors) => {
                let mut rest = vec![];
                for factor in factors {
                    if !self.is_bounded(factor)? {
                        rest.push(factor.clone());
                    }
                }
                let mut tends_to_zero = false;
                if rest.is_empty() {
                    // One of the bounded factors may be the one that shrinks.
                    for factor in factors {
                        let value = self.tends_to(factor)?;
                        tends_to_zero |= value.is_some_and(|v| v.is_zero());
                    }
                } else if rest.len() < factors.len() {
                    let kept = |f: &&Expr| rest.contains(f) || !open(f, x);
                    let rest = c.mul_r(factors.iter().filter(kept).cloned().collect())?;
                    tends_to_zero =
                        rest != *e && self.tends_to(&rest)?.is_some_and(|v| v.is_zero());
                }
                if tends_to_zero {
                    return Ok(Some(c.zero()));
                }
                // Factors above a positive number don't stop one that grows.
                let mut rest = vec![];
                for factor in factors {
                    if !open(factor, x) || !self.is_above_zero(factor)? {
                        rest.push(factor.clone());
                    }
                }
                if rest.is_empty() || rest.len() == factors.len() {
                    return Ok(None);
                }
                self.tends_to(&c.mul_r(rest)?)?.filter(infinite)
            }
            Node::Pow([base, power]) if !has(power, x) => {
                let shrinks = negative(power) == Some(true)
                    && self.tends_to(base)?.is_some_and(|v| infinite(&v));
                shrinks.then(|| c.zero())
            }
            Node::Pow([base, power]) => {
                let Some(power) = self.tends_to(power)?.filter(|v| !infinite(v)) else {
                    return Ok(None);
                };
                if power.is_zero() {
                    let flat = self.is_above_zero(base)? && self.is_bounded(base)?;
                    return Ok(flat.then(|| c.one()));
                }
                match self.tends_to(base)? {
                    Some(base) if !infinite(&base) && positive(&base) == Some(true) => {
                        self.settled(Some(c.pow_r(&base, &power)?))
                    }
                    _ => None,
                }
            }
            Node::Func(f @ (Func::Exp | Func::Sin | Func::Cos | Func::Atan | Func::Tanh), a) => {
                match self.tends_to(&a[0])? {
                    Some(value) => self.settled(Some(c.func_r(*f, vec![value])?)),
                    None => None,
                }
            }
            // Within 1 of the argument.
            Node::Func(Func::Floor | Func::Ceiling, a) if self.is_real(&a[0])? => {
                self.tends_to(&a[0])?.filter(infinite)
            }
            // Smaller than its divisor.
            Node::Func(Func::Mod, a) => {
                let shrinks = self.is_real(&a[0])?
                    && self.is_real(&a[1])?
                    && self.tends_to(&a[1])?.is_some_and(|v| v.is_zero());
                shrinks.then(|| c.zero())
            }
            _ => None,
        })
    }
    /// Whether a function is shown to be bounded next to the point, where it
    /// has a value. A parameter counts as a finite number.
    fn is_bounded(&self, e: &Expr) -> Result<bool> {
        use Func::*;
        let Side { x, .. } = *self;
        let all = |args: &[Expr]| -> Result<bool> {
            for a in args {
                if !self.is_bounded(a)? {
                    return Ok(false);
                }
            }
            Ok(true)
        };
        if !has(e, x) {
            return Ok(finite(e) != Some(false) && !has_illegal(e));
        }
        let bounded = match e.node() {
            Node::Add(args) | Node::Mul(args) => all(args)?,
            Node::Pow([base, power]) => self.is_bounded_power(base, power)?,
            // Also where the argument grows, if it is real.
            Node::Func(Tanh | Sech | Atan | Acot | Erf | Erfc | Sign | Frac, args) => {
                self.is_real(&args[0])?
            }
            Node::Func(Sin | Cos, args) => self.is_real(&args[0])? || all(args)?,
            Node::Func(Heaviside, args) => self.is_real(&args[0])? && all(&args[1..])?,
            Node::Func(Mod, args) => {
                self.is_real(&args[0])? && self.is_real(&args[1])? && self.is_bounded(&args[1])?
            }
            Node::Func(Exp | Sinh | Cosh | Floor | Ceiling | Abs, args) => all(args)?,
            _ => false,
        };
        if bounded || open(e, x) {
            return Ok(bounded);
        }
        let value = self.tends_to(e)?;
        Ok(value.is_some_and(|v| finite(&v) == Some(true)))
    }
    fn is_bounded_power(&self, base: &Expr, power: &Expr) -> Result<bool> {
        let Side { x, .. } = *self;
        if !has(power, x) {
            let known = facts(power).real() == Some(true);
            return Ok(known
                && if facts(power).nonnegative() == Some(true) {
                    self.is_bounded(base)?
                } else {
                    self.is_above_zero(base)? && self.is_bounded(base)?
                });
        }
        if !self.is_real(power)? {
            return Ok(false);
        }
        if !has(base, x) && positive(base) == Some(true) {
            return self.is_bounded(power);
        }
        if self.is_above_zero(base)? && self.is_bounded(base)? && self.is_bounded(power)? {
            return Ok(true);
        }
        let nonnegative = self
            .range(power)?
            .is_some_and(|(low, _)| !low.is_negative())
            || self.sign(power)?.is_some_and(|s| s >= 0);
        if !nonnegative {
            return Ok(false);
        }
        // An exponent that grows needs a base of at most 1 in absolute value.
        let one = BigRational::one();
        let small = self
            .range(base)?
            .is_some_and(|(low, high)| low >= -one.clone() && high <= one);
        Ok(small || (self.is_bounded(base)? && self.is_bounded(power)?))
    }
    /// Whether a real function is shown to stay above some positive number.
    pub(super) fn is_above_zero(&self, e: &Expr) -> Result<bool> {
        if !has(e, self.x) {
            return Ok(positive(e) == Some(true));
        }
        if self.range(e)?.is_some_and(|(low, _)| low.is_positive()) {
            return Ok(true);
        }
        Ok(match e.node() {
            Node::Mul(args) => {
                for a in args {
                    if !self.is_above_zero(a)? {
                        return Ok(false);
                    }
                }
                true
            }
            Node::Pow([base, power]) => {
                self.is_real(power)?
                    && self.is_bounded(power)?
                    && self.is_above_zero(base)?
                    && self.is_bounded(base)?
            }
            Node::Func(Func::Exp, a) => self.is_real(&a[0])? && self.is_bounded(&a[0])?,
            Node::Func(Func::Cosh, a) => self.is_real(&a[0])?,
            _ => false,
        })
    }
    /// Rational bounds of a real function next to the point.
    pub(super) fn range(&self, e: &Expr) -> Result<Option<(BigRational, BigRational)>> {
        use Func::*;
        let (zero, one) = (BigRational::zero(), BigRational::one());
        if let Some(n) = e.as_number() {
            let known = finite(e) == Some(true);
            let value = n.exact_value().filter(|_| known);
            return Ok(value.map(|v| (v.clone(), v)));
        }
        Ok(match e.node() {
            Node::Add(args) => {
                let mut sum = (zero.clone(), zero);
                for a in args {
                    let Some((low, high)) = self.range(a)? else {
                        return Ok(None);
                    };
                    sum = (sum.0 + low, sum.1 + high);
                }
                Some(sum)
            }
            Node::Mul(args) => {
                let mut product = (one.clone(), one);
                for a in args {
                    let Some((low, high)) = self.range(a)? else {
                        return Ok(None);
                    };
                    let ends = [
                        &product.0 * &low,
                        &product.0 * &high,
                        &product.1 * &low,
                        &product.1 * &high,
                    ];
                    let least = ends.iter().min().expect("four ends").clone();
                    product = (least, ends.into_iter().max().expect("four ends"));
                }
                Some(product)
            }
            Node::Pow([base, power]) => {
                let power = power.as_number().and_then(|n| n.exact_value()?.to_i32());
                match (self.range(base)?, power) {
                    (Some((low, high)), Some(n @ 1..=8))
                        if facts(&e.args()[1]).integer() == Some(true) =>
                    {
                        let (low, high) = if n % 2 == 1 || !low.is_negative() {
                            (low, high)
                        } else {
                            (zero, high.abs().max(low.abs()))
                        };
                        Some((low.pow(n), high.pow(n)))
                    }
                    _ => None,
                }
            }
            Node::Func(Sin | Cos | Tanh | Sign, a) if self.is_real(&a[0])? => {
                Some((-one.clone(), one))
            }
            Node::Func(Frac, a) if self.is_real(&a[0])? => Some((zero, one)),
            Node::Func(Heaviside, a) if self.is_real(&a[0])? => match a.get(1) {
                None => Some((zero, one)),
                Some(middle) => self
                    .range(middle)?
                    .map(|(low, high)| (low.min(zero), high.max(one))),
            },
            Node::Func(Mod, a) if self.is_real(&a[0])? => match self.range(&a[1])? {
                Some((low, high)) if low.is_positive() => Some((zero, high)),
                _ => None,
            },
            Node::Func(Floor, a) => self.range(&a[0])?.map(|(l, h)| (l.floor(), h.floor())),
            Node::Func(Ceiling, a) => self.range(&a[0])?.map(|(l, h)| (l.ceil(), h.ceil())),
            Node::Func(Abs, a) => self.range(&a[0])?.map(|(low, high)| {
                let least = if low.is_positive() {
                    low.clone()
                } else if high.is_negative() {
                    -high.clone()
                } else {
                    zero
                };
                (least, low.abs().max(high.abs()))
            }),
            _ => None,
        })
    }
}
