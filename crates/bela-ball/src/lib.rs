//! Certified finite real intervals, stored as arbitrary-precision dyadic balls.
//!
//! Algorithms: exact interval endpoint arithmetic and integer-directed rounding;
//! see `docs/design/ball-arithmetic.md`. No Arb/FLINT implementation is used.
//! Precision controls endpoint rounding; it does not remove input uncertainty.
//!
//! ```
//! use bela_ball::{Ball, Precision};
//! let p = Precision::new(256)?;
//! let two = Ball::integer(2)?;
//! let root = two.sqrt(p)?;
//! assert!(root.mul(&root, p)?.contains(&two)?);
//! # Ok::<(), bela_ball::Error>(())
//! ```
mod asymptotic;
mod coarse;
mod complex;
mod elementary;
mod fixed;
mod jacobi_elliptic;
mod roots;
mod special;
pub use complex::ComplexBall;

use coarse::{Coarse, is_narrow};

pub use bela_mp::int::Int;
use std::cmp::Ordering;
use std::fmt;

/// Maximum coefficient or materialized aligned integer size, in bits.
/// Operations fail before shifts/products would exceed this working budget.
pub const MAX_BITS: u64 = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidPrecision,
    NegativeRadius,
    DivisionByZero,
    NegativeSquareRoot,
    NonPositiveLogarithm,
    OutsideRealBranch,
    ExponentOverflow,
    ResourceLimit,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Copy, Debug)]
pub struct Precision(u32);
impl Precision {
    pub fn new(bits: u32) -> Result<Self> {
        if bits == 0 || u64::from(bits) > MAX_BITS / 4 {
            return Err(Error::InvalidPrecision);
        }
        Ok(Self(bits))
    }
    pub fn bits(self) -> u32 {
        self.0
    }
}

/// Normalized exact `coefficient * 2^exponent`. Zero has exponent zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dyadic {
    coefficient: Int,
    exponent: i64,
}
impl Dyadic {
    pub fn new(coefficient: Int, exponent: i64) -> Result<Self> {
        Self::from_wide(coefficient, i128::from(exponent))
    }
    fn from_wide(coefficient: Int, exponent: i128) -> Result<Self> {
        if coefficient.bits() > MAX_BITS {
            return Err(Error::ResourceLimit);
        }
        if coefficient == Int::from(0) {
            return Ok(Self {
                coefficient,
                exponent: 0,
            });
        }
        let trailing = coefficient.trailing_zeros().expect("nonzero");
        let exponent =
            i64::try_from(exponent + i128::from(trailing)).map_err(|_| Error::ExponentOverflow)?;
        Ok(Self {
            coefficient: coefficient >> trailing as usize,
            exponent,
        })
    }
    pub fn integer(value: impl Into<Int>) -> Result<Self> {
        Self::new(value.into(), 0)
    }
    /// Convert a finite IEEE binary64 to its exact dyadic value. Both zeros
    /// map to the same dyadic. Non-finite inputs return `None`.
    pub fn from_f64(value: f64) -> Option<Self> {
        use bela_mp::wide_mpf::{Rnd, from_float};
        if !value.is_finite() {
            return None;
        }
        let m = from_float(value, 0, Rnd::Nearest);
        Self::new(if m.sign == 0 { m.man } else { -m.man }, m.exp.to_i64()?).ok()
    }

    /// Round to binary64 using nearest/ties-even, including subnormals.
    pub fn round_f64(&self) -> f64 {
        use bela_mp::wide_mpf::{Rnd, from_man_exp, to_float, to_int};
        if self.is_zero() {
            return 0.0;
        }
        let binade = i128::from(self.exponent) + i128::from(self.coefficient.bits()) - 1;
        if binade > 1023 {
            return if self.negative() {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            };
        }
        if binade < -1075 {
            return if self.negative() { -0.0 } else { 0.0 };
        }
        if binade < -1022 {
            // Round directly to integer subnormal units. Rounding first to
            // 53 significant bits would risk double rounding at a midpoint.
            let units = from_man_exp(
                self.coefficient.clone(),
                self.exponent + 1074,
                0,
                Rnd::Nearest,
            );
            let units = to_int(&units, Some(Rnd::Nearest)).expect("bounded subnormal units");
            let (_, digits) = units.to_u64_digits();
            let sign = u64::from(self.negative()) << 63;
            return f64::from_bits(sign | digits.first().copied().unwrap_or(0));
        }
        to_float(
            &from_man_exp(self.coefficient.clone(), self.exponent, 0, Rnd::Nearest),
            Rnd::Nearest,
        )
    }

    pub fn coefficient(&self) -> &Int {
        &self.coefficient
    }
    pub fn exponent(&self) -> i64 {
        self.exponent
    }
    pub fn is_zero(&self) -> bool {
        self.coefficient == Int::from(0)
    }
    fn negative(&self) -> bool {
        self.coefficient < Int::from(0)
    }
    fn neg(&self) -> Self {
        Self {
            coefficient: -&self.coefficient,
            exponent: self.exponent,
        }
    }
    fn aligned(&self, other: &Self) -> Result<(Int, Int, i64)> {
        if self.is_zero() {
            return Ok((Int::from(0), other.coefficient.clone(), other.exponent));
        }
        if other.is_zero() {
            return Ok((self.coefficient.clone(), Int::from(0), self.exponent));
        }
        let exponent = self.exponent.min(other.exponent);
        let a = shift(
            &self.coefficient,
            self.exponent
                .checked_sub(exponent)
                .ok_or(Error::ExponentOverflow)?,
        )?;
        let b = shift(
            &other.coefficient,
            other
                .exponent
                .checked_sub(exponent)
                .ok_or(Error::ExponentOverflow)?,
        )?;
        Ok((a, b, exponent))
    }
    /// Exact sum (no rounding).
    pub fn add(&self, other: &Self) -> Result<Self> {
        if self.is_zero() {
            return Ok(other.clone());
        }
        if other.is_zero() {
            return Ok(self.clone());
        }
        let (a, b, e) = self.aligned(other)?;
        Self::new(a + b, e)
    }
    /// Exact difference (no rounding).
    pub fn sub(&self, other: &Self) -> Result<Self> {
        self.add(&other.neg())
    }
    fn mul(&self, other: &Self) -> Result<Self> {
        if self.is_zero() || other.is_zero() {
            return Self::integer(0);
        }
        if self.coefficient.bits() + other.coefficient.bits() > MAX_BITS {
            return Err(Error::ResourceLimit);
        }
        Self::new(
            &self.coefficient * &other.coefficient,
            self.exponent
                .checked_add(other.exponent)
                .ok_or(Error::ExponentOverflow)?,
        )
    }
    fn half_coefficient(coefficient: Int, exponent: i64) -> Result<Self> {
        // Normalize before checking the final exponent: an intermediate sum
        // or halving may cross a boundary even when the result is representable.
        Self::from_wide(coefficient, i128::from(exponent) - 1)
    }
    pub fn compare(&self, other: &Self) -> Result<Ordering> {
        if self == other {
            return Ok(Ordering::Equal);
        }
        // Comparing against zero never needs materializing the exponent gap.
        if self.is_zero() {
            return Ok(Int::from(0).cmp(&other.coefficient));
        }
        if other.is_zero() {
            return Ok(self.coefficient.cmp(&Int::from(0)));
        }
        if self.negative() != other.negative() {
            return Ok(if self.negative() {
                Ordering::Less
            } else {
                Ordering::Greater
            });
        }
        let a_binade = i128::from(self.exponent) + i128::from(self.coefficient.bits());
        let b_binade = i128::from(other.exponent) + i128::from(other.coefficient.bits());
        if a_binade != b_binade {
            let order = a_binade.cmp(&b_binade);
            return Ok(if self.negative() {
                order.reverse()
            } else {
                order
            });
        }
        let (a, b, _) = self.aligned(other)?;
        Ok(a.cmp(&b))
    }
    fn round(&self, precision: Precision, up: bool) -> Result<Self> {
        let drop = self
            .coefficient
            .bits()
            .saturating_sub(u64::from(precision.0));
        if drop == 0 {
            return Ok(self.clone());
        }
        let coefficient = if up {
            -((-&self.coefficient) >> drop as usize)
        } else {
            &self.coefficient >> drop as usize
        };
        Self::new(
            coefficient,
            self.exponent
                .checked_add(drop as i64)
                .ok_or(Error::ExponentOverflow)?,
        )
    }
    fn div_round(&self, other: &Self, precision: Precision, up: bool) -> Result<Self> {
        if other.is_zero() {
            return Err(Error::DivisionByZero);
        }
        if self.is_zero() {
            return Self::integer(0);
        }
        let a = abs(&self.coefficient);
        let b = abs(&other.coefficient);
        // floor(log2(a/b)), using integer comparisons only.
        let mut binade = a.bits() as i64 - b.bits() as i64;
        let at_least = if binade >= 0 {
            a >= shift(&b, binade)?
        } else {
            shift(&a, -binade)? >= b
        };
        if !at_least {
            binade -= 1;
        }
        let scale = i64::from(precision.0) - 1 - binade;
        let exponent = i128::from(self.exponent) - i128::from(other.exponent) - i128::from(scale);
        let n = if self.negative() != other.negative() {
            -a
        } else {
            a
        };
        let (n, d) = if scale >= 0 {
            (shift(&n, scale)?, b)
        } else {
            (n, shift(&b, -scale)?)
        };
        let mut q = &n / &d;
        if &q * &d != n {
            if up && n > Int::from(0) {
                q += 1;
            }
            if !up && n < Int::from(0) {
                q -= 1;
            }
        }
        Self::from_wide(q, exponent)
    }
    fn sqrt_round(&self, precision: Precision, up: bool) -> Result<Self> {
        if self.negative() {
            return Err(Error::NegativeSquareRoot);
        }
        if self.is_zero() {
            return Ok(self.clone());
        }
        // Intermediate exponents may exceed i64 although the normalized root
        // is representable. i128 covers all combinations of i64 exponents and
        // the bounded coefficient/precision sizes used here.
        let magnitude = i128::from(self.exponent) + i128::from(self.coefficient.bits()) - 1;
        let exponent = magnitude.div_euclid(2) - (i128::from(precision.0) - 1);
        let scale = i64::try_from(i128::from(self.exponent) - 2 * exponent)
            .map_err(|_| Error::ExponentOverflow)?;
        let n = if scale >= 0 {
            shift(&self.coefficient, scale)?
        } else {
            &self.coefficient >> negative_shift(scale)?
        };
        let mut root = integer_sqrt(&n);
        let square = &root * &root;
        let exact = if scale >= 0 {
            square == n
        } else {
            shift(&square, scale.checked_neg().ok_or(Error::ExponentOverflow)?)? == self.coefficient
        };
        if up && !exact {
            root += 1;
        }
        Self::from_wide(root, exponent)
    }
}

fn abs(value: &Int) -> Int {
    if value < &Int::from(0) {
        -value
    } else {
        value.clone()
    }
}
fn negative_shift(scale: i64) -> Result<usize> {
    let n = scale.checked_neg().ok_or(Error::ExponentOverflow)?;
    if n as u64 > MAX_BITS {
        return Err(Error::ResourceLimit);
    }
    Ok(n as usize)
}
fn shift(value: &Int, count: i64) -> Result<Int> {
    if value == &Int::from(0) {
        return Ok(Int::from(0));
    }
    if count < 0 || count as u64 > MAX_BITS || value.bits() + count as u64 > MAX_BITS {
        return Err(Error::ResourceLimit);
    }
    Ok(value << count as usize)
}
/// The result satisfies r² <= n < (r+1)².
fn integer_sqrt(n: &Int) -> Int {
    bela_mp::int::isqrt(n)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Unknown,
}

/// Finite closed real ball. Structural identity is not certified equality.
#[derive(Clone, Debug)]
pub struct Ball {
    midpoint: Dyadic,
    radius: Dyadic,
}
impl Ball {
    pub fn new(midpoint: Dyadic, radius: Dyadic) -> Result<Self> {
        if radius.negative() {
            return Err(Error::NegativeRadius);
        }
        Ok(Self { midpoint, radius })
    }
    pub fn exact(value: Dyadic) -> Self {
        Self {
            midpoint: value,
            radius: Dyadic::integer(0).expect("zero"),
        }
    }
    pub fn integer(value: impl Into<Int>) -> Result<Self> {
        Ok(Self::exact(Dyadic::integer(value)?))
    }
    pub fn rational(n: Int, d: Int, precision: Precision) -> Result<Self> {
        Self::integer(n)?.div(&Self::integer(d)?, precision)
    }
    pub fn midpoint(&self) -> &Dyadic {
        &self.midpoint
    }
    pub fn radius(&self) -> &Dyadic {
        &self.radius
    }
    /// Whether this is the number 0 alone.
    fn is_zero(&self) -> bool {
        self.midpoint.is_zero() && self.radius.is_zero()
    }
    pub fn is_exact(&self) -> bool {
        self.radius.is_zero()
    }
    pub fn bounds(&self) -> Result<(Dyadic, Dyadic)> {
        Ok((
            self.midpoint.sub(&self.radius)?,
            self.midpoint.add(&self.radius)?,
        ))
    }
    /// The exact closed interval between ordered dyadic endpoints.
    pub fn from_bounds(lower: Dyadic, upper: Dyadic) -> Result<Self> {
        if lower.compare(&upper)? == Ordering::Greater {
            return Err(Error::NegativeRadius);
        }
        Self::endpoints(lower, upper)
    }

    fn endpoints(lower: Dyadic, upper: Dyadic) -> Result<Self> {
        let (a, b, e) = lower.aligned(&upper)?;
        Ok(Self {
            midpoint: Dyadic::half_coefficient(&a + &b, e)?,
            radius: Dyadic::half_coefficient(b - a, e)?,
        })
    }
    fn rounded(lower: Dyadic, upper: Dyadic, p: Precision) -> Result<Self> {
        Self::endpoints(lower.round(p, false)?, upper.round(p, true)?)
    }
    /// Exact hull of the absolute values in this interval.
    pub fn abs(&self) -> Result<Self> {
        let (lo, hi) = self.bounds()?;
        if hi.negative() {
            Ok(self.neg())
        } else if !lo.negative() {
            Ok(self.clone())
        } else {
            let negative = lo.neg();
            let upper = if negative.compare(&hi)?.is_gt() {
                negative
            } else {
                hi
            };
            Self::endpoints(Dyadic::integer(0)?, upper)
        }
    }
    fn half(&self) -> Result<Self> {
        let half =
            |x: &Dyadic| Dyadic::from_wide(x.coefficient.clone(), i128::from(x.exponent) - 1);
        Ok(Self {
            midpoint: half(&self.midpoint)?,
            radius: half(&self.radius)?,
        })
    }
    pub fn neg(&self) -> Self {
        Self {
            midpoint: self.midpoint.neg(),
            radius: self.radius.clone(),
        }
    }
    pub fn add(&self, other: &Self, p: Precision) -> Result<Self> {
        for (zero, x) in [(self, other), (other, self)] {
            if zero.is_zero() && is_narrow(x, p) {
                return Self::around(x.midpoint.clone(), Coarse::above(&x.radius), p);
            }
        }
        if is_narrow(self, p) && is_narrow(other, p) {
            let error = Coarse::above(&self.radius).plus(Coarse::above(&other.radius));
            return Self::around(self.midpoint.add(&other.midpoint)?, error, p);
        }
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        Self::rounded(a.add(&c)?, b.add(&d)?, p)
    }
    pub fn sub(&self, other: &Self, p: Precision) -> Result<Self> {
        self.add(&other.neg(), p)
    }
    pub fn mul(&self, other: &Self, p: Precision) -> Result<Self> {
        if self.is_zero() || other.is_zero() {
            return Self::integer(0);
        }
        if is_narrow(self, p) && is_narrow(other, p) {
            let size = |x: &Self| (Coarse::above(&x.midpoint), Coarse::above(&x.radius));
            let ((a, r), (b, s)) = (size(self), size(other));
            let error = a.times(s).plus(b.times(r)).plus(r.times(s));
            return Self::around(self.midpoint.mul(&other.midpoint)?, error, p);
        }
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        if a == b && c == d {
            let product = a.mul(&c)?;
            return Self::rounded(product.clone(), product, p);
        }
        // Signs tell which ends give the smallest and the largest product,
        // unless both factors contain numbers of both signs.
        let (lo, hi) = match (Side::of(&a, &b), Side::of(&c, &d)) {
            (Side::Both, Side::Both) => extrema(&[a.mul(&c)?, a.mul(&d)?, b.mul(&c)?, b.mul(&d)?])?,
            (Side::Positive, Side::Positive) => (a.mul(&c)?, b.mul(&d)?),
            (Side::Positive, Side::Negative) => (b.mul(&c)?, a.mul(&d)?),
            (Side::Positive, Side::Both) => (b.mul(&c)?, b.mul(&d)?),
            (Side::Negative, Side::Positive) => (a.mul(&d)?, b.mul(&c)?),
            (Side::Negative, Side::Negative) => (b.mul(&d)?, a.mul(&c)?),
            (Side::Negative, Side::Both) => (a.mul(&d)?, a.mul(&c)?),
            (Side::Both, Side::Positive) => (a.mul(&d)?, b.mul(&d)?),
            (Side::Both, Side::Negative) => (b.mul(&c)?, a.mul(&c)?),
        };
        Self::rounded(lo, hi, p)
    }
    pub fn div(&self, other: &Self, p: Precision) -> Result<Self> {
        if is_narrow(other, p) && (is_narrow(self, p) || self.radius.is_zero()) {
            // `abs(x/y - a/b) <= (r + abs(a/b)*s)/(abs(b) - s)`.
            let (q, rounding) = self.midpoint.quotient(&other.midpoint, p)?;
            let quotient = Coarse::above(&q).plus(rounding);
            let error = quotient
                .times(Coarse::above(&other.radius))
                .plus(Coarse::above(&self.radius))
                .over(Coarse::below(&other.midpoint));
            return Self::around(q, error.and_more().plus(rounding), p);
        }
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        if d.negative() {
            return self.neg().div(&other.neg(), p);
        }
        if c.negative() || c.is_zero() {
            return Err(Error::DivisionByZero);
        }
        // The divisor is positive: the sign of an end tells which divisor
        // takes it farthest.
        let least = if a.negative() { &c } else { &d };
        let most = if b.negative() { &d } else { &c };
        Self::endpoints(a.div_round(least, p, false)?, b.div_round(most, p, true)?)
    }
    pub fn sqrt(&self, p: Precision) -> Result<Self> {
        if is_narrow(self, p) && !self.midpoint.negative() {
            // The derivative at the midpoint is `1/(2*sqrt(a))`.
            let (root, rounding) = self.midpoint.root(p)?;
            let twice = Coarse::below(&root).times(Coarse::power_of_two(1));
            let error = Coarse::above(&self.radius).over(twice);
            return Self::around(root, error.and_more().plus(rounding), p);
        }
        let (a, b) = self.bounds()?;
        if a.negative() {
            return Err(Error::NegativeSquareRoot);
        }
        Self::endpoints(a.sqrt_round(p, false)?, b.sqrt_round(p, true)?)
    }
    pub fn contains(&self, other: &Self) -> Result<bool> {
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        Ok(a.compare(&c)? != Ordering::Greater && b.compare(&d)? != Ordering::Less)
    }
    pub fn overlaps(&self, other: &Self) -> Result<bool> {
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        Ok(a.compare(&d)? != Ordering::Greater && c.compare(&b)? != Ordering::Greater)
    }
    pub fn less_than(&self, other: &Self) -> Result<Truth> {
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        if b.compare(&c)? == Ordering::Less {
            Ok(Truth::True)
        } else if a.compare(&d)? != Ordering::Less {
            Ok(Truth::False)
        } else {
            Ok(Truth::Unknown)
        }
    }
    pub fn less_equal(&self, other: &Self) -> Result<Truth> {
        let (a, b) = self.bounds()?;
        let (c, d) = other.bounds()?;
        if b.compare(&c)? != Ordering::Greater {
            Ok(Truth::True)
        } else if a.compare(&d)? == Ordering::Greater {
            Ok(Truth::False)
        } else {
            Ok(Truth::Unknown)
        }
    }
    pub fn equal(&self, other: &Self) -> Result<Truth> {
        if self.is_exact() && other.is_exact() {
            return Ok(
                if self.midpoint.compare(&other.midpoint)? == Ordering::Equal {
                    Truth::True
                } else {
                    Truth::False
                },
            );
        }
        Ok(if self.overlaps(other)? {
            Truth::Unknown
        } else {
            Truth::False
        })
    }
}
/// Where the numbers of an interval are; zero counts as positive.
#[derive(Clone, Copy)]
enum Side {
    Negative,
    Positive,
    Both,
}
impl Side {
    fn of(low: &Dyadic, high: &Dyadic) -> Self {
        if !low.negative() {
            Self::Positive
        } else if high.negative() || high.is_zero() {
            Self::Negative
        } else {
            Self::Both
        }
    }
}

fn extrema(values: &[Dyadic; 4]) -> Result<(Dyadic, Dyadic)> {
    let mut lo = values[0].clone();
    let mut hi = lo.clone();
    for value in &values[1..] {
        if value.compare(&lo)? == Ordering::Less {
            lo = value.clone();
        }
        if value.compare(&hi)? == Ordering::Greater {
            hi = value.clone();
        }
    }
    Ok((lo, hi))
}
