//! Integrands with Floats, integrated with exact numbers in their place.
//!
//! The methods compare coefficients for equality, divide polynomials, and match
//! patterns, all of which rounded numbers defeat. [`exact`] replaces each Float
//! by the simplest rational number that rounds to it
//! (`13/10` for `1.3`, `1/3` for `0.333333333333333`), and [`Decimals::rounded`]
//! turns the numbers of the exact answer back into Floats of the largest
//! precision in the integrand, as `evalf` does, except where SymPy's arithmetic
//! keeps a number exact: integers, multiples of `pi`, and exponents and orders
//! that did not come from a Float.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use crate::build::evalf::{EvalfOptions, prec_to_dps};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::number::{Float, Number};
use crate::traverse::post_order;

mod logarithms;

/// Floats with a binary exponent beyond this are left alone: their exact values
/// are long.
const LARGEST_EXPONENT: i64 = 4096;
/// Digits evaluated beyond those of the answer.
const GUARD_DIGITS: i64 = 5;

/// The work a method may take on the exact form of an integrand with Floats,
/// whose fractions may be long, before it runs on the Floats themselves.
pub(crate) const WORK: u64 = 4_000_000;

std::thread_local! {
    /// Whether Floats stay in the integrand.
    pub(crate) static KEPT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f` on Floats as they are, without exact numbers in their place.
pub(crate) fn as_they_are<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            KEPT.set(self.0);
        }
    }
    let _restore = Restore(KEPT.replace(true));
    f()
}

/// An integrand with rational numbers for its Floats.
pub(crate) struct Decimals {
    /// Without the [`coefficient`](Self::coefficient).
    pub exact: Expr,
    /// The factors with a symbol, but free of the variable of integration: as
    /// they were.
    coefficient: Expr,
    /// The constants with symbols, such as `m**(-1/5)`, and what they were.
    constants: Vec<(Expr, Expr)>,
    /// The Floats with integer values.
    integers: Vec<BigInt>,
    variable: Option<Expr>,
    /// The largest precision of the Floats, in bits.
    precision: i64,
    /// Whether an exponent or the order of a function has a Float.
    in_exponents: bool,
}

fn as_float(e: &Expr) -> Option<&Float> {
    match e.as_number() {
        Some(Number::Float(f)) => Some(f),
        _ => None,
    }
}

pub(crate) fn has_float(e: &Expr) -> bool {
    crate::has_node(e, |n| as_float(n).is_some())
}

/// The number 1 as a Float of the largest precision of those in `e`.
pub(crate) fn float_one(c: &Context, e: &Expr) -> Expr {
    let precision = post_order(std::slice::from_ref(e))
        .iter()
        .filter_map(|n| as_float(n).map(Float::prec))
        .max();
    let one = Number::Integer(1.into()).to_float(precision.unwrap_or(53));
    c.number(Number::Float(one))
}

/// The fraction with the smallest denominator strictly between two positive
/// numbers, by their continued fractions.
fn simplest_between(low: &BigRational, high: &BigRational) -> BigRational {
    let floor = low.floor();
    let next = &floor + BigRational::one();
    if next < *high {
        return next;
    }
    if floor == *low {
        // Between an integer and at most the next one.
        let gap = (high - &floor).recip().floor() + BigRational::one();
        return floor + gap.recip();
    }
    floor.clone() + simplest_between(&(high - &floor).recip(), &(low - &floor).recip()).recip()
}

/// The binary exponent of a number, `None` for zero.
fn magnitude(f: &Float) -> Option<i64> {
    let f = f.mpf();
    if f.is_zero() {
        return None;
    }
    f.exp.to_i64()?.checked_add(f.bc)
}

/// The decimal number with the fewest digits strictly between two positive
/// numbers, if it has no more digits than a Float of their size keeps.
fn shortest_between(
    low: &BigRational,
    high: &BigRational,
    magnitude: i64,
    digits: i64,
) -> Option<BigRational> {
    let ten = BigRational::from_integer(10.into());
    let before_point = (magnitude as f64 * std::f64::consts::LOG10_2).floor() as i64;
    (-before_point..digits - before_point).find_map(|places| {
        let scale = num_traits::pow(ten.clone(), places.unsigned_abs() as usize);
        let scale = if places < 0 { scale.recip() } else { scale };
        let near = (low * &scale).ceil() / scale;
        (near > *low && near < *high).then_some(near)
    })
}

/// The number that `f` was written as: the shortest decimal number that rounds
/// to it, or else the fraction with the smallest denominator (1/3). `None` for a
/// very large or very small one.
fn rational(f: &Float) -> Option<BigRational> {
    if !f.mpf().is_zero() && magnitude(f)?.abs() > LARGEST_EXPONENT {
        return None;
    }
    let exact = f.to_big_rational()?;
    let digits = |n: &BigRational| n.numer().bits() as i64;
    if exact.is_integer() && digits(&exact) <= f.prec() {
        return Some(exact);
    }
    let size = exact.abs();
    // Half a unit in the last place, and a quarter below a power of two, where
    // the numbers are closer.
    let exponent = size.numer().bits() as i64 - size.denom().bits() as i64;
    let power = |n: i64| {
        let p = BigRational::from_integer(BigInt::one() << n.unsigned_abs());
        if n < 0 { p.recip() } else { p }
    };
    let half = power(exponent - f.prec());
    let below = if size.numer().is_one() {
        power(exponent - f.prec() - 1)
    } else {
        half.clone()
    };
    let (low, high) = (&size - &below, &size + &half);
    let near = shortest_between(&low, &high, magnitude(f)?, prec_to_dps(f.prec()))
        .unwrap_or_else(|| simplest_between(&low, &high));
    let near = if exact.is_negative() { -near } else { near };
    let same = Number::from_big_rational(near.clone()).to_float(f.prec());
    Some(if same.mpf() == f.mpf() { near } else { exact })
}

/// How many arguments of a function, from the first, are orders or parameters
/// and not points: the 2 in `polylog(2, x)`.
fn orders(f: Func) -> usize {
    use Func::*;
    match f {
        Polylog | Expint | Lowergamma | Uppergamma | Polygamma | Besselj | Bessely | Besseli
        | Besselk => 1,
        Hyper => 2,
        _ => 0,
    }
}

/// The integrand `f` with rational numbers for its Floats; `None` without any,
/// when one cannot be replaced, or when no method decides anything by them.
pub(crate) fn exact(c: &Context, f: &Expr, x: &Expr) -> Option<Decimals> {
    if KEPT.get() || !has_float(f) || is_laurent(f, x) || is_power_of_linear(f, x) {
        return None;
    }
    let (coefficient, rest): (Vec<Expr>, Vec<Expr>) = match f.node() {
        Node::Mul(factors) => factors
            .iter()
            .cloned()
            .partition(|t| !crate::has(t, x) && t.as_number().is_none()),
        _ => (vec![], vec![f.clone()]),
    };
    let mut decimals = replaced(c, &c.mul_(rest), Some(x))?;
    decimals.coefficient = c.mul_(coefficient);
    Some(decimals)
}

/// [`exact`] for a whole expression, such as an integral with limits.
pub(crate) fn exact_whole(c: &Context, e: &Expr) -> Option<Decimals> {
    (!KEPT.get() && has_float(e)).then(|| replaced(c, e, None))?
}

fn replaced(c: &Context, e: &Expr, x: Option<&Expr>) -> Option<Decimals> {
    let mut known: ExprMap<Expr> = ExprMap::default();
    let mut integers = Vec::new();
    let mut precision = 0;
    let mut in_exponents = false;
    for n in post_order(std::slice::from_ref(e)) {
        if let Some(float) = as_float(&n) {
            // A Float of one bit is a zero of unknown size.
            if float.prec() <= 1 {
                return None;
            }
            precision = precision.max(float.prec());
            let number = rational(float)?;
            if number.is_integer() {
                integers.push(number.numer().abs());
            }
            known.insert(n, c.number(Number::from_big_rational(number)));
            continue;
        }
        in_exponents |= match n.node() {
            Node::Pow([base, power]) => {
                x.map_or(!c.free_symbols(base).is_empty(), |x| crate::has(base, x))
                    && has_float(power)
            }
            Node::Func(g, a) => a.iter().take(orders(*g)).any(has_float),
            _ => false,
        };
    }
    let exact = if known.is_empty() {
        e.clone()
    } else {
        let exact = crate::subs::xreplace(std::slice::from_ref(e), &known)
            .ok()
            .and_then(|mut e| e.pop());
        let failed = crate::build::take_pending_error().is_some();
        // Not one with a zero denominator or an infinite coefficient now, though
        // limits may be infinite.
        exact.filter(|new| {
            !failed && (!crate::undefined(new) || crate::undefined(e)) && !has_float(new)
        })?
    };
    let mut constants = Vec::new();
    if let Some(x) = x {
        for n in post_order(std::slice::from_ref(e)) {
            if !crate::has(&n, x) && has_float(&n) && !c.free_symbols(&n).is_empty() {
                let exact = crate::subs::xreplace(std::slice::from_ref(&n), &known);
                constants.push((exact.ok()?.pop()?, n));
            }
        }
    }
    Some(Decimals {
        exact,
        coefficient: c.one(),
        variable: x.cloned(),
        constants,
        integers,
        precision,
        in_exponents,
    })
}

fn is_unit(n: &Number) -> bool {
    matches!(n, Number::Integer(n) if n.to_i64().is_some_and(|n| n.abs() == 1))
}

fn integer(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(Number::Integer(n)) => n.to_i64(),
        _ => None,
    }
}

/// A sum of integer powers of `x`, which every method integrates term by term
/// without a decision, and with one rounding for each.
fn is_laurent(f: &Expr, x: &Expr) -> bool {
    if f == x || !crate::has(f, x) {
        return true;
    }
    match f.node() {
        Node::Add(a) | Node::Mul(a) => a.iter().all(|e| is_laurent(e, x)),
        Node::Pow([b, e]) => integer(e).is_some_and(|n| b == x || n >= 0 && is_laurent(b, x)),
        _ => false,
    }
}

/// `(a*x + b)**n` for a number `n`, and `a` and `b` without Floats.
fn is_power_of_linear(f: &Expr, x: &Expr) -> bool {
    let linear = |e: &Expr| {
        let multiple = |e: &Expr| match e.node() {
            Node::Mul(t) => t.contains(x) && t.iter().all(|t| t == x || !crate::has(t, x)),
            _ => e == x,
        };
        match e.node() {
            Node::Add(t) => t.iter().filter(|t| crate::has(t, x)).all(multiple),
            _ => multiple(e),
        }
    };
    matches!(f.node(), Node::Pow([b, e]) if e.as_number().is_some() && !has_float(b) && linear(b))
}

impl Decimals {
    /// The exact answer `e` with Floats for its numbers, `None` when one has no
    /// value.
    pub(crate) fn rounded(&self, c: &Context, e: &Expr) -> Option<Expr> {
        if self.precision == 0 {
            // Only the coefficient has Floats.
            return Some(e.clone());
        }
        let e = &self.variable.as_ref().map_or_else(
            || e.clone(),
            |x| logarithms::with_sums_of_integrand(c, &self.exact, x, e),
        );
        let mut known: ExprMap<Expr> = self.constants.iter().cloned().collect();
        let result = self.round(c, e, &mut known);
        let failed = crate::build::take_pending_error().is_some();
        let result = result.filter(|r| !failed && !crate::undefined(r))?;
        Some(plain_conditions(c, &result))
    }

    /// The answer for the whole integrand from the one without its coefficient.
    pub(crate) fn whole(&self, c: &Context, rounded: Expr) -> Expr {
        c.mul_(vec![self.coefficient.clone(), rounded])
    }

    /// Whether the Floats have as many digits as the numerical check compares.
    pub(crate) fn can_be_checked(&self) -> bool {
        self.precision == 0 || self.precision >= 40
    }

    fn round(&self, c: &Context, e: &Expr, known: &mut ExprMap<Expr>) -> Option<Expr> {
        if let Some(r) = known.get(e) {
            return Some(r.clone());
        }
        let result = crate::recursion::nested(|| self.round_node(c, e, known)).ok()??;
        known.insert(e.clone(), result.clone());
        Some(result)
    }

    fn round_node(&self, c: &Context, e: &Expr, known: &mut ExprMap<Expr>) -> Option<Expr> {
        if let Some(n) = e.as_number() {
            return Some(if self.stays(n) {
                e.clone()
            } else {
                c.number(Number::Float(n.to_float(self.precision)))
            });
        }
        if e.args().is_empty() {
            return Some(e.clone());
        }
        match e.node() {
            // A sum over the roots of an exact polynomial.
            Node::Compound(Compound::RootSum, _) => return Some(e.clone()),
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..)
                if c.free_symbols(e).is_empty() =>
            {
                return self.constant(c, e);
            }
            // The constants together, since they may cancel.
            Node::Add(terms) => {
                let (numbers, mut others): (Vec<Expr>, Vec<Expr>) = terms
                    .iter()
                    .cloned()
                    .partition(|t| c.free_symbols(t).is_empty() && !exact_constant(t));
                if numbers.len() > 1 {
                    for t in &mut others {
                        *t = self.round(c, t, known)?;
                    }
                    others.push(self.value(c, &c.add_(numbers))?);
                    return Some(self.evened(c, others));
                }
            }
            // A number in front of a sum with fractions, or a fraction in front of
            // any, goes into it, as with Floats.
            Node::Mul(factors) => {
                if let Some(monic) = self.monic(c, factors) {
                    return self.round(c, &monic, known);
                }
                let fractional = |t: &Expr| t.as_number().is_some_and(|n| !self.stays(n));
                let fractions = factors.iter().any(|t| match t.node() {
                    Node::Add(terms) => terms.iter().any(|t| {
                        fractional(t)
                            || matches!(t.node(), Node::Mul(t) if t.iter().any(fractional))
                    }),
                    _ => false,
                });
                let fraction = |t: &Expr| {
                    fractional(t) || fractions && t.as_number().is_some_and(|n| !is_unit(n))
                };
                let sum = |t: &&Expr| matches!(t.node(), Node::Add(_));
                let mut sums = factors.iter().filter(sum);
                if let (Some(number), Some(only), None) = (
                    factors.iter().find(|t| fraction(t)),
                    sums.next(),
                    sums.next(),
                ) && let Node::Add(terms) = only.node()
                {
                    let terms = terms
                        .iter()
                        .map(|t| c.mul_(vec![number.clone(), t.clone()]));
                    let inner = self.round(c, &c.add_(terms.collect()), known)?;
                    let mut out = vec![inner];
                    for t in factors.iter().filter(|t| *t != number && *t != only) {
                        out.push(self.round(c, t, known)?);
                    }
                    return Some(c.mul_(out));
                }
            }
            Node::Pow([base, power]) => {
                let base = self.round(c, base, known)?;
                // Not the `13*x/10` in `2**(13*x/10)`.
                let keep = !self.in_exponents
                    && (power.as_number().is_some() || !c.free_symbols(&base).is_empty());
                let power = if keep {
                    power.clone()
                } else {
                    self.round(c, power, known)?
                };
                return Some(c.pow_(&base, &power));
            }
            _ => (),
        }
        let keep = match e.node() {
            Node::Func(f, _) if !self.in_exponents => orders(*f),
            _ => 0,
        };
        let args = e
            .args()
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if i < keep {
                    Some(a.clone())
                } else {
                    self.round(c, a, known)
                }
            })
            .collect::<Option<Vec<_>>>()?;
        match e.node() {
            Node::Add(_) => Some(self.evened(c, args)),
            Node::Mul(_) => Some(c.mul_(args)),
            _ => c.rebuild(e.node(), args).ok(),
        }
    }

    /// The sum of rounded terms. Next to a Float in front of one term, the
    /// integers in front of the others are Floats too, but for 1 and -1:
    /// `-2.4*exp(8*x) - 12.0*exp(5*x)`.
    fn evened(&self, c: &Context, terms: Vec<Expr>) -> Expr {
        let front = |t: &Expr| match t.node() {
            Node::Mul(factors) => factors.first().and_then(Expr::as_number).cloned(),
            _ => t.as_number().cloned(),
        };
        if !terms
            .iter()
            .any(|t| matches!(front(t), Some(Number::Float(_))))
        {
            return c.add_(terms);
        }
        let float = |t: Expr| match front(&t) {
            Some(n @ Number::Integer(_)) if !is_unit(&n) => {
                let number = c.number(Number::Float(n.to_float(self.precision)));
                match t.node() {
                    Node::Mul(factors) => c.mul_(
                        std::iter::once(number)
                            .chain(factors[1..].iter().cloned())
                            .collect(),
                    ),
                    _ => number,
                }
            }
            _ => t,
        };
        c.add_(terms.into_iter().map(float).collect())
    }

    /// `10/(4*x + 6)` as `(5/2)/(x + 3/2)`: a denominator whose leading
    /// coefficient is not 1 has it moved to the number in front.
    fn monic(&self, c: &Context, factors: &[Expr]) -> Option<Expr> {
        let x = self.variable.as_ref()?;
        let number = factors.iter().position(|t| t.as_number().is_some())?;
        // The coefficient of the largest power, for a polynomial with numbers.
        let leading = |terms: &[Expr]| {
            let mut found = (0, None);
            for t in terms {
                let (coefficient, power) = match t.node() {
                    Node::Mul(t) if t.len() == 2 => (t[0].as_number()?.clone(), &t[1]),
                    Node::Number(_) => continue,
                    _ => (Number::Integer(1.into()), t),
                };
                let degree = match power.node() {
                    Node::Pow([b, n]) if b == x => integer(n).filter(|n| *n > 0)?,
                    _ if power == x => 1,
                    _ => return None,
                };
                if degree > found.0 {
                    found = (degree, Some(coefficient));
                }
            }
            found.1.filter(|n| !is_unit(n))
        };
        let (at, terms, power, coefficient) = factors.iter().enumerate().find_map(|(i, t)| {
            let Node::Pow([base, power]) = t.node() else {
                return None;
            };
            let Node::Add(terms) = base.node() else {
                return None;
            };
            integer(power).filter(|n| *n < 0)?;
            Some((i, terms, power, c.number(leading(terms)?)))
        })?;
        let over = c.pow_(&coefficient, &c.integer(-1));
        let base = terms.iter().map(|t| c.mul_(vec![over.clone(), t.clone()]));
        let mut out = factors.to_vec();
        out[at] = c.pow_(&c.add_(base.collect()), power);
        out[number] = c.mul_(vec![factors[number].clone(), c.pow_(&coefficient, power)]);
        Some(c.mul_(out))
    }

    /// Whether a number of the answer stays exact: an integer, unless it is one
    /// of the Floats or has more digits than they.
    fn stays(&self, n: &Number) -> bool {
        match n {
            Number::Integer(n) => {
                let n = n.to_big().abs();
                n.bits() as i64 <= self.precision && (n.is_one() || !self.integers.contains(&n))
            }
            _ => false,
        }
    }

    /// An expression without symbols: its value, but `pi`, `I`, and the like
    /// stay factors, and what has no other numbers than integers stays exact.
    fn constant(&self, c: &Context, e: &Expr) -> Option<Expr> {
        if exact_constant(e) {
            return Some(e.clone());
        }
        let Node::Mul(factors) = e.node() else {
            return self.value(c, e);
        };
        let (kept, numbers): (Vec<Expr>, Vec<Expr>) =
            factors.iter().cloned().partition(exact_factor);
        let value = self.value(c, &c.mul_(numbers))?;
        Some(c.mul_(kept.into_iter().chain([value]).collect()))
    }

    /// The value of a constant. `evalf` is not told to drop small parts: it does
    /// so inside of `e` too, where `10**40*10**(-40)` becomes 0.
    fn value(&self, c: &Context, e: &Expr) -> Option<Expr> {
        let digits = prec_to_dps(self.precision) + GUARD_DIGITS;
        let value = c.evalf(e, digits, &EvalfOptions::default()).ok()?;
        let (re, im) = c.as_real_imag(&value, true, None)?;
        let part = |e: &Expr| match e.as_number()? {
            Number::Float(f) => Some(f.clone()),
            n => Some(n.to_float(self.precision)),
        };
        let (re, im) = (part(&re)?, part(&im)?);
        // Not a part without correct digits, or lost next to the other one.
        let whole = magnitude(&re).max(magnitude(&im));
        let kept = |f: &Float| {
            let there = |m: i64, whole: i64| m > whole.saturating_sub(self.precision);
            f.prec() > 1 && magnitude(f).zip(whole).is_some_and(|(m, w)| there(m, w))
        };
        let number = |f: &Float| {
            let f = Number::Float(f.clone()).to_float(self.precision);
            c.number(Number::Float(f))
        };
        let mut parts = Vec::new();
        if kept(&re) {
            parts.push(number(&re));
        }
        if kept(&im) {
            parts.push(c.mul_(vec![number(&im), c.imaginary_unit()]));
        }
        Some(c.add_(parts))
    }
}

/// Whether `e` is a constant that SymPy's Floats leave as it is: `pi`, `I`, or a
/// power of such a one.
fn exact_factor(e: &Expr) -> bool {
    match e.node() {
        Node::Special(
            Special::Pi
            | Special::E
            | Special::EulerGamma
            | Special::GoldenRatio
            | Special::Catalan,
        )
        | Node::Special(Special::ImaginaryUnit) => true,
        Node::Pow([base, power]) => exact_factor(base) && power.as_number().is_some(),
        Node::Func(Func::Exp, a) => matches!(a[0].as_number(), Some(Number::Integer(_))),
        _ => false,
    }
}

/// Whether `e` has no numbers but [`exact_factor`]s and integers, multiplied.
fn exact_constant(e: &Expr) -> bool {
    match e.node() {
        Node::Mul(factors) => factors.iter().all(|f| {
            exact_factor(f)
                || matches!(f.as_number(), Some(Number::Integer(n)) if n.to_i64().is_some())
        }),
        _ => exact_factor(e),
    }
}

/// `e` with rational numbers for its Floats, where that is possible.
pub(crate) fn without_floats(c: &Context, e: &Expr) -> Expr {
    replaced(c, e, None).map_or_else(|| e.clone(), |d| d.exact)
}

/// `e` with the conditions `a != 0` and `a = 0` on a product `a` reduced to the
/// factors that can be zero.
pub(crate) fn plain_conditions(c: &Context, e: &Expr) -> Expr {
    let mut known: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Compound(Compound::Equality | Compound::Unequality, sides) = n.node() else {
            continue;
        };
        let [left, right] = &**sides else {
            continue;
        };
        let Node::Mul(factors) = left.node() else {
            continue;
        };
        if right.as_number().is_none_or(|n| !n.is_zero()) {
            continue;
        }
        let kept: Vec<Expr> = factors
            .iter()
            .filter(|t| {
                !matches!(t.node(), Node::Func(Func::Exp, _))
                    && crate::assume::facts(t).zero() != Some(false)
            })
            .cloned()
            .collect();
        if !kept.is_empty()
            && kept.len() < factors.len()
            && let Ok(plain) = c.rebuild(n.node(), vec![c.mul_(kept), right.clone()])
        {
            known.insert(n, plain);
        }
    }
    if known.is_empty() {
        return e.clone();
    }
    crate::subs::xreplace(std::slice::from_ref(e), &known)
        .ok()
        .and_then(|mut e| e.pop())
        .unwrap_or_else(|| e.clone())
}

/// Whether a coefficient is 1 up to the rounding of its Float.
pub(crate) fn is_nearly_one(e: &Expr) -> bool {
    as_float(e).is_some_and(|f| {
        let Some(exact) = f.to_big_rational() else {
            return false;
        };
        let error = (exact - BigRational::one()).abs();
        let bits = error.denom().bits() as i64 - error.numer().bits() as i64;
        error.is_zero() || bits > f.prec() - 8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A large and a small factor, neither of which may be dropped.
    #[test]
    fn constants_keep_their_small_factors() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let decimals = exact_whole(&c, &parse("x*1.5")).unwrap();
        for (e, wanted) in [
            ("x + 7**100*sqrt(2)/(7**100*sqrt(2) + 7**99)", 0.908_252_6),
            (
                "x + 10**20*sqrt(2) + 1 - 10**20*sqrt(2)*(1 + 1/10**20)",
                -0.414_213_6,
            ),
        ] {
            let rounded = decimals.rounded(&c, &parse(e)).unwrap();
            let constant = c.sub(&rounded, &x).unwrap();
            let value = constant.as_number().unwrap().to_f64();
            assert!((value - wanted).abs() < 1e-6, "{e} -> {rounded}");
        }
    }

    fn simplest(v: f64) -> String {
        rational(&Float::new(v).unwrap()).unwrap().to_string()
    }

    #[test]
    fn floats_have_short_fractions() {
        for (v, wanted) in [
            (1.3, "13/10"),
            (-2.5, "-5/2"),
            (1.0 / 3.0, "1/3"),
            (1e-20, "1/100000000000000000000"),
            (2e10, "20000000000"),
            (0.1, "1/10"),
            (3.1, "31/10"),
            (4.7, "47/10"),
            (0.45, "9/20"),
            (1.23, "123/100"),
        ] {
            assert_eq!(simplest(v), wanted);
        }
    }

    /// The fraction rounds to the Float it stands for.
    #[test]
    fn fractions_round_back() {
        let mut v = 0.7310585786300049_f64;
        for _ in 0..200 {
            v = (v * 3.9 * (1.0 - v)).abs();
            for scale in [1.0, 1e-30, 3e17, 2f64.powi(-60)] {
                let f = Float::new(v * scale).unwrap();
                let back = Number::from_big_rational(rational(&f).unwrap()).to_float(53);
                assert_eq!(back.mpf(), f.mpf(), "{v}");
            }
        }
        for power in -5..5 {
            let f = Float::new(2f64.powi(power)).unwrap();
            assert_eq!(rational(&f).unwrap(), f.to_big_rational().unwrap());
        }
    }

    #[test]
    fn exponents_stay_exact_unless_they_were_floats() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let parse = |s: &str| bela_parsing::sympy::parse_expr(&c, s).unwrap();
        let round = |f: &str, e: &str| {
            let decimals = exact_whole(&c, &parse(f)).unwrap();
            decimals.rounded(&c, &parse(e)).unwrap().to_string()
        };
        assert_eq!(round("1.3*x**2", "13*x**3/30"), "0.433333333333333*x**3");
        assert_eq!(
            round("1.3*sqrt(x)", "x**(3/2)*13/15"),
            "0.866666666666667*x**(3/2)"
        );
        assert_eq!(round("x**1.5", "2*x**(5/2)/5"), "0.4*x**2.5");
        assert_eq!(
            round("1.3*x", "sqrt(2)*pi*x/4 + 2*I*pi*x"),
            "0.353553390593274*pi*x + 2.0*I*pi*x"
        );
        assert_eq!(round("x + 2.0", "2*x + 3"), "2.0*x + 3.0");
        assert_eq!(
            round("1.3*x", "314159*(log(x)/100000 - y)"),
            "-314159.0*y + 3.14159*log(x)"
        );
        let monic = exact(&c, &parse("1/(x*0.3 + x**2)"), &x).unwrap();
        let rounded = monic.rounded(&c, &parse("10/(4*x + 6)")).unwrap();
        assert_eq!(rounded, parse("2.5/(x + 1.5)"));
        assert!(exact(&c, &parse("13*sin(x)/(x+10)"), &x).is_none());
        // Nothing to decide, and one rounding for each term.
        assert!(exact(&c, &parse("(x + 1.3)/x**2 + a*x**3*2.6"), &x).is_none());
        let decimals = exact(&c, &parse("sin(x)*cos(x*1.5)/(a + 0.3)"), &x).unwrap();
        assert_eq!(decimals.exact, parse("sin(x)*cos(3*x/2)"));
        assert_eq!(decimals.whole(&c, x.clone()), parse("x/(a + 0.3)"));
        let decimals = exact(&c, &parse("sin(x) + a**0.3/x"), &x).unwrap();
        let rounded = decimals.rounded(&c, &parse("a**(3/10)*x")).unwrap();
        assert_eq!(rounded, parse("a**0.3*x"));
    }
}
