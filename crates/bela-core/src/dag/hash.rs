//! Structural hashing and hash maps keyed by expressions.
//!
//! Structural hashes decide canonical argument order, so they must be the same
//! on every platform and run. They use a fixed mixing function rather than
//! `std`'s randomized hasher.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// Combine `value` into the running hash `h`. Fixed and platform independent.
#[inline]
pub(crate) fn mix(h: u64, value: u64) -> u64 {
    let mut z = (h.rotate_left(5) ^ value).wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Hash a byte string (FNV-1a, then mixed).
pub(crate) fn hash_bytes(tag: u64, bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
    mix(tag, h)
}

/// A hasher that passes through the precomputed structural hash of an [`Expr`](crate::Expr).
#[derive(Default, Clone, Copy)]
pub struct ExprHasher(u64);

impl Hasher for ExprHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        // Only reached when hashing something other than an `Expr`.
        for &b in bytes {
            self.0 = mix(self.0, b as u64);
        }
    }

    #[inline]
    fn write_u64(&mut self, v: u64) {
        self.0 = v;
    }
}

/// Build-hasher for maps keyed by [`Expr`](crate::Expr).
pub type ExprBuildHasher = BuildHasherDefault<ExprHasher>;
/// A hash map keyed by expression identity.
pub type ExprMap<V> = HashMap<crate::Expr, V, ExprBuildHasher>;
/// A hash set of expressions.
pub type ExprSet = HashSet<crate::Expr, ExprBuildHasher>;

/// A fast fixed hasher for keys other than a single [`Expr`](crate::Expr)
/// (`std`'s SipHash shows in profiles of hot maps).
#[derive(Default, Clone, Copy)]
pub struct MixHasher(u64);

impl Hasher for MixHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..chunk.len()].copy_from_slice(chunk);
            self.0 = mix(self.0, u64::from_le_bytes(b));
        }
    }

    #[inline]
    fn write_u64(&mut self, v: u64) {
        self.0 = mix(self.0, v);
    }

    #[inline]
    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }

    #[inline]
    fn write_usize(&mut self, v: usize) {
        self.write_u64(v as u64);
    }

    #[inline]
    fn write_isize(&mut self, v: isize) {
        self.write_u64(v as u64);
    }
}

/// Build-hasher for [`MixHasher`].
pub type MixBuildHasher = BuildHasherDefault<MixHasher>;
