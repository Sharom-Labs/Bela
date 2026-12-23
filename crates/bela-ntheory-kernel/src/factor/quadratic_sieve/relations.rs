//! Trial division of the sieve's candidates and the relations it gives:
//! `u**2 = (product of factor-base primes) * (large primes) mod N`.
//! A relation with one large prime waits for a second with the same
//! prime; together they make a full relation.

use std::collections::HashMap;

use num_bigint::{BigInt, Sign};
use num_integer::Integer as _;

use super::factor_base::{FactorBase, divides};
use super::polynomial::{Family, NO_ROOT, Roots};
use super::word::{digits_value, divide_if_divisible};

/// `u**2 = (-1)**e0 * prod(p_i**e_i) * prod(large primes) mod N`.
#[derive(Clone, Debug)]
pub(super) struct Relation {
    pub u: BigInt,
    /// The columns of the factors, with repetition: 0 for `-1`, `i + 1` for
    /// the factor base's prime `i`.
    pub factors: Vec<u32>,
    /// Large primes, each an even number of times in a full relation.
    pub large_primes: Vec<u64>,
}

impl Relation {
    /// The columns of odd exponent, ascending.
    pub fn odd_columns(&self) -> Vec<u32> {
        let mut columns = self.factors.clone();
        columns.sort_unstable();
        let mut odd = Vec::with_capacity(columns.len());
        let mut i = 0;
        while i < columns.len() {
            let mut j = i;
            while j < columns.len() && columns[j] == columns[i] {
                j += 1;
            }
            if (j - i) % 2 == 1 {
                odd.push(columns[i]);
            }
            i = j;
        }
        odd
    }
}

/// Whether the factor-base prime of index `i` can divide the value at
/// `offset`: its roots say so, or it divides `a` and only division tells.
#[inline]
fn prime_divides(offset: usize, i: usize, base: &FactorBase, roots: &Roots, rest: u128) -> bool {
    if roots.first[i] == NO_ROOT {
        return rest % u128::from(base.primes[i]) == 0;
    }
    roots_hold(offset, i, base.primes[i], base.magic[i], roots)
}

/// Whether `offset` is one of the two roots of the prime of index `i`
/// modulo `p`, which a multiplication by its `magic` decides.
#[inline]
fn roots_hold(offset: usize, i: usize, p: u32, magic: u64, roots: &Roots) -> bool {
    divides(
        magic,
        (offset + p as usize - roots.first[i] as usize) as u32,
    ) || (roots.second[i] != NO_ROOT
        && divides(
            magic,
            (offset + p as usize - roots.second[i] as usize) as u32,
        ))
}

/// The full relations and the partial ones still waiting for a partner.
pub(super) struct Collector {
    pub full: Vec<Relation>,
    partial: HashMap<u64, Relation>,
    /// The most partial relations kept (memory stays bounded).
    partial_limit: usize,
    n: BigInt,
    /// Reused storage for one candidate's factors.
    spare: Vec<u32>,
}

impl Collector {
    pub fn new(n: &BigInt, partial_limit: usize) -> Collector {
        Collector {
            full: vec![],
            partial: HashMap::new(),
            partial_limit,
            n: n.clone(),
            spare: Vec::with_capacity(64),
        }
    }

    fn add_partial(&mut self, large_prime: u64, relation: Relation) {
        match self.partial.get(&large_prime) {
            Some(other) => {
                let mut factors = relation.factors;
                factors.extend_from_slice(&other.factors);
                self.full.push(Relation {
                    u: (relation.u * &other.u).mod_floor(&self.n),
                    factors,
                    large_primes: vec![large_prime, large_prime],
                });
            }
            None => {
                if self.partial.len() < self.partial_limit {
                    self.partial.insert(large_prime, relation);
                }
            }
        }
    }

    /// Trial-divides `Q(x)` at the sieve offset `offset` and keeps the
    /// relation if it is smooth up to one large prime below
    /// `large_prime_bound`.
    pub fn check(
        &mut self,
        offset: usize,
        half_interval: usize,
        family: &Family,
        roots: &Roots,
        base: &FactorBase,
        large_prime_bound: u64,
    ) {
        let x = offset as i64 - half_interval as i64;
        let mut factors: Vec<u32> = std::mem::take(&mut self.spare);
        factors.clear();
        // `(a*x + b)**2 - k*N = a*Q(x)`: the primes of `a` once each.
        factors.extend(family.a_indices.iter().map(|&i| i as u32 + 1));
        let rest = match family.machine {
            Some((a, two_b, c)) => {
                let value = (a * i128::from(x) + two_b) * i128::from(x) + c;
                if value < 0 {
                    factors.push(0);
                }
                let mut rest = value.unsigned_abs();
                if rest == 0 {
                    self.spare = factors;
                    return;
                }
                for i in 0..base.primes.len() {
                    if !prime_divides(offset, i, base, roots, rest) {
                        continue;
                    }
                    let p = u128::from(base.primes[i]);
                    while rest % p == 0 {
                        rest /= p;
                        factors.push(i as u32 + 1);
                    }
                }
                u64::try_from(rest).ok()
            }
            None => {
                let value: BigInt = (&family.a * x + 2 * &family.b) * x + &family.c;
                if value.sign() == Sign::Minus {
                    factors.push(0);
                }
                let mut digits = value.magnitude().to_u32_digits();
                if digits.is_empty() {
                    self.spare = factors;
                    return;
                }
                for (i, &p) in base.primes.iter().enumerate() {
                    if roots.first[i] != NO_ROOT && !roots_hold(offset, i, p, base.magic[i], roots)
                    {
                        continue;
                    }
                    while divide_if_divisible(&mut digits, p) {
                        factors.push(i as u32 + 1);
                    }
                }
                digits_value(&digits)
            }
        };
        let Some(rest) = rest else {
            self.spare = factors;
            return;
        };
        if rest != 1 && (rest >= large_prime_bound || !crate::primetest::isprime_u64(rest)) {
            self.spare = factors;
            return;
        }
        let u = (&family.a * x + &family.b).mod_floor(&self.n);
        let relation = Relation {
            u,
            factors: factors.clone(),
            large_primes: vec![],
        };
        self.spare = factors;
        if rest == 1 {
            self.full.push(relation);
        } else {
            self.add_partial(rest, relation);
        }
    }
}
