//! The proof that a candidate is the reduced basis over the rational numbers.
//!
//! **What is proved.** Let `F` be the generators, made homogeneous with a new
//! variable `t` that is last in the order, and `H` the lifted polynomials of the
//! homogeneous basis. If [`prove`] says `Proved`, then `H` is a Groebner basis of
//! the ideal `(F)` over the rational numbers, and the polynomials that
//! [`Trace::result`] names are the reduced basis of the ideal of the given,
//! inhomogeneous generators, up to constant factors. Nothing of this relies on
//! the primes being lucky, on the lifted coefficients being right, or on a
//! probability. It relies on the code of this module, on the pairs of
//! [`super::pairs`], and on the primes being distinct primes.
//!
//! **The equations.** The computation modulo the first prime `q` left a matrix
//! for each degree. Its lower rows are the generators of this degree and
//! multiples of elements of `H` of lower degree. For each such row `r` there is
//! to be an equation
//!
//! `D*r = sum(x_k*u_k) + sum(y_j*h_j)`, with an integer `D != 0`,
//!
//! where the `u_k` are the reducers, multiples of elements of lower degree with
//! distinct leading monomials, and the `h_j` are the elements of this degree.
//!
//! **Why an equation holds.** All of it is scaled to integers. The factors are
//! known modulo each prime of a set with the product `M`; `x_k` and `y_j` are
//! taken of least absolute value modulo `M`. So the two sides are equal modulo
//! `M`, coefficient by coefficient. The bits of the factors and of the largest
//! coefficients bound the sum of the absolute values of all terms, of both
//! sides, by less than `M`. A multiple of `M` that is less than `M` is 0. This
//! needs distinct primes, or `M` would be less than their product.
//!
//! **`H` lies in `(F)`.** By induction on the degree. Take the rows that gave
//! the `h_j`, as many as there are. Their left sides and the `u_k` lie in `(F)`,
//! so `sum(y_j*h_j)` does for each of these rows. The square matrix of the
//! integers `y_j` is invertible modulo a prime, hence over the rational numbers,
//! and each `h_j` is a combination of these sums. These are the `y_j` with the
//! denominator `D` of their row: without it their residues would show nothing
//! for a prime that divides `D`.
//!
//! **`F` lies in `(H)`**, by the equations of the generators themselves. Each
//! has to have a row, which is checked.
//!
//! **`H` is a Groebner basis.** The two multiples of a pair, with the least
//! common multiple as their leading monomial, are rows of the matrix of its
//! degree, or a chain of such rows leads from one to the other. The equation of
//! a row has exactly one `u_k` with the row's leading monomial, so it writes the
//! S-polynomial as a sum with smaller leading monomials: a standard
//! representation. The pairs without rows are those that the criteria of
//! Gebauer and Moeller omit. These look at leading monomials only, and those
//! of `H` are the ones modulo `q`: the lifted leading coefficients aren't 0.
//!
//! **The rows that gave nothing** often need no equation. Let `n` be the
//! number of variables with `t`, and `P` the polynomials. In degree `d`
//!
//! - `dim (P/(F))_d` over the rational numbers is at least the coefficient of
//!   `t**d` in `prod(1 - t**d_i)/(1 - t)**n`, if there are at most `n`
//!   generators, of degrees `d_i`: generic forms are a regular sequence, which
//!   has this dimension, and no forms of these degrees have a smaller one
//!   (Froeberg, "An inequality for Hilbert series of graded algebras", Math.
//!   Scand. 56, 1985);
//! - the multiples of `H` of degree `d` lie in `(F)`, as above, and their
//!   leading monomials are known, so the dimension is at most the number of
//!   the other monomials.
//!
//! Where the two agree ([`super::hilbert`]) these multiples span `(F)_d`.
//! So the generators of degree `d` and the S-polynomials of this degree,
//! which all lie in `(F)_d`, have standard representations without more work.
//!
//! **Without `t`.** For `t = 1` the elements of `H` are a Groebner basis of the
//! given ideal: `t` is last, so the leading monomials only lose their power of
//! `t` (the layout has the order for it, also for the lexicographic one). Those
//! with minimal leading monomials remain, and a last step, with equations of
//! the same kind, reduces their tails. Its matrix of the `y_j` is invertible
//! too, so its results lie in the ideal; they have the leading monomials
//! of the minimal elements, and no term that another one divides.
//!
//! **Example.** `x**2 - y` and `x + p*y` have the basis `x, y` modulo `p`, but
//! `x + p*y, y**2 - y/p**2` over the rational numbers. With `x, y` as the
//! candidate no equation shows that `y` lies in the ideal: modulo another prime
//! the generators don't give it.

use std::collections::HashMap;

use num_bigint::BigInt;
use num_traits::One as _;

use super::engine::{Failure, Step};
use super::field::{Field as _, Half, Lanes};
use super::rational::{Candidate, LANES, Primes, Remainders, Trace, more, residue};
use super::turns;
use crate::domain::{PResult, within_work};

/// `H` modulo four primes.
struct Batch {
    primes: [u64; LANES],
    /// Monic.
    polynomials: Vec<Vec<[u32; LANES]>>,
    /// The leading coefficients of the integral polynomials, and their inverses.
    leading: Vec<([u32; LANES], [u32; LANES])>,
}

impl Batch {
    fn new(polynomials: &[Vec<BigInt>], primes: [u64; LANES]) -> PResult<Option<Batch>> {
        let field = Lanes::new(primes);
        let mut batch = Batch {
            primes,
            polynomials: vec![],
            leading: vec![],
        };
        for f in polynomials {
            // Residues digit by digit.
            let digits: usize = f.iter().map(|c| 4 + c.bits() as usize / 32).sum();
            turns::long(4 * LANES * digits)?;
            let row: Vec<[u32; LANES]> = f
                .iter()
                .map(|c| primes.map(|p| residue(c, p) as u32))
                .collect();
            if row[0].contains(&0) {
                return Ok(None);
            }
            let scale = field.inverse(row[0]);
            batch.leading.push((row[0], scale));
            batch
                .polynomials
                .push(row.iter().map(|c| field.mul(*c, scale)).collect());
        }
        Ok(Some(batch))
    }
}

/// The memory for the basis modulo the primes of a proof, in coefficients.
const LARGEST: usize = 1 << 28;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Proved,
    /// Something doesn't fit: the first prime, or a coefficient.
    Rejected,
    /// The proof would take too much memory or too many primes.
    TooLarge,
}

struct Prover {
    /// The number of bits of the largest coefficient of each polynomial.
    sizes: Vec<u64>,
    batches: Vec<Batch>,
    /// For the numbers of batches that were used, which are few.
    remainders: HashMap<usize, Remainders>,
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
        remainders: HashMap::new(),
        words: 0,
    };
    prover.words = prover.sizes.iter().max().map_or(0, |b| *b as usize / 64) + 3;
    let engine = &trace.engine;
    let (inputs, basis) = engine.leads.split_at(engine.inputs);
    let steps = &trace.steps[..trace.homogeneous];
    let leads = basis.iter().map(|l| engine.layout.unpack(&l.words));
    let forms: Vec<u64> = inputs.iter().map(|l| l.degree).collect();
    let top = steps.last().map_or(0, |s| s.degree);
    let generic = super::hilbert::generic(leads.collect(), &forms, top)?;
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
            let mut next = enough;
            loop {
                within_work()?;
                let i = factors.len();
                if (i + 1) * LANES * size > LARGEST {
                    return Ok(Verdict::TooLarge);
                }
                while prover.batches.len() <= i {
                    let batch = match known.next() {
                        Some(p) => std::array::from_fn(|i| p[i]),
                        None => match primes.batch() {
                            Some(batch) => batch,
                            None => return Ok(Verdict::TooLarge),
                        },
                    };
                    if let Some(batch) = Batch::new(&candidate.polynomials, batch)? {
                        prover.batches.push(batch);
                    }
                }
                let Some(new) = prover.factors(step, row, i)? else {
                    return Ok(Verdict::Rejected);
                };
                factors.push(new);
                if factors.len() < next {
                    continue;
                }
                next = more(LANES * factors.len()) / LANES;
                prover.prepare(factors.len())?;
                let mut own = BigInt::one();
                let holds = prover.holds(step, row, &factors, &mut denominator)?;
                if holds || prover.holds(step, row, &factors, &mut own)? {
                    if !holds {
                        denominator = own;
                    }
                    enough = (factors.len() - 1).max(1);
                    break;
                }
            }
            if step.useful.contains(&row) {
                // The integers of the equation, with its denominator.
                let p = prover.batches[0].primes[0];
                let (field, scale) = (Half::new(p), residue(&denominator, p) as u32);
                let new = &factors[0][step.matrix.reducers()..];
                matrix.push(new.iter().map(|y| field.mul(y[0], scale)).collect());
            }
        }
        if !invertible(matrix, prover.batches[0].primes[0])? {
            return Ok(Verdict::Rejected);
        }
    }
    Ok(Verdict::Proved)
}

/// Whether a matrix is square and invertible modulo `p`.
fn invertible(mut rows: Vec<Vec<u32>>, p: u64) -> PResult<bool> {
    if rows.iter().any(|r| r.len() != rows.len()) {
        return Ok(false);
    }
    let field = Half::new(p);
    for k in 0..rows.len() {
        let Some(i) = (k..rows.len()).find(|&i| rows[i][k] != 0) else {
            return Ok(false);
        };
        rows.swap(i, k);
        let (above, below) = rows.split_at_mut(k + 1);
        let pivot = &above[k];
        let scale = field.inverse(pivot[k]);
        for row in below {
            within_work()?;
            let factor = field.mul(row[k], scale);
            for (x, &y) in row[k..].iter_mut().zip(&pivot[k..]) {
                let reduced = field.sub_mul(field.load(*x), factor, y);
                *x = field.reduce(reduced).unwrap_or(0);
            }
        }
    }
    Ok(true)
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

    /// What [`Prover::holds`] needs for so many batches.
    fn prepare(&mut self, batches: usize) -> PResult<()> {
        if !self.remainders.contains_key(&batches) {
            let count = LANES * batches;
            turns::long(count * (300 + 4 * (count + self.words)))?;
            let used = self.batches[..batches].iter();
            let all: Vec<u64> = used.flat_map(|b| b.primes).collect();
            let new = Remainders::new(&all, self.words);
            self.remainders.insert(batches, new);
        }
        Ok(())
    }

    /// Whether the primes suffice to prove the equation of a row. The
    /// denominator `D` is a guess to start with, and is improved.
    fn holds(
        &self,
        step: &Step,
        row: u32,
        factors: &[Vec<[u32; LANES]>],
        denominator: &mut BigInt,
    ) -> PResult<bool> {
        let remainders = &self.remainders[&factors.len()];
        let used: Vec<usize> = (0..factors[0].len())
            .filter(|&k| factors.iter().any(|f| f[k] != [0; LANES]))
            .collect();
        // So many terms at most, each with less than so many bits.
        let terms = u64::from((used.len() + 1).next_power_of_two().trailing_zeros());
        let Some(limit) = remainders.modulus.bits().checked_sub(1 + terms) else {
            return Ok(false);
        };
        let primes = LANES * factors.len();
        for _ in 0..16 {
            if denominator.bits() + self.sizes[step.matrix.polynomial(row)] > limit {
                return Ok(false);
            }
            let all = || self.batches.iter().flat_map(|b| b.primes);
            let scale: Vec<(Half, u32)> = all()
                .take(LANES * factors.len())
                .map(|p| (Half::new(p), residue(denominator, p) as u32))
                .collect();
            let residues = |k: usize| {
                let values = factors.iter().flat_map(move |f| f[k]);
                values.zip(&scale).map(|(x, (field, d))| field.mul(x, *d))
            };
            turns::long(used.len() * primes * (5 + self.words / 2))?;
            let large = used.iter().find(|&&k| {
                remainders.bits(residues(k)) + self.sizes[self.factor(step, k)] > limit
            });
            let Some(&k) = large else {
                return Ok(true);
            };
            let modulus = BigInt::from(remainders.modulus.clone());
            turns::long(turns::combining(primes))?;
            let value = remainders.combine(residues(k));
            let Some(q) = turns::reconstruct(&value, &modulus, primes)? else {
                return Ok(false);
            };
            if q.denom().is_one() || q.numer().bits() + q.denom().bits() + 24 > modulus.bits() {
                return Ok(false);
            }
            *denominator *= q.denom();
        }
        Ok(false)
    }
}
