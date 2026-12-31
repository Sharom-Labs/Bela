//! The proof that a candidate is the reduced basis over the rational numbers.
//!
//! Let `F` be the homogeneous generators and `H` the candidate. The proof
//! goes up by the degree. In degree `d` the steps of the first prime have a
//! matrix whose rows are the generators of degree `d` and the multiples of
//! elements of `H` of lower degree for the pairs that Gebauer and Moeller's
//! criteria leave. Each such row `r` is shown to be a combination
//!
//! `D*r = sum(x_k*u_k) + sum(y_j*h_j)`
//!
//! of the reducers `u_k`, multiples of elements of lower degree with distinct
//! leading monomials, and of the elements `h_j` of degree `d`.
//!
//! - The rows that gave the `h_j` show that these lie in the ideal of `F`: the
//!   matrix `(y_j)` of these rows is invertible, since it is so modulo a prime.
//! - All rows together show that the generators lie in the ideal of `H`, and
//!   that all S-polynomials have a standard representation. So `H` is a
//!   Groebner basis, of the ideal of `F`.
//!
//! The criteria look at leading monomials only, which are those of the prime.
//!
//! **How an equation is proved.** Its coefficients are integers: scale the
//! `u_k`, `h_j` and `r`. The factors are known modulo each prime of a set with
//! the product `M`, and so are `x_k`, `y_j` of least absolute value modulo
//! `M`. The two sides are then equal modulo `M`. If the absolute values of all
//! terms of a coefficient add up to less than `M`, they are equal.
//!
//! **The rows that gave nothing.** Often they need no proof. Over any field
//! the quotient by `r <= n` forms in `n` variables has in each degree at least
//! the dimension that `r` generic forms of the same degrees have, the
//! coefficient of `prod(1 - t**d_i)/(1 - t)**n`, and over the rational
//! numbers it has at most the dimension it has modulo a prime (the rank of a
//! matrix only drops modulo a prime). Where the two bounds agree, the
//! multiples of the `h_j`, which lie in the ideal, span it by their number.

use num_bigint::BigInt;
use num_traits::One as _;

use super::engine::{Failure, Step};
use super::field::{Field as _, Half, Lanes};
use super::rational::{Candidate, LANES, Primes, Remainders, Trace, residue};
use crate::domain::within_work;

/// `H` modulo four primes.
struct Batch {
    primes: [u64; LANES],
    /// Monic.
    polynomials: Vec<Vec<[u32; LANES]>>,
    /// The leading coefficients of the integral polynomials, and their inverses.
    leading: Vec<([u32; LANES], [u32; LANES])>,
}

impl Batch {
    fn new(polynomials: &[Vec<BigInt>], primes: [u64; LANES]) -> Option<Batch> {
        let field = Lanes::new(primes);
        let mut batch = Batch {
            primes,
            polynomials: vec![],
            leading: vec![],
        };
        for f in polynomials {
            let row: Vec<[u32; LANES]> = f
                .iter()
                .map(|c| primes.map(|p| residue(c, p) as u32))
                .collect();
            if row[0].contains(&0) {
                return None;
            }
            let scale = field.inverse(row[0]);
            batch.leading.push((row[0], scale));
            batch
                .polynomials
                .push(row.iter().map(|c| field.mul(*c, scale)).collect());
        }
        Some(batch)
    }
}

/// The memory for the basis modulo the primes of a proof, in coefficients.
const LARGEST: usize = 1 << 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Proved,
    /// Something doesn't fit: the first prime, or a coefficient.
    Rejected,
    /// The proof would take too much memory.
    TooLarge,
}

struct Prover {
    /// The number of bits of the largest coefficient of each polynomial.
    sizes: Vec<u64>,
    batches: Vec<Batch>,
    /// For the first `4, 8, ...` primes.
    remainders: Vec<Remainders>,
    /// The precision that comparing sizes needs.
    words: usize,
}

/// Whether the candidate is right.
pub(super) fn prove(
    trace: &Trace,
    candidate: &Candidate,
    primes: &mut Primes,
) -> Result<Verdict, Failure> {
    let mut prover = Prover {
        sizes: candidate
            .polynomials
            .iter()
            .map(|f| f.iter().map(BigInt::bits).max().unwrap_or(0))
            .collect(),
        batches: vec![],
        remainders: vec![],
        words: 0,
    };
    prover.words = prover.sizes.iter().max().map_or(0, |b| *b as usize / 64) + 3;
    let engine = &trace.engine;
    let (inputs, basis) = engine.leads.split_at(engine.inputs);
    let steps = &trace.steps[..trace.homogeneous];
    let leads = basis.iter().map(|l| engine.layout.unpack(&l.words));
    let forms: Vec<u64> = inputs.iter().map(|l| l.degree).collect();
    let top = steps.last().map_or(0, |s| s.degree);
    let generic = super::hilbert::generic(leads.collect(), &forms, top);
    // Without a row for each generator there would be nothing to show that it
    // lies in the ideal.
    let mut covered = vec![false; engine.inputs];
    for step in steps {
        for &row in step.matrix.lower() {
            if let Some(c) = covered.get_mut(step.matrix.polynomial(row)) {
                *c = true;
            }
        }
    }
    if covered.contains(&false) {
        return Ok(Verdict::Rejected);
    }
    let size: usize = candidate.polynomials.iter().map(Vec::len).sum();
    let mut known = candidate.primes.chunks_exact(LANES);
    for step in &trace.steps {
        let list = if generic.get(step.degree as usize) == Some(&true) {
            &step.useful
        } else {
            step.matrix.lower()
        };
        let mut denominator = BigInt::one();
        let mut enough = 1;
        let mut matrix = vec![];
        for &row in list {
            let mut factors: Vec<Vec<[u32; LANES]>> = vec![];
            loop {
                within_work()?;
                let i = factors.len();
                if (i + 1) * LANES * size > LARGEST {
                    return Ok(Verdict::TooLarge);
                }
                while prover.batches.len() <= i {
                    let batch = match known.next() {
                        Some(p) => std::array::from_fn(|i| p[i]),
                        None => std::array::from_fn(|_| primes.next().unwrap_or(3)),
                    };
                    if let Some(batch) = Batch::new(&candidate.polynomials, batch) {
                        prover.batches.push(batch);
                        let all: Vec<u64> = prover.batches.iter().flat_map(|b| b.primes).collect();
                        prover.remainders.push(Remainders::new(&all, prover.words));
                    }
                }
                let Some(new) = prover.factors(step, row, i)? else {
                    return Ok(Verdict::Rejected);
                };
                factors.push(new);
                if factors.len() < enough {
                    continue;
                }
                let mut own = BigInt::one();
                if prover.holds(step, row, &factors, &mut denominator)
                    || prover.holds(step, row, &factors, &mut own)
                {
                    if !own.is_one() {
                        denominator = own;
                    }
                    enough = (factors.len() - 1).max(1);
                    break;
                }
            }
            if step.useful.contains(&row) {
                let new = &factors[0][step.matrix.reducers()..];
                matrix.push(new.iter().map(|y| y[0]).collect());
            }
        }
        if !invertible(matrix, prover.batches[0].primes[0]) {
            return Ok(Verdict::Rejected);
        }
    }
    Ok(Verdict::Proved)
}

/// Whether a square matrix is invertible modulo `p`.
fn invertible(mut rows: Vec<Vec<u32>>, p: u64) -> bool {
    let field = Half::new(p);
    for k in 0..rows.len() {
        let Some(i) = (k..rows.len()).find(|&i| rows[i][k] != 0) else {
            return false;
        };
        rows.swap(i, k);
        let (above, below) = rows.split_at_mut(k + 1);
        let pivot = &above[k];
        let scale = field.inverse(pivot[k]);
        for row in below {
            let factor = field.mul(row[k], scale);
            for (x, &y) in row[k..].iter_mut().zip(&pivot[k..]) {
                let reduced = field.sub_mul(field.load(*x), factor, y);
                *x = field.reduce(reduced).unwrap_or(0);
            }
        }
    }
    true
}

impl Prover {
    /// The factors `x_k` and `y_j` of a row modulo the primes of a batch, with
    /// `D = 1`.
    fn factors(
        &self,
        step: &Step,
        row: u32,
        batch: usize,
    ) -> Result<Option<Vec<[u32; LANES]>>, Failure> {
        let Batch {
            primes,
            polynomials,
            leading,
        } = &self.batches[batch];
        let field = Lanes::new(*primes);
        let basis = &polynomials[step.first..][..step.columns.len()];
        let mut dense = vec![];
        let factors =
            step.matrix
                .combination(field, polynomials, row, &step.columns, basis, &mut dense)?;
        let Some(mut factors) = factors else {
            return Ok(None);
        };
        let own = leading[step.matrix.polynomial(row)].0;
        for (k, x) in factors.iter_mut().enumerate() {
            if *x != [0; LANES] {
                let scale = leading[self.factor(step, k)].1;
                *x = field.mul(*x, field.mul(own, scale));
            }
        }
        Ok(Some(factors))
    }

    /// The polynomial that the `k`-th factor belongs to.
    fn factor(&self, step: &Step, k: usize) -> usize {
        match k.checked_sub(step.matrix.reducers()) {
            Some(j) => step.first + j,
            None => step.matrix.reducer(k),
        }
    }

    /// Whether the primes suffice to prove the equation of a row. The
    /// denominator `D` is a guess to start with, and is improved.
    fn holds(
        &self,
        step: &Step,
        row: u32,
        factors: &[Vec<[u32; LANES]>],
        denominator: &mut BigInt,
    ) -> bool {
        let remainders = &self.remainders[factors.len() - 1];
        let used: Vec<usize> = (0..factors[0].len())
            .filter(|&k| factors.iter().any(|f| f[k] != [0; LANES]))
            .collect();
        // So many terms at most, each with less than so many bits.
        let terms = u64::from((used.len() + 1).next_power_of_two().trailing_zeros());
        let Some(limit) = remainders.modulus.bits().checked_sub(1 + terms) else {
            return false;
        };
        for _ in 0..16 {
            if denominator.bits() + self.sizes[step.matrix.polynomial(row)] > limit {
                return false;
            }
            let primes = || self.batches.iter().flat_map(|b| b.primes);
            let scale: Vec<(Half, u32)> = primes()
                .take(LANES * factors.len())
                .map(|p| (Half::new(p), residue(denominator, p) as u32))
                .collect();
            let residues = |k: usize| {
                let values = factors.iter().flat_map(move |f| f[k]);
                values.zip(&scale).map(|(x, (field, d))| field.mul(x, *d))
            };
            let large = used.iter().find(|&&k| {
                remainders.bits(residues(k)) + self.sizes[self.factor(step, k)] > limit
            });
            let Some(&k) = large else {
                return true;
            };
            let modulus = BigInt::from(remainders.modulus.clone());
            let Some(q) = crate::zmod::ratrecon(&remainders.combine(residues(k)), &modulus) else {
                return false;
            };
            if q.denom().is_one() || q.numer().bits() + q.denom().bits() + 24 > modulus.bits() {
                return false;
            }
            *denominator *= q.denom();
        }
        false
    }
}
