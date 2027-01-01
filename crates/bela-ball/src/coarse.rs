//! Bounds on errors with 32 bits. A radius needs no more, and with it a ball
//! costs about one operation on long numbers, not one for either end.
use crate::{Dyadic, Error, Int, Precision, Result};

/// The bits that are kept.
const BITS: u32 = 32;
/// The radius of a narrow ball is less than `2**-NARROW` of its midpoint.
pub(crate) const NARROW: i128 = 16;
/// From this precision on, balls are usually narrow.
const LEAST: u32 = 64;

/// At least `m * 2**e`, with `m < 2**32`; zero only for zero.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Coarse {
    m: u64,
    e: i128,
}

impl Coarse {
    pub(crate) const ZERO: Coarse = Coarse { m: 0, e: 0 };

    /// The value or the next one above that has the bits.
    fn up(mut m: u128, mut e: i128) -> Self {
        let extra = (u128::BITS - m.leading_zeros()).saturating_sub(BITS);
        if extra > 0 {
            let kept = m >> extra;
            let lost = kept << extra != m;
            m = kept + u128::from(lost);
            e += i128::from(extra);
            if m >> BITS != 0 {
                m >>= 1;
                e += 1;
            }
        }
        Self { m: m as u64, e }
    }
    pub(crate) fn power_of_two(e: i128) -> Self {
        Self { m: 1, e }
    }
    /// An upper bound on `abs(x)`.
    pub(crate) fn above(x: &Dyadic) -> Self {
        Self::of(x, true)
    }
    /// A lower bound on `abs(x)`.
    pub(crate) fn below(x: &Dyadic) -> Self {
        Self::of(x, false)
    }
    fn of(x: &Dyadic, up: bool) -> Self {
        let bits = x.coefficient().bits();
        let e = i128::from(x.exponent());
        let digits = || x.coefficient().iter_u64_digits();
        if bits <= 64 {
            let m = digits().next().unwrap_or(0);
            return if up {
                Self::up(m.into(), e)
            } else {
                let extra = (64 - m.leading_zeros()).saturating_sub(BITS);
                Self {
                    m: m >> extra,
                    e: e + i128::from(extra),
                }
            };
        }
        // The highest bits, from the last two digits.
        let count = digits().len();
        let mut last = digits().skip(count - 2);
        let (low, high) = (last.next().unwrap_or(0), last.next().unwrap_or(0));
        let top = u128::from(high) << 64 | u128::from(low);
        let extra = u128::BITS - top.leading_zeros() - BITS;
        let m = (top >> extra) + u128::from(up);
        let e = e + i128::from(extra) + 64 * (count as i128 - 2);
        if up {
            Self::up(m, e)
        } else {
            Self { m: m as u64, e }
        }
    }
    pub(crate) fn plus(self, other: Self) -> Self {
        if self.m == 0 {
            return other;
        }
        if other.m == 0 {
            return self;
        }
        let (high, low) = if self.e >= other.e {
            (self, other)
        } else {
            (other, self)
        };
        let gap = high.e - low.e;
        if gap <= 64 {
            return Self::up((u128::from(high.m) << gap) + u128::from(low.m), low.e);
        }
        // The lower one is less than one unit of `high.m * 2**32`.
        Self::up((u128::from(high.m) << BITS) + 1, high.e - i128::from(BITS))
    }
    pub(crate) fn times(self, other: Self) -> Self {
        if self.m == 0 || other.m == 0 {
            return Self::ZERO;
        }
        Self::up(u128::from(self.m) * u128::from(other.m), self.e + other.e)
    }
    /// Above the quotient by a lower bound that isn't zero.
    pub(crate) fn over(self, lower: Self) -> Self {
        let n = u128::from(self.m) << 64;
        Self::up(n.div_ceil(lower.m.into()), self.e - 64 - lower.e)
    }
    /// A little more, for the terms of second order in the radius of a narrow
    /// ball: more by `2**(3 - NARROW)`.
    pub(crate) fn and_more(self) -> Self {
        let more = Self {
            m: self.m,
            e: self.e + 3 - NARROW,
        };
        self.plus(more)
    }
    pub(crate) fn dyadic(self) -> Result<Dyadic> {
        Dyadic::from_wide(Int::from(self.m), self.e)
    }
}

impl Dyadic {
    /// `floor(log2(abs(self)))` of a number that isn't zero.
    pub(crate) fn magnitude(&self) -> i128 {
        i128::from(self.exponent()) + i128::from(self.coefficient().bits()) - 1
    }
    /// The number rounded to `p` bits, and a bound on the error.
    pub(crate) fn rounded(self, p: Precision) -> Result<(Self, Coarse)> {
        if self.coefficient().bits() <= u64::from(p.bits()) {
            return Ok((self, Coarse::ZERO));
        }
        let drop = self.coefficient().bits() - u64::from(p.bits());
        let unit = Coarse::power_of_two(i128::from(self.exponent()) + i128::from(drop));
        Ok((self.round(p, false)?, unit))
    }
    /// `self/other` with at least `p` bits, and a bound on the error. The
    /// divisor isn't zero.
    pub(crate) fn quotient(&self, other: &Self, p: Precision) -> Result<(Self, Coarse)> {
        if self.is_zero() {
            return Ok((self.clone(), Coarse::ZERO));
        }
        let (a, b) = (self.coefficient(), other.coefficient());
        let scale = (i128::from(p.bits()) + i128::from(b.bits()) - i128::from(a.bits()) + 1).max(0);
        let n = crate::shift(a, i64::try_from(scale).map_err(|_| Error::ResourceLimit)?)?;
        let q = &n / b;
        let exact = &q * b == n;
        let e = i128::from(self.exponent()) - i128::from(other.exponent()) - scale;
        let error = if exact {
            Coarse::ZERO
        } else {
            Coarse::power_of_two(e)
        };
        Ok((Self::from_wide(q, e)?, error))
    }
    /// The square root of a positive number with at least `p` bits, and a
    /// bound on the error.
    pub(crate) fn root(&self, p: Precision) -> Result<(Self, Coarse)> {
        let bits = i128::from(self.coefficient().bits());
        let mut scale = (2 * i128::from(p.bits()) + 1 - bits).max(0);
        if (i128::from(self.exponent()) - scale) % 2 != 0 {
            scale += 1;
        }
        let scale = i64::try_from(scale).map_err(|_| Error::ResourceLimit)?;
        let n = crate::shift(self.coefficient(), scale)?;
        let root = crate::integer_sqrt(&n);
        let e = (i128::from(self.exponent()) - i128::from(scale)) / 2;
        let error = if &root * &root == n {
            Coarse::ZERO
        } else {
            Coarse::power_of_two(e)
        };
        Ok((Self::from_wide(root, e)?, error))
    }
}

/// Whether the error of a ball is so small next to its midpoint that the
/// operations need its size only, at the precision `p`.
pub(crate) fn is_narrow(x: &crate::Ball, p: Precision) -> bool {
    p.bits() >= LEAST
        && !x.midpoint.is_zero()
        && (x.radius.is_zero() || x.radius.magnitude() < x.midpoint.magnitude() - NARROW)
}

impl crate::Ball {
    /// The ball around `m` rounded to `p` bits with the error on top.
    pub(crate) fn around(m: Dyadic, error: Coarse, p: Precision) -> Result<Self> {
        let (midpoint, rounding) = m.rounded(p)?;
        Ok(Self {
            midpoint,
            radius: error.plus(rounding).dyadic()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abs;

    #[test]
    fn bounds_are_on_their_sides_and_close() {
        let value = |c: Coarse| c.m as f64 * 2f64.powi(c.e as i32);
        for c in [0i64, 1, 3, -5, (1 << 33) - 1, -(1 << 40) - 1, i64::MAX] {
            for shift in [0usize, 7, 64, 90, 200] {
                let n = (Int::from(c) << shift) + Int::from(i64::from(shift > 64));
                let x = Dyadic::new(n, -30).unwrap();
                let (up, down) = (Coarse::above(&x), Coarse::below(&x));
                let size = Dyadic::new(abs(x.coefficient()), x.exponent()).unwrap();
                assert!(up.dyadic().unwrap().compare(&size).unwrap().is_ge());
                assert!(down.dyadic().unwrap().compare(&size).unwrap().is_le());
                assert!(value(up) <= value(down) * (1.0 + 2f64.powi(-29)));
            }
        }
        let [a, b] = [(7, 0), (5, -90)].map(|(m, e)| Coarse { m, e });
        assert!(value(a.plus(b)) > 7.0 && value(a.plus(b)) < 7.000_001);
        assert!(value(b.plus(a)) > 7.0);
        assert!(value(a.over(Coarse { m: 3, e: 1 })) >= 7.0 / 6.0);
        assert!(value(a.times(a)) == 49.0);
    }
}
