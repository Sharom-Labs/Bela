//! The sieve polynomials `Q(x) = ((a*x + b)**2 - k*N)/a = a*x**2 + 2*b*x + c`
//! of the self-initializing sieve: `a` is a product of `s` factor-base
//! primes near `sqrt(2*k*N)/M`, and its `2**(s-1)` values of `b` are
//! visited in Gray-code order, so that each switch updates every root by
//! one addition (Contini, "Factoring integers with the self-initializing
//! quadratic sieve", 1997).

use std::collections::HashSet;

use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;
use num_traits::{ToPrimitive as _, Zero as _};

use super::Random;
use super::factor_base::FactorBase;
use super::word::{big_mod, inverse_mod};

/// A root offset of a prime that the sieve skips (it divides `a`).
pub(super) const NO_ROOT: u32 = u32::MAX;

/// The roots of `Q(x) = 0 mod p` as offsets into the sieve interval:
/// `x = offset - M`, so an offset is `(root + M) mod p`.
pub(super) struct Roots {
    pub first: Vec<u32>,
    /// [`NO_ROOT`] for a prime with a single root.
    pub second: Vec<u32>,
}

/// One `a` with its current `b`.
pub(super) struct Family {
    pub a: BigInt,
    /// The factor-base indices of the primes of `a`.
    pub a_indices: Vec<usize>,
    /// `B_j` with `b = sum(+-B_j)` and `B_j**2 = k*N mod q_j`.
    b_terms: Vec<BigInt>,
    pub b: BigInt,
    pub c: BigInt,
    /// `2*B_j/a mod p`, by `j`, then by prime.
    increments: Vec<Vec<u32>>,
    /// The index of the current `b` in Gray-code order.
    index: u64,
    kn: BigInt,
    half_interval: usize,
    /// `(a, 2*b, c)` in machine integers, when every value of `Q` over the
    /// sieve interval fits one (true below about 65 digits).
    pub machine: Option<(i128, i128, i128)>,
}

/// `(a, 2*b, c)` as machine integers, when `Q(x) = (a*x + 2*b)*x + c` can
/// be evaluated in `i128` for every `|x| <= half_interval`.
fn machine_coefficients(
    a: &BigInt,
    b: &BigInt,
    c: &BigInt,
    half_interval: usize,
) -> Option<(i128, i128, i128)> {
    let (a, b, c) = (a.to_i128()?, b.to_i128()?, c.to_i128()?);
    let x = half_interval as i128;
    // The intermediate `a*x + 2*b` and the result must both stay in range.
    let inner = a.checked_mul(x)?.checked_add(2 * b)?;
    inner.checked_mul(x)?.checked_add(c)?;
    a.checked_mul(-x)?
        .checked_add(2 * b)?
        .checked_mul(-x)?
        .checked_add(c)?;
    Some((a, 2 * b, c))
}

/// Chooses `a` near `sqrt(2*kn)/half_interval` as a product of distinct
/// factor-base primes not used together before.
fn choose_a(
    base: &FactorBase,
    first_usable: usize,
    kn: &BigUint,
    half_interval: usize,
    random: &mut Random,
    used: &mut HashSet<BigUint>,
) -> Option<(BigUint, Vec<usize>)> {
    let primes = &base.primes;
    // ln(sqrt(2*kn)/M).
    let target = (2f64.ln() + log_of(kn)) / 2.0 - (half_interval as f64).ln();
    let largest = f64::from(*primes.last()?);
    // About 2000 for the larger inputs; a quarter of the largest prime
    // for small factor bases.
    let ideal = (largest / 4.0).clamp(30.0, 2000.0);
    let mut count = ((target / ideal.ln()).round() as usize).max(2);
    while target / (count as f64) > (largest * 0.7).ln() {
        count += 1;
    }
    let size = (target / count as f64).exp();
    let index_of = |p: f64| primes.partition_point(|&q| f64::from(q) < p);
    let mut low = index_of(size / 2.0).max(first_usable);
    let mut high = index_of(size * 2.0).min(primes.len());
    while high.saturating_sub(low) < 2 * count + 4 {
        low = low.saturating_sub(1).max(first_usable);
        high = (high + 1).min(primes.len());
        if low == first_usable && high == primes.len() {
            break;
        }
    }
    if high <= low + count {
        return None;
    }
    let usable = |i: usize| i >= first_usable && base.roots[i] != 0 && primes[i] > 2;
    let mut best: Option<(f64, BigUint, Vec<usize>)> = None;
    for _ in 0..64 {
        let mut indices: Vec<usize> = Vec::with_capacity(count);
        let mut log_a = 0.0;
        let mut attempts = 0;
        while indices.len() + 1 < count && attempts < 1000 {
            attempts += 1;
            let i = low + random.below((high - low) as u64) as usize;
            if usable(i) && !indices.contains(&i) {
                indices.push(i);
                log_a += f64::from(primes[i]).ln();
            }
        }
        if indices.len() + 1 < count {
            continue;
        }
        // The last prime brings the product closest to the target.
        let wanted = (target - log_a).exp();
        let mut last = index_of(wanted).min(primes.len() - 1);
        if last > 0
            && (f64::from(primes[last - 1]).ln() - wanted.ln()).abs()
                < (f64::from(primes[last]).ln() - wanted.ln()).abs()
        {
            last -= 1;
        }
        let mut step = 0usize;
        let found = loop {
            let candidates = [last.checked_add(step), last.checked_sub(step)];
            let mut found = None;
            for i in candidates.into_iter().flatten() {
                if i < primes.len() && usable(i) && !indices.contains(&i) {
                    found = Some(i);
                    break;
                }
            }
            if found.is_some() || step > primes.len() {
                break found;
            }
            step += 1;
        };
        let Some(last) = found else { continue };
        indices.push(last);
        indices.sort_unstable();
        let a: BigUint = indices.iter().map(|&i| BigUint::from(primes[i])).product();
        if used.contains(&a) {
            continue;
        }
        let error = (log_of(&a) - target).abs();
        if best.as_ref().is_none_or(|b| error < b.0) {
            best = Some((error, a, indices));
        }
        if error < 0.05 {
            break;
        }
    }
    let (_, a, indices) = best?;
    used.insert(a.clone());
    Some((a, indices))
}

/// The natural logarithm of a big number.
pub(super) fn log_of(n: &BigUint) -> f64 {
    let bits = n.bits();
    if bits <= 1000 {
        return n.to_f64().unwrap_or(f64::MAX).ln();
    }
    let shift = bits - 64;
    (n >> shift).to_f64().unwrap_or(0.0).ln() + shift as f64 * std::f64::consts::LN_2
}

impl Family {
    /// A new `a`, with the roots of its first `b` written to `roots`.
    pub fn new(
        base: &FactorBase,
        first_usable: usize,
        kn: &BigUint,
        half_interval: usize,
        random: &mut Random,
        used: &mut HashSet<BigUint>,
        roots: &mut Roots,
    ) -> Option<Family> {
        let (a, a_indices) = choose_a(base, first_usable, kn, half_interval, random, used)?;
        let primes = &base.primes;
        let mut b_terms = Vec::with_capacity(a_indices.len());
        for &i in &a_indices {
            let q = u64::from(primes[i]);
            let cofactor = &a / q;
            let cofactor_inverse = inverse_mod(u64::from(big_mod(&cofactor, q as u32)), q);
            let mut gamma = u64::from(base.roots[i]) * cofactor_inverse % q;
            if 2 * gamma > q {
                gamma = q - gamma;
            }
            b_terms.push(BigInt::from(cofactor * gamma));
        }
        let b: BigInt = b_terms.iter().sum();
        let a = BigInt::from(a);
        let kn = BigInt::from(kn.clone());
        let c = (&b * &b - &kn).div_floor(&a);
        debug_assert!(((&b * &b - &kn) % &a).is_zero());
        let length = primes.len();
        roots.first.resize(length, NO_ROOT);
        roots.second.resize(length, NO_ROOT);
        let mut increments = vec![vec![0u32; length]; b_terms.len()];
        let a_magnitude = a.magnitude();
        let b_magnitude = b.magnitude();
        let b_term_magnitudes: Vec<&BigUint> = b_terms.iter().map(|t| t.magnitude()).collect();
        let half = half_interval as u64;
        for i in 0..length {
            let p32 = primes[i];
            let p = u64::from(p32);
            let a_residue = u64::from(big_mod(a_magnitude, p32));
            if a_residue == 0 {
                roots.first[i] = NO_ROOT;
                roots.second[i] = NO_ROOT;
                continue;
            }
            let a_inverse = inverse_mod(a_residue, p);
            let b_residue = u64::from(big_mod(b_magnitude, p32));
            let root = u64::from(base.roots[i]);
            let first = a_inverse * ((root + p - b_residue) % p) % p;
            let second = a_inverse * ((2 * p - root - b_residue) % p) % p;
            roots.first[i] = ((first + half) % p) as u32;
            roots.second[i] = if first == second {
                NO_ROOT
            } else {
                ((second + half) % p) as u32
            };
            for (j, term) in b_term_magnitudes.iter().enumerate() {
                increments[j][i] = (2 * u64::from(big_mod(term, p32)) % p * a_inverse % p) as u32;
            }
        }
        let machine = machine_coefficients(&a, &b, &c, half_interval);
        Some(Family {
            machine,
            a,
            a_indices,
            b_terms,
            b,
            c,
            increments,
            index: 0,
            kn,
            half_interval,
        })
    }

    /// Switches to the next `b`, updating `roots`; false once every `b` of
    /// this `a` was used.
    pub fn advance(&mut self, base: &FactorBase, roots: &mut Roots) -> bool {
        let count = self.b_terms.len() as u32;
        if self.index + 1 >= 1u64 << (count - 1) {
            return false;
        }
        self.index += 1;
        let i = self.index;
        let v = i.trailing_zeros() as usize;
        let add = (i >> (v + 1)) & 1 == 1;
        if add {
            self.b += 2 * &self.b_terms[v];
        } else {
            self.b -= 2 * &self.b_terms[v];
        }
        self.c = (&self.b * &self.b - &self.kn).div_floor(&self.a);
        self.machine = machine_coefficients(&self.a, &self.b, &self.c, self.half_interval);
        let increments = &self.increments[v];
        for (k, &p) in base.primes.iter().enumerate() {
            let first = roots.first[k];
            if first == NO_ROOT {
                continue;
            }
            // The roots move by -(+-2*B_v/a) mod p.
            let step = if add {
                p - increments[k]
            } else {
                increments[k]
            };
            let step = if step == p { 0 } else { step };
            let moved = first + step;
            roots.first[k] = if moved >= p { moved - p } else { moved };
            let second = roots.second[k];
            if second != NO_ROOT {
                let moved = second + step;
                roots.second[k] = if moved >= p { moved - p } else { moved };
            }
        }
        true
    }
}
