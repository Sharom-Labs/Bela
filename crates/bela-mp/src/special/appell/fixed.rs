//! The two sums of [`super::path`] in fixed point on stack integers. Each
//! returns `None` where a number does not fit, and the caller sums with
//! floating point numbers instead.

use super::super::ctx::{RND, prec};
use super::super::hypsum_fixed::Fx;
use super::super::value::V;
use super::path::{Arguments, Jet};
use crate::mpf::{from_man_exp, to_fixed};

/// Bits below the working precision.
const EXTRA: i64 = 12;
/// Terms below this many units of the last bit count as zero: the rounding
/// errors of the terms before keep them from vanishing.
const NOISE_BITS: i64 = 8;

/// A real or complex fixed-point number.
trait Fixed: Copy {
    const ZERO: Self;
    fn read(v: &V, wp: i64) -> Option<Self>;
    fn write(self, wp: i64) -> V;
    fn plus(&self, other: &Self) -> Option<Self>;
    fn times(&self, other: &Self, wp: i64) -> Option<Self>;
    fn scaled(&self, n: i64) -> Option<Self>;
    fn over(&self, n: i64) -> Option<Self>;
    fn bits(&self) -> i64;
}

impl<const C: usize> Fixed for Fx<C> {
    const ZERO: Self = Fx::ZERO;
    fn read(v: &V, wp: i64) -> Option<Self> {
        match v.cv() {
            V::R(x) if !x.is_nan() && !x.is_inf() && !x.is_ninf() => {
                (V::R(x.clone()).magf() < 1000.0).then(|| Fx::from_big(&to_fixed(&x, wp)))?
            }
            _ => None,
        }
    }
    fn write(self, wp: i64) -> V {
        V::R(from_man_exp(self.to_big(), -wp, prec(), RND))
    }
    fn plus(&self, other: &Self) -> Option<Self> {
        self.add(other)
    }
    fn times(&self, other: &Self, wp: i64) -> Option<Self> {
        Some(self.mul(other)?.shr(wp))
    }
    fn scaled(&self, n: i64) -> Option<Self> {
        self.mul(&Fx::from_i128(i128::from(n)))
    }
    fn over(&self, n: i64) -> Option<Self> {
        self.div_floor_small(i128::from(n))
    }
    fn bits(&self) -> i64 {
        Fx::bits(self)
    }
}

impl<const C: usize> Fixed for (Fx<C>, Fx<C>) {
    const ZERO: Self = (Fx::ZERO, Fx::ZERO);
    fn read(v: &V, wp: i64) -> Option<Self> {
        Some((Fixed::read(&v.re(), wp)?, Fixed::read(&v.im(), wp)?))
    }
    fn write(self, wp: i64) -> V {
        self.0.write(wp) + self.1.write(wp) * V::j()
    }
    fn plus(&self, other: &Self) -> Option<Self> {
        Some((self.0.add(&other.0)?, self.1.add(&other.1)?))
    }
    fn times(&self, other: &Self, wp: i64) -> Option<Self> {
        let ((a, b), (c, d)) = (self, other);
        Some((
            a.mul(c)?.sub(&b.mul(d)?)?.shr(wp),
            a.mul(d)?.add(&b.mul(c)?)?.shr(wp),
        ))
    }
    fn scaled(&self, n: i64) -> Option<Self> {
        Some((self.0.scaled(n)?, self.1.scaled(n)?))
    }
    fn over(&self, n: i64) -> Option<Self> {
        Some((self.0.over(n)?, self.1.over(n)?))
    }
    fn bits(&self) -> i64 {
        self.0.bits().max(self.1.bits())
    }
}

/// `$run::<T>($arguments)` with the smallest numbers that fit the precision.
macro_rules! with_capacity {
    ($complex:expr, $bits:expr, $run:ident, $($argument:expr),*) => {{
        let wp = prec() + EXTRA + $bits;
        match (wp, $complex) {
            (..=100, false) => $run::<Fx<4>>(wp, $($argument),*),
            (..=100, true) => $run::<(Fx<4>, Fx<4>)>(wp, $($argument),*),
            (101..=220, false) => $run::<Fx<8>>(wp, $($argument),*),
            (101..=220, true) => $run::<(Fx<8>, Fx<8>)>(wp, $($argument),*),
            (221..=460, false) => $run::<Fx<16>>(wp, $($argument),*),
            (221..=460, true) => $run::<(Fx<16>, Fx<16>)>(wp, $($argument),*),
            _ => None,
        }
    }};
}

/// The sums of `v_n`, `n*v_n`, and `n*(n - 1)/2*v_n`, and when to stop.
struct Sums<T> {
    sums: [T; 3],
    small: u32,
}

impl<T: Fixed> Sums<T> {
    /// Adds term `n`; true once four terms in a row were small.
    fn add(&mut self, n: i64, term: &T) -> Option<bool> {
        self.sums[0] = self.sums[0].plus(term)?;
        self.sums[1] = self.sums[1].plus(&term.scaled(n)?)?;
        self.sums[2] = self.sums[2].plus(&term.scaled(n * (n - 1) / 2)?)?;
        let small = term.bits() <= NOISE_BITS;
        self.small = if small { self.small + 1 } else { 0 };
        Some(self.small >= 4)
    }
}

/// The sums of one step: `jet` holds the first three coefficients, below 1 in
/// size, and `factors[k][i]` the factor of `n*(n - 1)*...*(n - i + 1)` in what
/// multiplies the coefficient `n = m + 2 - k`. A step that is `2^shorter` times
/// shorter than the radius makes the second derivative small beside `f` by the
/// square of that, and its bits are needed for the next step.
pub(super) fn step_sums(
    jet: &Jet,
    factors: &[[Option<&V>; 4]],
    shorter: i64,
) -> Option<(Jet, i64)> {
    let complex =
        jet.iter().any(V::is_complex) || factors.iter().flatten().flatten().any(|v| v.is_complex());
    with_capacity!(complex, 2 * shorter, step_with, jet, factors)
}

fn step_with<T: Fixed>(wp: i64, jet: &Jet, factors: &[[Option<&V>; 4]]) -> Option<(Jet, i64)> {
    let mut table: Vec<Vec<T>> = Vec::with_capacity(4);
    for row in factors {
        let top = row.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        table.push(
            row[..top]
                .iter()
                .map(|v| v.map_or(Some(T::ZERO), |v| T::read(v, wp)))
                .collect::<Option<_>>()?,
        );
    }
    let mut v = [
        T::ZERO,
        T::read(&jet[0], wp)?,
        T::read(&jet[1], wp)?,
        T::read(&jet[2], wp)?,
    ];
    let mut sums = Sums {
        sums: [
            v[1].plus(&v[2])?.plus(&v[3])?,
            v[2].plus(&v[3].scaled(2)?)?,
            v[3],
        ],
        small: 0,
    };
    for m in 0..20 * wp {
        let mut next = T::ZERO;
        for (k, row) in table.iter().enumerate() {
            let n = m + 2 - k as i64;
            if n < 0 {
                continue;
            }
            let mut value = T::ZERO;
            for (i, factor) in row.iter().enumerate().rev() {
                value = value.scaled(n - i as i64)?.plus(factor)?;
            }
            next = next.plus(&value.times(&v[3 - k], wp)?)?;
        }
        let n = m + 3;
        next = next.over(n * (n - 1) * (n - 2))?;
        if sums.add(n, &next)? {
            return Some((sums.sums.map(|v| v.write(wp)), n));
        }
        v = [v[1], v[2], v[3], next];
    }
    None
}

/// The sums of the series about 0 with the arguments `x` and `y`.
pub(super) fn series_sums(f: &Arguments, x: &V, y: &V) -> Option<(Jet, i64)> {
    let complex = [&f.a, &f.b1, &f.b2, &f.c, x, y]
        .iter()
        .any(|v| v.is_complex());
    with_capacity!(complex, 0, series_with, f, x, y)
}

fn series_with<T: Fixed>(wp: i64, f: &Arguments, x: &V, y: &V) -> Option<(Jet, i64)> {
    let (xy, both) = (x * y, x + y);
    let mut linear = T::read(&(&f.b1 * x + &f.b2 * y), wp)?;
    let mut quadratic = T::read(&((&f.b1 + &f.b2 - 1) * &xy), wp)?;
    let (xy, both) = (T::read(&xy, wp)?, T::read(&both, wp)?);
    let one = T::read(&V::one(), wp)?;
    let mut above = T::read(&f.a, wp)?;
    let (mut previous, mut older, mut factor) = (one, T::ZERO, one);
    let mut sums = Sums {
        sums: [one, T::ZERO, T::ZERO],
        small: 0,
    };
    for n in 1..20 * wp {
        // linear = (n - 1)*(x + y) + b1*x + b2*y,
        // quadratic = (n - 2 + b1 + b2)*x*y, above = a + n - 1.
        let h = linear
            .times(&previous, wp)?
            .plus(&quadratic.times(&older, wp)?.scaled(-1)?)?
            .over(n)?;
        let below = T::read(&V::one().div(&(&f.c + (n - 1))).ok()?, wp)?;
        factor = factor.times(&above, wp)?.times(&below, wp)?;
        if sums.add(n, &factor.times(&h, wp)?)? {
            return Some((sums.sums.map(|v| v.write(wp)), n));
        }
        older = std::mem::replace(&mut previous, h);
        linear = linear.plus(&both)?;
        quadratic = quadratic.plus(&xy)?;
        above = above.plus(&one)?;
    }
    None
}
