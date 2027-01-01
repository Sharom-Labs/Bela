//! Arithmetic modulo a word-size prime, with delayed reduction: an
//! accumulator stays below `p**2`, so a row of the matrix takes many
//! multiples of other rows before a division by `p`.

use std::fmt::Debug;

pub(super) trait Field: Copy {
    type Coef: Copy + PartialEq + Debug;
    type Acc: Copy + Default;
    /// About the nanoseconds for a step with one coefficient.
    const COST: usize;

    fn element(self, c: u64) -> Self::Coef;
    fn residue(self, c: Self::Coef) -> u64;
    fn load(self, c: Self::Coef) -> Self::Acc;
    /// `a - m*c`.
    fn sub_mul(self, a: Self::Acc, m: Self::Coef, c: Self::Coef) -> Self::Acc;
    /// The residue, or `None` for zero.
    fn reduce(self, a: Self::Acc) -> Option<Self::Coef>;
    fn mul(self, a: Self::Coef, b: Self::Coef) -> Self::Coef;
    fn inverse(self, a: Self::Coef) -> Self::Coef;
}

/// `a**-1` modulo the prime `p`, for `0 < a < p`.
fn inverse(a: u64, p: u64) -> u64 {
    let (mut r0, mut r1) = (i128::from(p), i128::from(a));
    let (mut t0, mut t1) = (0i128, 1i128);
    while r1 != 0 {
        let q = r0 / r1;
        (r0, r1) = (r1, r0 - q * r1);
        (t0, t1) = (t1, t0 - q * t1);
    }
    t0.rem_euclid(i128::from(p)) as u64
}

macro_rules! prime_field {
    ($(#[$doc:meta])* $name:ident, $coef:ty, $acc:ty) => {
        $(#[$doc])*
        #[derive(Clone, Copy)]
        pub(super) struct $name {
            p: $acc,
            square: $acc,
        }

        impl $name {
            pub(super) fn new(p: u64) -> $name {
                let p = p as $acc;
                $name { p, square: p * p }
            }
        }

        impl Field for $name {
            type Coef = $coef;
            type Acc = $acc;
            const COST: usize = 1;

            fn element(self, c: u64) -> $coef {
                c as $coef
            }

            fn residue(self, c: $coef) -> u64 {
                c as u64
            }

            #[inline(always)]
            fn load(self, c: $coef) -> $acc {
                c as $acc
            }

            #[inline(always)]
            fn sub_mul(self, a: $acc, m: $coef, c: $coef) -> $acc {
                let (d, below) = a.overflowing_sub(m as $acc * c as $acc);
                if below { d.wrapping_add(self.square) } else { d }
            }

            #[inline(always)]
            fn reduce(self, a: $acc) -> Option<$coef> {
                if a == 0 {
                    return None;
                }
                let r = (a % self.p) as $coef;
                (r != 0).then_some(r)
            }

            #[inline(always)]
            fn mul(self, a: $coef, b: $coef) -> $coef {
                (a as $acc * b as $acc % self.p) as $coef
            }

            fn inverse(self, a: $coef) -> $coef {
                inverse(a as u64, self.p as u64) as $coef
            }
        }
    };
}

prime_field!(
    /// `GF(p)` for `p < 2**32`.
    Half,
    u32,
    u64
);
prime_field!(
    /// `GF(p)` for `p < 2**64`.
    Word,
    u64,
    u128
);

/// `L` prime fields at once, for primes below `2**32`. An element is zero
/// where it's zero in each of them.
#[derive(Clone, Copy)]
pub(super) struct Lanes<const L: usize> {
    fields: [Half; L],
}

impl<const L: usize> Lanes<L> {
    pub(super) fn new(primes: [u64; L]) -> Lanes<L> {
        Lanes {
            fields: primes.map(Half::new),
        }
    }

    fn map<T: Copy>(self, f: impl Fn(Half, usize) -> T) -> [T; L] {
        std::array::from_fn(|i| f(self.fields[i], i))
    }
}

/// `Default` for arrays stops at a length of 32 and isn't generic.
#[derive(Clone, Copy)]
pub(super) struct Accumulators<const L: usize>([u64; L]);

impl<const L: usize> Default for Accumulators<L> {
    fn default() -> Self {
        Accumulators([0; L])
    }
}

impl<const L: usize> Field for Lanes<L> {
    type Coef = [u32; L];
    type Acc = Accumulators<L>;
    const COST: usize = L;

    fn element(self, c: u64) -> [u32; L] {
        self.map(|f, _| f.element(c))
    }

    fn residue(self, c: [u32; L]) -> u64 {
        u64::from(c[0])
    }

    #[inline(always)]
    fn load(self, c: [u32; L]) -> Accumulators<L> {
        Accumulators(c.map(u64::from))
    }

    #[inline(always)]
    fn sub_mul(self, a: Accumulators<L>, m: [u32; L], c: [u32; L]) -> Accumulators<L> {
        Accumulators(self.map(|f, i| f.sub_mul(a.0[i], m[i], c[i])))
    }

    #[inline(always)]
    fn reduce(self, a: Accumulators<L>) -> Option<[u32; L]> {
        if a.0 == [0; L] {
            return None;
        }
        let r = self.map(|f, i| f.reduce(a.0[i]).unwrap_or(0));
        (r != [0; L]).then_some(r)
    }

    #[inline(always)]
    fn mul(self, a: [u32; L], b: [u32; L]) -> [u32; L] {
        self.map(|f, i| f.mul(a[i], b[i]))
    }

    fn inverse(self, a: [u32; L]) -> [u32; L] {
        self.map(|f, i| f.inverse(a[i]))
    }
}
