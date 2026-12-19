//! Total-degree upper bounds on ZZ polynomial GCDs from modular affine lines.
//!
//! If the leading homogeneous form of a nonzero input does not vanish at
//! the direction, the leading form of *each* of its factors survives too:
//! their product is the input's leading form. This includes reduction mod p.
//! Thus every good image bounds the true GCD degree, even if the other image
//! loses degree (or vanishes). Sampling only affects whether we get a useful
//! bound, never the validity of a returned bound.

use super::SPoly;
use crate::domain::{Coef, Dom};
use crate::euclidtools::modgcd_zz::gcd_mod;
use crate::zmod;
use num_traits::ToPrimitive as _;

const MAX_DEGREE: usize = 32;
const MAX_TERMS: usize = 8192;

pub(super) fn degree(f: &SPoly) -> Option<usize> {
    f.terms
        .keys()
        .map(|m| m.iter().try_fold(0usize, |s, &e| s.checked_add(e)))
        .try_fold(0, |d, next| Some(d.max(next?)))
}

struct Input {
    terms: Vec<(Vec<(usize, usize)>, u64)>,
    degree: usize,
}

impl Input {
    fn new(f: &SPoly, degree: usize, p: u64) -> Self {
        Self {
            terms: f
                .terms
                .iter()
                .filter_map(|(monom, c)| {
                    let Coef::Int(c) = c else {
                        unreachable!("ZZ polynomial")
                    };
                    let residue = c
                        .to_i64()
                        .map_or_else(|| zmod::residue(c, p), |c| c.rem_euclid(p as i64) as u64);
                    (residue != 0).then(|| {
                        (
                            monom
                                .iter()
                                .copied()
                                .enumerate()
                                .filter(|&(_, e)| e != 0)
                                .collect(),
                            residue,
                        )
                    })
                })
                .collect(),
            degree,
        }
    }

    fn image(&self, line: &[(u64, u64)], p: u64) -> Vec<u64> {
        let mut image = vec![0; self.degree + 1];
        for (monom, c) in &self.terms {
            let mut work = [0; MAX_DEGREE + 1];
            work[0] = *c;
            let mut d = 0;
            for &(i, e) in monom {
                let (a, b) = line[i];
                for _ in 0..e {
                    for k in (1..=d + 1).rev() {
                        work[k] =
                            zmod::add(zmod::mul(a, work[k], p), zmod::mul(b, work[k - 1], p), p);
                    }
                    work[0] = zmod::mul(a, work[0], p);
                    d += 1;
                }
            }
            for k in 0..=d {
                let slot = self.degree - k;
                image[slot] = zmod::add(image[slot], work[k], p);
            }
        }
        image
    }
}

/// Smallest image degree on up to three fresh lines per prime. Repeat with a
/// new prime as well, since the shared integer content can kill both images.
pub(super) fn bound(f: &SPoly, g: &SPoly) -> Option<usize> {
    if f.ring != g.ring
        || f.ring.dom != Dom::ZZ
        || f.is_zero()
        || g.is_zero()
        || f.terms.len().max(g.terms.len()) > MAX_TERMS
        || f.ring.ngens() < 2
    {
        return None;
    }
    let df = degree(f)?;
    let dg = degree(g)?;
    if df.max(dg) > MAX_DEGREE {
        return None;
    }
    let n = f.ring.ngens();
    let mut best = None;
    // A fixed pseudo-random stream keeps performance reproducible. A hostile
    // input can force the fallback, but cannot make the proof unsound.
    let mut rng = 0x9E37_79B9_7F4A_7C15u64;
    for p in zmod::Primes::new().take(2) {
        let f = Input::new(f, df, p);
        let g = Input::new(g, dg, p);
        let mut sample = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng % p
        };
        for _ in 0..3 {
            let line: Vec<_> = (0..n).map(|_| (sample(), sample())).collect();
            let a = f.image(&line, p);
            let b = g.image(&line, p);
            if a[0] == 0 && b[0] == 0 {
                continue;
            }
            let degree = gcd_mod(a, b, p).len() - 1;
            if degree == 0 {
                return Some(0);
            }
            best = Some(best.map_or(degree, |old: usize| old.min(degree)));
        }
    }
    best
}
