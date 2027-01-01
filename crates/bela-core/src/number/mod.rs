//! Exact integers and rationals, and SymPy's arbitrary-precision floats.

use std::cmp::Ordering;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use bela_mp::mpf as mp;
use bela_mp::{Mpf, Rnd};

use crate::hash::mix;

/// Whether an unreduced Rational (`Number::rational_unreduced`) was ever
/// made: until then, sums of reduced fractions need no final reduction.
static UNREDUCED: AtomicBool = AtomicBool::new(false);

pub mod decimal;
mod gcd;
pub(crate) mod hyperbolic;
pub mod python_complex_scalar;
pub mod python_float;
pub mod python_float_hex;
pub mod python_float_power;
pub mod python_float_round;
pub mod python_int;
pub mod python_int_power;

/// Largest exponent magnitude evaluated exactly; larger powers stay symbolic.
const MAX_EXACT_EXPONENT: u64 = 10_000;
/// The largest exponent of a Float that is still turned into a rational:
/// 20 million decimal digits. Beyond it the arithmetic with the rational takes
/// far longer than any caller expects from a number.
const EXACT_BITS: u64 = 1 << 26;

/// An arbitrary-precision integer, stored inline when it fits in an `i64`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Integer {
    Small(i64),
    /// Only used for values outside the `i64` range.
    Big(Box<BigInt>),
}

fn popcount(words: impl Iterator<Item = u64>) -> u64 {
    #[cfg(target_arch = "x86_64")]
    if std::arch::is_x86_feature_detected!("popcnt") {
        // SAFETY: the feature check above also works in baseline x86-64 builds.
        return unsafe { popcount_hardware(words) };
    }
    // Rust lowers count_ones to the target's native sequence where available.
    words.map(|word| u64::from(word.count_ones())).sum()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "popcnt")]
fn popcount_hardware(words: impl Iterator<Item = u64>) -> u64 {
    let mut count = 0;
    for word in words {
        count += std::arch::x86_64::_popcnt64(word as i64) as u64;
    }
    count
}

impl Integer {
    pub const ZERO: Integer = Integer::Small(0);
    pub const ONE: Integer = Integer::Small(1);

    pub fn from_big(b: BigInt) -> Integer {
        match b.to_i64() {
            Some(v) => Integer::Small(v),
            None => Integer::Big(Box::new(b)),
        }
    }

    pub fn to_big(&self) -> BigInt {
        match self {
            Integer::Small(v) => BigInt::from(*v),
            Integer::Big(b) => (**b).clone(),
        }
    }

    pub fn to_i64(&self) -> Option<i64> {
        match self {
            Integer::Small(v) => Some(*v),
            Integer::Big(_) => None,
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Integer::Small(v) => *v as f64,
            Integer::Big(b) => b.to_f64().unwrap_or(f64::NAN),
        }
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Integer::Small(0))
    }

    pub fn is_one(&self) -> bool {
        matches!(self, Integer::Small(1))
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Integer::Small(v) => *v < 0,
            Integer::Big(b) => b.is_negative(),
        }
    }

    pub fn add(&self, o: &Integer) -> Integer {
        if let (Integer::Small(a), Integer::Small(b)) = (self, o) {
            if let Some(r) = a.checked_add(*b) {
                return Integer::Small(r);
            }
        }
        Integer::from_big(self.to_big() + o.to_big())
    }

    pub fn mul(&self, o: &Integer) -> Integer {
        if let (Integer::Small(a), Integer::Small(b)) = (self, o) {
            if let Some(r) = a.checked_mul(*b) {
                return Integer::Small(r);
            }
        }
        Integer::from_big(self.to_big() * o.to_big())
    }

    pub fn neg(&self) -> Integer {
        match self {
            Integer::Small(v) => match v.checked_neg() {
                Some(r) => Integer::Small(r),
                None => Integer::from_big(-BigInt::from(*v)),
            },
            Integer::Big(b) => Integer::from_big(-(**b).clone()),
        }
    }

    pub fn abs(&self) -> Integer {
        if self.is_negative() {
            self.neg()
        } else {
            self.clone()
        }
    }

    /// Number of bits in the unsigned magnitude, without copying its limbs.
    pub fn bit_length(&self) -> u64 {
        match self {
            Self::Small(n) => u64::from(u64::BITS - n.unsigned_abs().leading_zeros()),
            Self::Big(n) => n.bits(),
        }
    }

    /// Number of set bits in the unsigned magnitude (Python int semantics).
    pub fn bit_count(&self) -> u64 {
        match self {
            Self::Small(n) => popcount(std::iter::once(n.unsigned_abs())),
            Self::Big(n) => popcount(n.iter_u64_digits()),
        }
    }

    pub fn is_even(&self) -> bool {
        match self {
            Integer::Small(v) => v % 2 == 0,
            Integer::Big(b) => b.is_even(),
        }
    }

    pub fn sub(&self, o: &Integer) -> Integer {
        self.add(&o.neg())
    }

    /// Python's `divmod`: the quotient rounds towards negative infinity and
    /// the remainder has the sign of `o`. `o` must be nonzero.
    pub fn div_mod_floor(&self, o: &Integer) -> (Integer, Integer) {
        if let (Integer::Small(a), Integer::Small(b)) = (self, o) {
            if let (Some(q), Some(r)) = (a.checked_div_euclid(*b), a.checked_rem_euclid(*b)) {
                // Euclidean division has r >= 0; adjust to floor division.
                if r != 0 && *b < 0 {
                    return (Integer::Small(q - 1), Integer::Small(r + b));
                }
                return (Integer::Small(q), Integer::Small(r));
            }
        }
        let (q, r) = self.to_big().div_mod_floor(&o.to_big());
        (Integer::from_big(q), Integer::from_big(r))
    }

    /// The greatest common divisor, always nonnegative.
    pub fn gcd(&self, o: &Integer) -> Integer {
        if let (Integer::Small(a), Integer::Small(b)) = (self, o) {
            if let (Some(a), Some(b)) = (a.checked_abs(), b.checked_abs()) {
                return Integer::Small(a.gcd(&b));
            }
        }
        Integer::from_big(gcd::gcd_bigint(&self.to_big(), &o.to_big()))
    }

    pub fn pow(&self, e: u32) -> Integer {
        if let Integer::Small(v) = self {
            if let Some(r) = v.checked_pow(e) {
                return Integer::Small(r);
            }
        }
        Integer::from_big(num_traits::pow::pow(
            self.to_big(),
            usize::try_from(e).expect("u32 exponent fits usize"),
        ))
    }

    /// SymPy's `integer_nthroot`: the floor of the `n`th root of a
    /// nonnegative integer, and whether it is exact.
    pub fn nth_root(&self, n: u32) -> (Integer, bool) {
        let b = self.to_big();
        let r = b.nth_root(n);
        let exact = num_traits::pow::pow(
            r.clone(),
            usize::try_from(n).expect("u32 root degree fits usize"),
        ) == b;
        (Integer::from_big(r), exact)
    }

    pub fn to_u32(&self) -> Option<u32> {
        self.to_i64().and_then(|v| u32::try_from(v).ok())
    }

    fn hash64(&self) -> u64 {
        match self {
            Integer::Small(v) => mix(0x11, *v as u64),
            Integer::Big(b) => {
                // `hash_bytes(0x12 + sign, &b.to_bytes_le().1)`, reading
                // the magnitude's bytes straight from its 64-bit digits.
                let digits: Vec<u64> = b.iter_u64_digits().collect();
                let top = digits.last().copied().unwrap_or(0);
                let top_len = (8 - top.leading_zeros() as usize / 8).max(1);
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                let mut feed = |byte: u8| {
                    h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
                };
                for d in &digits[..digits.len().saturating_sub(1)] {
                    d.to_le_bytes().into_iter().for_each(&mut feed);
                }
                top.to_le_bytes()[..top_len].iter().for_each(|&b| feed(b));
                mix(0x12 + b.sign() as u64, h)
            }
        }
    }
}

impl Ord for Integer {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self, o) {
            (Integer::Small(a), Integer::Small(b)) => a.cmp(b),
            (Integer::Big(a), Integer::Big(b)) => a.cmp(b),
            (Integer::Small(a), Integer::Big(b)) => BigInt::from(*a).cmp(b),
            (Integer::Big(a), Integer::Small(b)) => (**a).cmp(&BigInt::from(*b)),
        }
    }
}

impl PartialOrd for Integer {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl std::str::FromStr for Integer {
    type Err = num_bigint::ParseBigIntError;

    /// Parse a decimal integer, optionally signed.
    fn from_str(s: &str) -> Result<Integer, Self::Err> {
        s.parse::<BigInt>().map(Integer::from_big)
    }
}

impl From<i64> for Integer {
    fn from(v: i64) -> Self {
        Integer::Small(v)
    }
}

impl From<BigInt> for Integer {
    fn from(b: BigInt) -> Self {
        Integer::from_big(b)
    }
}

impl fmt::Display for Integer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Integer::Small(v) => write!(f, "{v}"),
            Integer::Big(b) => f.write_str(&crate::display::digits::integer_string(b)),
        }
    }
}

/// A rational number `num/den` in lowest terms with `den > 1`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rational {
    num: Integer,
    den: Integer,
}

impl Rational {
    pub fn numer(&self) -> &Integer {
        &self.num
    }

    pub fn denom(&self) -> &Integer {
        &self.den
    }

    fn to_big(&self) -> BigRational {
        BigRational::new_raw(self.num.to_big(), self.den.to_big())
    }
}

/// SymPy's `Float`: a finite mpmath value `_mpf_` with a binary precision
/// `_prec`. Values are normalized to their precision (`mpf_norm`), and two
/// Floats are equal when both the value and the precision are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Float {
    mpf: Mpf,
    prec: i64,
}

/// The rounding SymPy's `numbers.py` uses throughout.
pub(crate) const RND: Rnd = Rnd::Nearest;

impl Float {
    /// `Float(v)` for a Python float: 53 bits. Returns `None` for NaN and
    /// the infinities, which SymPy makes `nan`, `oo` and `-oo`.
    pub fn new(v: f64) -> Option<Float> {
        if !v.is_finite() {
            return None;
        }
        Float::from_mpf(mp::from_float(v, 53, RND), 53)
    }

    /// `Float._new(mpf, prec, zero=False)`: `None` for NaN, infinities and
    /// other zero-mantissa values with a bit count (`mpf_norm` keeps those
    /// as they are; bela doesn't store them).
    pub fn from_mpf(mpf: Mpf, prec: i64) -> Option<Float> {
        if mpf.man.is_zero() && mpf.bc != 0 {
            return None;
        }
        let mpf = if mpf.man.is_zero() {
            Mpf::zero()
        } else {
            mp::normalize(mpf.sign, mpf.man, mpf.exp.clone(), mpf.bc, prec, RND)
        };
        Some(Float { mpf, prec })
    }

    pub fn mpf(&self) -> &Mpf {
        &self.mpf
    }

    pub fn prec(&self) -> i64 {
        self.prec
    }

    /// `float(self)`, rounded to nearest.
    pub fn value(&self) -> f64 {
        let m = &self.mpf;
        if m.man.is_zero() {
            return 0.0;
        }
        mp::to_float(
            &mp::normalize(m.sign, m.man.clone(), m.exp.clone(), m.bc, 53, RND),
            Rnd::Down,
        )
    }

    pub fn is_zero(&self) -> bool {
        self.mpf.man.is_zero()
    }

    pub fn is_negative(&self) -> bool {
        self.mpf.sign == 1 && !self.is_zero()
    }

    /// The exact rational value.
    /// The rational this Float is, or `None` when it would take more than
    /// `EXACT_BITS` bits: the exponent of a Float has no limit, so neither has
    /// the size of its exact value (that of `exp(exp(50.))` has 2**72 bits).
    pub fn to_big_rational(&self) -> Option<BigRational> {
        let size = self.mpf.exp.to_i64()?.unsigned_abs();
        if size > EXACT_BITS {
            return None;
        }
        let (p, q) = mp::to_rational(&self.mpf).ok()?;
        Some(BigRational::new(p, q))
    }

    /// Compare with a number exactly, as SymPy's `_Frel` does: `f*q` with
    /// `p` for a rational `p/q`, in exact mpf arithmetic. The exact
    /// rational of a Float like `exp(2**62).evalf()` would have about
    /// 2**62 bits.
    pub(crate) fn cmp_exact(&self, o: &Number) -> Option<Ordering> {
        let c = match o {
            Number::Float(g) => mp::mpf_cmp(&self.mpf, &g.mpf),
            _ => {
                let (p, q) = o.as_fraction()?;
                let s = mp::mpf_mul(&self.mpf, &mp::from_int(q.to_big(), 0, RND), 0, RND);
                mp::mpf_cmp(&s, &mp::from_int(p.to_big(), 0, RND))
            }
        };
        Some(c.cmp(&0))
    }

    /// Whether the value is an integer (SymPy's `int_valued`).
    pub fn is_integer_valued(&self) -> bool {
        self.is_zero() || self.mpf.exp.clone() >= 0
    }
}

/// The error for a Float whose exact value is too large to store, where an
/// exact number is required.
pub fn too_large() -> crate::Error {
    crate::Error::Overflow("too many digits in integer".into())
}

/// SymPy's `Float._new(mpf, prec)`: a zero result is the integer 0. `None`
/// for NaN and infinities.
pub fn float_new(mpf: Mpf, prec: i64) -> Option<Number> {
    if mpf == Mpf::zero() {
        return Some(Number::zero());
    }
    Float::from_mpf(mpf, prec).map(Number::Float)
}

impl Number {
    /// `self._as_mpf_val(prec)`.
    pub fn to_mpf(&self, prec: i64) -> Mpf {
        match self {
            Number::Integer(i) => mp::from_int(i.to_big(), prec, RND),
            Number::Rational(r) => mp::from_rational(&r.num.to_big(), &r.den.to_big(), prec, RND)
                .expect("nonzero denominator"),
            Number::Float(f) => {
                let m = &f.mpf;
                if m.man.is_zero() {
                    Mpf::zero()
                } else {
                    mp::normalize(m.sign, m.man.clone(), m.exp.clone(), m.bc, prec, RND)
                }
            }
        }
    }

    /// `self._as_mpf_op(prec)`: the value and the larger precision.
    pub fn as_mpf_op(&self, prec: i64) -> (Mpf, i64) {
        match self {
            Number::Float(f) => (f.mpf.clone(), prec.max(f.prec)),
            _ => (self.to_mpf(prec), prec),
        }
    }

    /// `Float(self, precision=prec)`; a zero stays a Float.
    pub fn to_float(&self, prec: i64) -> Float {
        Float::from_mpf(self.to_mpf(prec), prec).expect("finite")
    }

    /// The precision of a Float (SymPy's `_prec`), -1 for exact numbers.
    pub fn prec(&self) -> i64 {
        match self {
            Number::Float(f) => f.prec,
            _ => -1,
        }
    }

    /// `Float.__add__` and friends, with the Float on the left: `op(self,
    /// other)` at the larger precision.
    fn float_op(f: &Float, o: &Number, op: fn(&Mpf, &Mpf, i64, Rnd) -> Mpf) -> Option<Number> {
        // Stored Float operands are already normalized. Borrow the right
        // mantissa instead of copying it; exact operands still round at
        // the left Float's precision before the operation.
        let (value, prec) = match o {
            Number::Float(g) => {
                let prec = f.prec.max(g.prec);
                (op(&f.mpf, &g.mpf, prec, RND), prec)
            }
            _ => (op(&f.mpf, &o.to_mpf(f.prec), f.prec, RND), f.prec),
        };
        float_new(value, prec)
    }

    /// `1/self` for a Float, as `Float._eval_power(-1)`. `None` for zero.
    pub fn float_recip(f: &Float) -> Option<Number> {
        let r = mp::mpf_pow_int(&f.mpf, &(-1).into(), f.prec, RND).ok()?;
        float_new(r, f.prec)
    }

    /// `self / o` with a Float involved, as `Float.__truediv__` (Float on
    /// the left) or `Rational.__truediv__` (`self*(1/other)`). `None` when
    /// `o` is zero.
    pub fn float_div(&self, o: &Number) -> Option<Number> {
        if o.is_zero() {
            return None;
        }
        match self {
            Number::Float(f) => {
                let (value, prec) = match o {
                    Number::Float(g) => {
                        let prec = f.prec.max(g.prec);
                        (mp::mpf_div(&f.mpf, &g.mpf, prec, RND), prec)
                    }
                    _ => (mp::mpf_div(&f.mpf, &o.to_mpf(f.prec), f.prec, RND), f.prec),
                };
                float_new(value.ok()?, prec)
            }
            _ => {
                let Number::Float(g) = o else { return None };
                self.mul(&Number::float_recip(g)?)
            }
        }
    }
}

/// A numeric constant.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Number {
    Integer(Integer),
    Rational(Rational),
    Float(Float),
}

impl Number {
    pub fn zero() -> Number {
        Number::Integer(Integer::ZERO)
    }

    pub fn one() -> Number {
        Number::Integer(Integer::ONE)
    }

    pub fn int(v: i64) -> Number {
        Number::Integer(Integer::Small(v))
    }

    /// `num/den` for a positive `den` that is coprime to `num` whenever
    /// every Rational made so far is reduced, such as `p**k/q**k` for a
    /// Rational `p/q`: no gcd is needed then. Once an unreduced Rational
    /// exists (`rational_unreduced`), it reduces as `rational` does.
    pub fn rational_coprime(num: Integer, den: Integer) -> Number {
        debug_assert!(!den.is_negative() && !den.is_zero());
        if UNREDUCED.load(AtomicOrdering::Relaxed) {
            return Number::rational(num, den).expect("nonzero denominator");
        }
        if den.is_one() {
            return Number::Integer(num);
        }
        Number::Rational(Rational { num, den })
    }

    /// `num/den` in lowest terms. Returns `None` when `den` is zero.
    pub fn rational(num: Integer, den: Integer) -> Option<Number> {
        if den.is_zero() {
            return None;
        }
        if den.is_one() {
            return Some(Number::Integer(num));
        }
        if let (Integer::Small(n), Integer::Small(d)) = (&num, &den) {
            // Reduce inline integers without building two BigInts and a
            // BigRational. Unsigned magnitudes include i64::MIN; widen before
            // dividing/sign normalization so MIN/-1 cannot overflow.
            let g = n.unsigned_abs().gcd(&d.unsigned_abs()) as i128;
            let (mut n, mut d) = (*n as i128 / g, *d as i128 / g);
            if d < 0 {
                n = -n;
                d = -d;
            }
            if let (Ok(n), Ok(d)) = (i64::try_from(n), i64::try_from(d)) {
                return Some(if d == 1 {
                    Number::Integer(Integer::Small(n))
                } else {
                    Number::Rational(Rational {
                        num: Integer::Small(n),
                        den: Integer::Small(d),
                    })
                });
            }
            // Normalized +2**63 needs the arbitrary-precision representation.
        }
        let (num, den) = gcd::reduce(num.to_big(), den.to_big());
        Some(Number::from_big_rational(BigRational::new_raw(num, den)))
    }

    /// `Rational.from_coprime_ints(p, q)` without its precondition: `p/q`
    /// kept as given, for SymPy's deprecated `Rational(p, q, gcd=g)`, which
    /// divides out only `g` (`Rational(2, 4, gcd=1)` has `q == 4`). `den`
    /// must be positive.
    pub fn rational_unreduced(num: Integer, den: Integer) -> Number {
        if den.is_one() {
            return Number::Integer(num);
        }
        if !gcd::gcd_bigint(&num.to_big(), &den.to_big()).is_one() {
            UNREDUCED.store(true, AtomicOrdering::Relaxed);
        }
        Number::Rational(Rational { num, den })
    }

    /// `Float(v)` at 53 bits. Returns `None` for NaN and infinities.
    pub fn float(v: f64) -> Option<Number> {
        Float::new(v).map(Number::Float)
    }

    pub fn from_big_rational(r: BigRational) -> Number {
        // `BigRational` keeps itself reduced with a positive denominator.
        let (num, den) = r.into_raw();
        if den.is_one() {
            Number::Integer(Integer::from_big(num))
        } else {
            Number::Rational(Rational {
                num: Integer::from_big(num),
                den: Integer::from_big(den),
            })
        }
    }

    pub fn to_big_rational(&self) -> Option<BigRational> {
        match self {
            Number::Integer(i) => Some(BigRational::from_integer(i.to_big())),
            Number::Rational(r) => Some(r.to_big()),
            Number::Float(_) => None,
        }
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Number::Integer(i) => i.to_f64(),
            Number::Rational(r) => r.to_big().to_f64().unwrap_or(f64::NAN),
            Number::Float(f) => f.value(),
        }
    }

    pub fn is_exact(&self) -> bool {
        !matches!(self, Number::Float(_))
    }

    pub fn is_zero(&self) -> bool {
        match self {
            Number::Integer(i) => i.is_zero(),
            Number::Rational(_) => false,
            Number::Float(f) => f.is_zero(),
        }
    }

    /// True only for the exact integer 1 (not the float `1.0`).
    pub fn is_one(&self) -> bool {
        matches!(self, Number::Integer(i) if i.is_one())
    }

    pub fn is_minus_one(&self) -> bool {
        matches!(self, Number::Integer(Integer::Small(-1)))
    }

    pub fn is_negative(&self) -> bool {
        match self {
            Number::Integer(i) => i.is_negative(),
            Number::Rational(r) => r.num.is_negative(),
            Number::Float(f) => f.is_negative(),
        }
    }

    pub fn is_positive(&self) -> bool {
        !self.is_negative() && !self.is_zero()
    }

    /// Numerator and denominator of an exact number.
    pub fn as_fraction(&self) -> Option<(Integer, Integer)> {
        match self {
            Number::Integer(i) => Some((i.clone(), Integer::ONE)),
            Number::Rational(r) => Some((r.num.clone(), r.den.clone())),
            Number::Float(_) => None,
        }
    }

    /// The exact value; a Float's is the rational it represents. `None` for a
    /// Float whose exact value is too large to store.
    pub fn exact_value(&self) -> Option<BigRational> {
        match self {
            Number::Float(f) => f.to_big_rational(),
            _ => self.to_big_rational(),
        }
    }

    /// `int(self)`: truncated towards zero. An error when the integer is too
    /// large to store.
    pub fn truncated(&self) -> crate::Result<Integer> {
        Ok(match self {
            Number::Integer(i) => i.clone(),
            Number::Rational(r) => Integer::from_big(r.to_big().to_integer()),
            Number::Float(f) => Integer::from_big(mp::to_int(&f.mpf, None)?),
        })
    }

    /// Compare values exactly (SymPy's `_Frel` compares a Float with a
    /// Rational without rounding).
    pub fn cmp_value(&self, o: &Number) -> Ordering {
        let by_mpf = match (self, o) {
            (Number::Float(f), _) => f.cmp_exact(o),
            (_, Number::Float(f)) => f.cmp_exact(self).map(Ordering::reverse),
            _ => None,
        };
        by_mpf.unwrap_or_else(|| self.to_big_rational().cmp(&o.to_big_rational()))
    }

    pub fn as_integer(&self) -> Option<&Integer> {
        match self {
            Number::Integer(i) => Some(i),
            _ => None,
        }
    }

    // The sum of two rationals is reduced even when a caller explicitly
    // constructed unreduced operands. Stay in machine words when possible;
    // overflow goes through the existing arbitrary-precision algorithm.
    fn add_small_rationals(&self, other: &Number) -> Option<Number> {
        let (Number::Rational(left), Number::Rational(right)) = (self, other) else {
            return None;
        };
        let (a, b, c, d) = (
            left.num.to_i64()?,
            left.den.to_i64()?,
            right.num.to_i64()?,
            right.den.to_i64()?,
        );
        if b == d {
            Self::rational(a.checked_add(c)?.into(), b.into())
        } else {
            let num = a.checked_mul(d)?.checked_add(c.checked_mul(b)?)?;
            Self::rational(num.into(), b.checked_mul(d)?.into())
        }
    }

    /// Arithmetic on floats returns `None` when the result is NaN.
    pub fn add(&self, o: &Number) -> Option<Number> {
        match (self, o) {
            (Number::Integer(a), Number::Integer(b)) => Some(Number::Integer(a.add(b))),
            (Number::Float(f), _) => Number::float_op(f, o, mp::mpf_add),
            (_, Number::Float(f)) => Number::float_op(f, self, mp::mpf_add),
            _ => {
                if let Some(sum) = self.add_small_rationals(o) {
                    return Some(sum);
                }
                let (x, y) = (self.to_big_rational()?, o.to_big_rational()?);
                let (mut n, mut d) = gcd::add_reduced(x.numer(), x.denom(), y.numer(), y.denom());
                // Henrici's sum of reduced fractions is reduced; SymPy's sum
                // of two Rationals is too even when one isn't (a Rational
                // plus an Integer keeps the Rational's denominator).
                if UNREDUCED.load(AtomicOrdering::Relaxed)
                    && matches!((self, o), (Number::Rational(_), Number::Rational(_)))
                {
                    (n, d) = gcd::reduce(n, d);
                }
                Some(Number::from_big_rational(BigRational::new_raw(n, d)))
            }
        }
    }

    pub fn mul(&self, o: &Number) -> Option<Number> {
        match (self, o) {
            (Number::Integer(a), Number::Integer(b)) => Some(Number::Integer(a.mul(b))),
            (Number::Float(f), _) => Number::float_op(f, o, mp::mpf_mul),
            (_, Number::Float(f)) => Number::float_op(f, self, mp::mpf_mul),
            _ => {
                let (x, y) = (self.to_big_rational()?, o.to_big_rational()?);
                let (n, d) = gcd::mul_reduced(x.numer(), x.denom(), y.numer(), y.denom());
                Some(Number::from_big_rational(BigRational::new_raw(n, d)))
            }
        }
    }

    pub fn neg(&self) -> Number {
        match self {
            Number::Integer(i) => Number::Integer(i.neg()),
            Number::Rational(r) => Number::Rational(Rational {
                num: r.num.neg(),
                den: r.den.clone(),
            }),
            Number::Float(f) => Number::Float(Float {
                mpf: mp::mpf_neg(&f.mpf, 0, RND),
                prec: f.prec,
            }),
        }
    }

    /// `self ** e` for an integer exponent. Returns `None` when the result is
    /// not a finite number (`0 ** -n`) or the exponent is too large to
    /// evaluate exactly.
    pub fn pow_integer(&self, e: &Integer) -> Option<Number> {
        if let Number::Float(f) = self {
            let r = mp::mpf_pow_int(&f.mpf, &e.to_big(), f.prec, RND).ok()?;
            return float_new(r, f.prec);
        }
        let base = self.to_big_rational()?;
        if base.is_zero() {
            return if e.is_negative() {
                None
            } else if e.is_zero() {
                Some(Number::one())
            } else {
                Some(Number::zero())
            };
        }
        if base.is_one() {
            return Some(Number::one());
        }
        if base == -BigRational::one() {
            let odd = e.to_big().is_odd();
            return Some(Number::int(if odd { -1 } else { 1 }));
        }
        let mag = e
            .to_big()
            .abs()
            .to_u64()
            .filter(|&m| m <= MAX_EXACT_EXPONENT)?;
        let p = num_traits::pow::pow(base, usize::try_from(mag).ok()?);
        let p = if e.is_negative() { p.recip() } else { p };
        Some(Number::from_big_rational(p))
    }

    pub(crate) fn hash64(&self) -> u64 {
        match self {
            Number::Integer(i) => i.hash64(),
            Number::Rational(r) => mix(mix(0x13, r.num.hash64()), r.den.hash64()),
            Number::Float(f) => {
                let m = &f.mpf;
                let man = Integer::from_big(m.man.clone()).hash64();
                mix(
                    mix(
                        mix(0x14, man),
                        (m.exp
                            .to_i64()
                            .map(|e| e as u64)
                            .unwrap_or_else(|| Integer::from_big(m.exp.to_big()).hash64()))
                            ^ u64::from(m.sign),
                    ),
                    f.prec as u64,
                )
            }
        }
    }

    /// Total order used only to break structural-hash ties.
    pub(crate) fn structural_cmp(&self, o: &Number) -> Ordering {
        fn rank(n: &Number) -> u8 {
            match n {
                Number::Integer(_) => 0,
                Number::Rational(_) => 1,
                Number::Float(_) => 2,
            }
        }
        match (self, o) {
            (Number::Float(a), Number::Float(b)) => mp::mpf_cmp(&a.mpf, &b.mpf)
                .cmp(&0)
                .then(a.prec.cmp(&b.prec)),
            (Number::Float(_), _) | (_, Number::Float(_)) => rank(self).cmp(&rank(o)),
            _ => self.to_big_rational().cmp(&o.to_big_rational()),
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Number::Integer(i) => write!(f, "{i}"),
            Number::Rational(r) => write!(f, "{}/{}", r.num, r.den),
            Number::Float(x) => write!(f, "{}", crate::display::float_str(x, false)),
        }
    }
}

#[cfg(test)]
mod tests;
