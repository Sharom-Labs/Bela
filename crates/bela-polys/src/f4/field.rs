//! Arithmetic modulo a word-size prime, with delayed reduction: an
//! accumulator stays below `p**2`, so a row of the matrix takes many
//! multiples of other rows before a division by `p`.

use std::fmt::Debug;

pub(super) trait Field: Copy {
    type Coef: Copy + PartialEq + Debug;
    type Acc: Copy + Default;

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
