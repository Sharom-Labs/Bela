//! The gcd of two integer polynomials by Chinese remaindering of monic
//! gcds modulo word-size primes, verified by exact division.
//!
//! Brown (1971), §4: a degree-preserving image bounds the gcd degree from
//! above. Keep the smallest degree seen, scale monic images to a common
//! leading coefficient, and check the reconstruction by exact division.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::Gcd;
use crate::densearith::dup_rr_div;
use crate::domain::{Coef, Dom};
use crate::zmod::{self, Crt, Primes};

/// Give up after this many primes.
const MAX_PRIMES: usize = 4000;

fn content(f: &[BigInt]) -> BigInt {
    let mut c = BigInt::zero();
    for x in f {
        c = crate::intgcd::gcd(&c, x);
        if c.is_one() {
            break;
        }
    }
    c
}

fn primitive(f: &[BigInt]) -> Vec<BigInt> {
    let c = content(f);
    let mut v: Vec<BigInt> = if c.is_zero() || c.is_one() {
        f.to_vec()
    } else {
        f.iter().map(|x| x / &c).collect()
    };
    if v.first().is_some_and(|x| x.is_negative()) {
        for x in &mut v {
            *x = -std::mem::take(x);
        }
    }
    v
}

fn strip(mut f: Vec<u64>) -> Vec<u64> {
    let i = f.iter().position(|&x| x != 0).unwrap_or(f.len());
    f.drain(..i);
    f
}

/// `a mod b` over `GF(p)` (highest degree first, `b` nonzero, stripped).
fn rem_mod(mut a: Vec<u64>, b: &[u64], p: u64) -> Vec<u64> {
    if a.len() < b.len() {
        return a;
    }
    let inv = zmod::inv(b[0], p);
    let steps = a.len() - b.len() + 1;
    for i in 0..steps {
        let c = zmod::mul(a[i], inv, p);
        if c != 0 {
            for (j, &y) in b.iter().enumerate() {
                a[i + j] = zmod::sub(a[i + j], zmod::mul(c, y, p), p);
            }
        }
    }
    strip(a[steps..].to_vec())
}

/// The monic gcd over `GF(p)`.
pub(crate) fn gcd_mod(a: Vec<u64>, b: Vec<u64>, p: u64) -> Vec<u64> {
    let (mut a, mut b) = (strip(a), strip(b));
    while !b.is_empty() {
        let r = rem_mod(a, &b, p);
        a = b;
        b = r;
    }
    let inv = zmod::inv(a[0], p);
    a.iter().map(|&x| zmod::mul(x, inv, p)).collect()
}

fn divides(h: &[BigInt], f: &[BigInt]) -> bool {
    let to = |v: &[BigInt]| v.iter().cloned().map(Coef::Int).collect::<Vec<_>>();
    matches!(dup_rr_div(&to(f), &to(h), &Dom::ZZ), Ok((_, r)) if r.is_empty())
}

/// The primitive gcd with a positive leading coefficient of the primitive
/// parts of `f` and `g` (nonzero, highest degree first), or `None` to
/// leave it to the other algorithms.
pub(crate) fn primitive_gcd(f: &[BigInt], g: &[BigInt]) -> Option<Vec<BigInt>> {
    modular_gcd(f, g, MAX_PRIMES, |h, ff, gg, par| {
        let divides_both = if h.len() == 1 {
            true
        } else if par {
            bela_par::map_plain(&[ff, gg], 2, |f| divides(&h, f))
                .into_iter()
                .all(|ok| ok)
        } else {
            divides(&h, ff) && divides(&h, gg)
        };
        divides_both.then_some(h)
    })
}

/// Modular-first dense ZZ GCD. The caller has an exact fallback, so cap
/// the reconstruction work. Certify directly against the original inputs
/// to reuse the exact quotients rather than dividing a second time.
pub(super) fn cofactors(f: &[Coef], g: &[Coef]) -> Option<Gcd<Vec<Coef>>> {
    let short = f.len().min(g.len());
    if short <= 32 || f.len().max(g.len()) / short >= 4 {
        return None;
    }
    // The low-level entry points also accept noncanonical coefficient
    // lists. Leave their behavior to the existing path.
    fn height(p: &[Coef]) -> Option<u64> {
        if p.first()?.is_zero() {
            return None;
        }
        p.iter().try_fold(0, |max, c| match c {
            Coef::Int(n) => Some(max.max(n.bits())),
            _ => None,
        })
    }
    // Narrow coefficients favor direct evaluation; cap wide probes more
    // tightly because reconstructing a large gcd can take many primes.
    let bits = height(f)?.min(height(g)?);
    let budget = if bits >= 768 {
        3
    } else if short > 64 && bits >= 128 {
        8
    } else {
        return None;
    };
    let ints = |p: &[Coef]| p.iter().map(|c| c.as_int().clone()).collect::<Vec<_>>();
    let k = &Dom::ZZ;
    let c = k.gcd(
        &crate::densetools::dup_content(f, k),
        &crate::densetools::dup_content(g, k),
    );
    modular_gcd(&ints(f), &ints(g), budget, |h, _, _, _| {
        let h: Vec<_> = h.into_iter().map(|n| Coef::Int(n * c.as_int())).collect();
        if h.len() == 1 && k.is_one(&h[0]) {
            return Some((h, f.to_vec(), g.to_vec()));
        }
        let (qf, rf) = dup_rr_div(f, &h, k).ok()?;
        if !rf.is_empty() {
            return None;
        }
        let (qg, rg) = dup_rr_div(g, &h, k).ok()?;
        rg.is_empty().then_some((h, qf, qg))
    })
}

fn modular_gcd<R>(
    f: &[BigInt],
    g: &[BigInt],
    budget: usize,
    verify: impl Fn(Vec<BigInt>, &[BigInt], &[BigInt], bool) -> Option<R>,
) -> Option<R> {
    let (ff, gg) = (primitive(f), primitive(g));
    if ff.is_empty() || gg.is_empty() {
        return None;
    }
    let mut state = State {
        b: ff[0].gcd(&gg[0]),
        dmin: usize::MAX,
        crt: Crt::new(),
        last: None,
    };
    let mut primes = Primes::new().take(budget);
    let wave = waves(&ff, &gg);
    let mut accept = |h, p| state.accept(h, p, |candidate| verify(candidate, &ff, &gg, wave > 1));
    if wave > 1 {
        // Waves of primes (design §6.2): the images of a wave are computed
        // on the pool, then the serial acceptance runs over them in prime
        // order, so it sees exactly the serial loop's images in its order
        // and stops where it stops; images after that are wasted.
        loop {
            let ps: Vec<u64> = primes.by_ref().take(wave).collect();
            if ps.is_empty() {
                return None;
            }
            let images = bela_par::map_plain(&ps, 2, |&p| image(&ff, &gg, p));
            for (&p, h) in ps.iter().zip(images) {
                if let Some(h) = h
                    && let Some(r) = accept(h, p)
                {
                    return Some(r);
                }
            }
        }
    }
    for p in primes {
        if let Some(h) = image(&ff, &gg, p)
            && let Some(r) = accept(h, p)
        {
            return Some(r);
        }
    }
    None
}

/// The wave size: twice the thread count (fewer joins, which cost most
/// on a loaded machine, for at most `2w - 1` wasted images), or 1 (the
/// serial loop) when one image costs less than about 50 us (`deg f * deg g` for Euclid plus the
/// residues of the coefficients) or no region can run.
fn waves(ff: &[BigInt], gg: &[BigInt]) -> usize {
    let w = bela_par::threads();
    if w <= 1 || bela_par::in_worker() {
        return 1;
    }
    let limbs = |f: &[BigInt]| f.iter().map(|x| x.bits() as usize / 64 + 1).sum::<usize>();
    let ops = ff.len() * gg.len() + limbs(ff) + limbs(gg);
    if ops < 10_000 { 1 } else { 2 * w }
}

/// The monic gcd modulo `p` of `ff` and `gg`, or `None` when `p` divides
/// a leading coefficient.
fn image(ff: &[BigInt], gg: &[BigInt], p: u64) -> Option<Vec<u64>> {
    if zmod::residue(&ff[0], p) == 0 || zmod::residue(&gg[0], p) == 0 {
        return None;
    }
    let fp: Vec<u64> = ff.iter().map(|x| zmod::residue(x, p)).collect();
    let gp: Vec<u64> = gg.iter().map(|x| zmod::residue(x, p)).collect();
    Some(gcd_mod(fp, gp, p))
}

/// The serial loop's acceptance state, over the images in prime order.
struct State {
    /// `gcd(lc f, lc g)`, the leading coefficient the images are scaled to.
    b: BigInt,
    dmin: usize,
    crt: Crt,
    last: Option<Vec<BigInt>>,
}

impl State {
    /// Take the image `h` modulo `p`: `Some(result)` to stop with it.
    fn accept<R>(
        &mut self,
        h: Vec<u64>,
        p: u64,
        verify: impl FnOnce(Vec<BigInt>) -> Option<R>,
    ) -> Option<R> {
        let d = h.len() - 1;
        if d == 0 {
            return verify(vec![BigInt::one()]);
        }
        if d > self.dmin {
            return None;
        }
        if d < self.dmin {
            self.dmin = d;
            self.crt = Crt::new();
            self.last = None;
        }
        let bp = zmod::residue(&self.b, p);
        let image: Vec<u64> = h.iter().map(|&x| zmod::mul(x, bp, p)).collect();
        self.crt.add_image(&image, p);
        let cand: Vec<BigInt> = self
            .crt
            .values
            .iter()
            .map(|v| zmod::symmetric(v, &self.crt.modulus))
            .collect();
        // The images stopped changing: try the candidate. Its degree is
        // preserved by CRT (p does not divide b); exact division therefore
        // certifies maximality as well as divisibility.
        if self.last.as_ref() == Some(&cand)
            && let Some(result) = verify(primitive(&cand))
        {
            return Some(result);
        }
        self.last = Some(cand);
        None
    }
}

#[cfg(test)]
#[path = "modgcd_zz/tests.rs"]
mod tests;

// The phase-2 benchmark (docs/design/parallelism.md §13).
#[cfg(all(test, unix))]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bench/phase2/modgcd.rs"
));
