//! Bases over the rational numbers from bases modulo primes.
//!
//! The generators are made homogeneous with a new variable. The steps of the
//! first prime ([`super::engine::learn`]) are repeated for further ones
//! without the pairs that gave nothing (Traverso, "Groebner trace
//! algorithms", ISSAC 1988), until the coefficients can be told from their
//! residues. [`super::proof`] proves what results.

use std::collections::HashMap;

use num_bigint::{BigInt, BigUint, Sign};
use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use super::Terms;
use super::engine::{Engine, Failure, Step, learn};
use super::field::{Field as _, Half, Lanes};
use super::monomials::Layout;
use super::proof::{Verdict, prove};
use super::turns;
use crate::domain::{PResult, within_work};
use crate::orderings::MonomialOrder;

/// How many primes are worked with at once.
pub(super) const LANES: usize = 4;

/// Terms with distinct monomials and nonzero integer coefficients.
pub(super) type IntegralTerms = Vec<(Vec<usize>, BigInt)>;

/// The primes between `2**31` and `2**32`, the largest first and each once, that
/// divide no coefficient.
pub(super) struct Primes<'a> {
    next: u64,
    coefficients: Vec<&'a BigInt>,
}

impl Primes<'_> {
    pub(super) fn new(polys: &[IntegralTerms]) -> Primes<'_> {
        Primes {
            next: (1 << 32) + 1,
            coefficients: polys.iter().flatten().map(|t| &t.1).collect(),
        }
    }

    /// The next primes, `None` if there aren't enough.
    pub(super) fn batch(&mut self) -> Option<[u64; LANES]> {
        let mut batch = [0; LANES];
        for p in &mut batch {
            *p = self.next()?;
        }
        Some(batch)
    }
}

impl Iterator for Primes<'_> {
    type Item = u64;

    fn next(&mut self) -> Option<u64> {
        while self.next > (1 << 31) + 1 {
            self.next -= 2;
            let p = self.next;
            if bela_ntheory::isprime_u64(p) && self.coefficients.iter().all(|c| residue(c, p) != 0)
            {
                return Some(p);
            }
        }
        None
    }
}

/// The residue modulo `p < 2**32`.
pub(super) fn residue(n: &BigInt, p: u64) -> u64 {
    // The remainder of the digits, the most significant first.
    let r = n
        .iter_u32_digits()
        .rev()
        .fold(0, |r, d| (r << 32 | u64::from(d)) % p);
    if n.is_negative() && r != 0 { p - r } else { r }
}

pub(super) fn modulo(polys: &[IntegralTerms], p: u64) -> Vec<Terms> {
    let terms = |f: &IntegralTerms| {
        f.iter()
            .map(|(m, c)| (m.clone(), residue(c, p)))
            .filter(|t| t.1 != 0)
            .collect()
    };
    polys.iter().map(terms).collect()
}

/// The basis modulo several primes, the coefficients of its polynomials one
/// after the other, without the generators and the leading coefficients.
pub(super) struct Images {
    pub(super) primes: Vec<u64>,
    /// For each prime.
    pub(super) values: Vec<Vec<u32>>,
}

/// What stays the same for each prime.
pub(super) struct Trace {
    pub(super) engine: Engine<Half>,
    /// The steps to the homogeneous basis, and then the one to the reduced
    /// basis of the ideal, if that isn't a part of the first.
    pub(super) steps: Vec<Step>,
    /// The number of steps to the homogeneous basis.
    pub(super) homogeneous: usize,
    /// The reduced basis by decreasing leading monomial: the number of each
    /// polynomial and its monomials.
    pub(super) result: Vec<(usize, Vec<Vec<usize>>)>,
}

impl Trace {
    /// `layout` is that of the homogeneous polynomials `polys`, and `plain` the
    /// one without the last variable.
    pub(super) fn new(
        layout: &Layout,
        plain: &Layout,
        polys: &[IntegralTerms],
        p: u64,
    ) -> Result<Option<Trace>, Failure> {
        let Some((engine, mut steps)) = learn(Half::new(p), layout, &modulo(polys, p))? else {
            return Ok(None);
        };
        let homogeneous = steps.len();
        let (last, _) = engine.dehomogenize(plain).last_step()?;
        let leads = last.columns.iter().map(|c| c[0]).collect();
        let reduced = last.matrix.is_reduced(&leads);
        let result = last
            .columns
            .iter()
            .enumerate()
            .rev()
            .map(|(i, columns)| {
                let monomials = columns
                    .iter()
                    .map(|&c| plain.unpack(last.matrix.monomial(plain, c)))
                    .collect();
                let number = if reduced {
                    last.matrix.polynomial(last.matrix.lower()[i])
                } else {
                    last.first + i
                };
                (number, monomials)
            })
            .collect();
        if !reduced {
            steps.push(last);
        }
        Ok(Some(Trace {
            engine,
            steps,
            homogeneous,
            result,
        }))
    }

    /// The generators modulo these primes, monic and in the engine's order.
    pub(super) fn inputs<const L: usize>(
        &self,
        field: Lanes<L>,
        generators: &[Vec<BigInt>],
        primes: [u64; L],
    ) -> Vec<Vec<[u32; L]>> {
        generators
            .iter()
            .map(|f| {
                let row: Vec<[u32; L]> = f
                    .iter()
                    .map(|c| primes.map(|p| residue(c, p) as u32))
                    .collect();
                let scale = field.inverse(row[0]);
                row.iter().map(|c| field.mul(*c, scale)).collect()
            })
            .collect()
    }

    /// The basis modulo these primes, or `None` when the steps don't fit one
    /// of them.
    pub(super) fn repeat<const L: usize>(
        &self,
        generators: &[Vec<BigInt>],
        primes: [u64; L],
    ) -> Result<Option<Vec<Vec<[u32; L]>>>, Failure> {
        let field = Lanes::new(primes);
        let mut polynomials = self.inputs(field, generators, primes);
        for step in &self.steps {
            let (found, _) = step.matrix.echelon(field, &polynomials, &step.useful)?;
            if found.len() != step.columns.len()
                || !found
                    .iter()
                    .zip(&step.columns)
                    .all(|(r, c)| r.columns == *c)
                || found.iter().any(|r| r.coefficients[0].contains(&0))
            {
                return Ok(None);
            }
            polynomials.extend(found.into_iter().map(|r| r.coefficients));
        }
        Ok(Some(polynomials))
    }
}

/// Numbers known modulo each of some primes.
pub(super) struct Remainders {
    primes: Vec<u64>,
    pub(super) modulus: BigUint,
    /// `modulus/p` and its inverse modulo `p`.
    cofactors: Vec<(Vec<u64>, u64)>,
    /// `2**(64*words)/p` for each prime, rounded down, in `words` words.
    fractions: Vec<Vec<u64>>,
}

impl Remainders {
    /// `words` is the precision of [`Remainders::bits`].
    pub(super) fn new(primes: &[u64], words: usize) -> Remainders {
        let modulus: BigUint = primes.iter().map(|p| BigUint::from(*p)).product();
        let cofactors = primes
            .iter()
            .map(|&p| {
                let m = &modulus / p;
                let r = (&m % p).to_u64().unwrap_or(0);
                let field = Half::new(p);
                (m.to_u64_digits(), u64::from(field.inverse(r as u32)))
            })
            .collect();
        Remainders {
            primes: primes.to_vec(),
            modulus,
            cofactors,
            fractions: primes
                .iter()
                .map(|p| {
                    let one = BigUint::one() << (64 * words);
                    let mut digits = (one / p).to_u64_digits();
                    digits.resize(words, 0);
                    digits
                })
                .collect(),
        }
    }

    /// An upper bound of the number of bits of the number of least absolute
    /// value with these residues, at least the number of bits of the modulus
    /// less `64*words - 64`. The number divided by the modulus is
    /// `sum(t_i/p_i)` up to an integer, with `t_i` as in the Chinese remainder
    /// theorem.
    pub(super) fn bits(&self, residues: impl Iterator<Item = u32>) -> u64 {
        let words = self.fractions[0].len();
        let mut sum = vec![0u64; words];
        for (((_, inverse), fraction), (p, r)) in self
            .cofactors
            .iter()
            .zip(&self.fractions)
            .zip(self.primes.iter().zip(residues))
        {
            let t = u64::from(r) * inverse % p;
            let mut carry = 0u64;
            for (s, d) in sum.iter_mut().zip(fraction) {
                let x = u128::from(t) * u128::from(*d) + u128::from(*s) + u128::from(carry);
                *s = x as u64;
                carry = (x >> 64) as u64;
            }
        }
        // The distance from an integer, on either side.
        if sum[words - 1] >> 63 != 0 {
            for s in &mut sum {
                *s = !*s;
            }
        }
        // Each `t_i` below 2**32 and the rounding of its fraction add an error
        // of less than 2**32, all together less than 2**63.
        sum[0] |= 1 << 63;
        let zeros = sum.iter().rev().take_while(|s| **s == 0).count();
        let top = sum[words - 1 - zeros];
        let below = 64 * zeros as u64 + u64::from(top.leading_zeros());
        // One more for the error that carries.
        self.modulus.bits() + 1 - below.min(self.modulus.bits())
    }

    /// The number of least absolute value with these residues.
    pub(super) fn combine(&self, residues: impl Iterator<Item = u32>) -> BigInt {
        let mut sum = vec![0u64; self.modulus.to_u64_digits().len() + 1];
        for ((m, inverse), (p, r)) in self.cofactors.iter().zip(self.primes.iter().zip(residues)) {
            let factor = u128::from(u64::from(r) * inverse % p);
            let mut carry = 0u128;
            for (i, s) in sum.iter_mut().enumerate() {
                let d = m.get(i).copied().unwrap_or(0);
                let t = factor * u128::from(d) + u128::from(*s) + carry;
                *s = t as u64;
                carry = t >> 64;
            }
        }
        let digits = sum.iter().flat_map(|d| [*d as u32, (*d >> 32) as u32]);
        let value = BigUint::new(digits.collect()) % &self.modulus;
        if &value + &value > self.modulus {
            BigInt::from_biguint(Sign::Minus, &self.modulus - value)
        } else {
            BigInt::from(value)
        }
    }
}

/// The coefficients of a polynomial as integers with the leading coefficient
/// first, without a common factor, from the residues of the monic one: `None`
/// if there are too few primes.
fn integral(
    images: &Images,
    remainders: &Remainders,
    range: std::ops::Range<usize>,
) -> PResult<Option<Vec<BigInt>>> {
    let primes = images.primes.len();
    let modulus = BigInt::from(remainders.modulus.clone());
    // A few bits less, so that an accident is unlikely.
    let limit = modulus.bits().saturating_sub(24) / 2;
    let mut denominator = BigInt::one();
    let mut values: Vec<BigInt> = vec![];
    let symmetric = |n: BigInt| {
        let r = n.mod_floor(&modulus);
        if &r + &r > modulus { r - &modulus } else { r }
    };
    for k in range {
        // With the common factor, below.
        turns::long(4 * turns::combining(primes))?;
        let value = remainders.combine(images.values.iter().map(|v| v[k]));
        let scaled = symmetric(value * &denominator);
        if scaled.bits() + 24 <= modulus.bits() {
            values.push(scaled);
            continue;
        }
        // Another denominator: both parts have at most half of the bits.
        let Some(q) = turns::reconstruct(&scaled, &modulus, primes)? else {
            return Ok(None);
        };
        denominator *= q.denom();
        if denominator.bits() > limit || q.numer().bits() > limit {
            return Ok(None);
        }
        for v in &mut values {
            *v *= q.denom();
        }
        values.push(q.numer().clone());
    }
    values.insert(0, denominator);
    let common = values.iter().fold(BigInt::zero(), |g, v| {
        if g.is_one() {
            g
        } else {
            crate::intgcd::gcd(&g, v)
        }
    });
    if !common.is_one() {
        for v in &mut values {
            *v /= &common;
        }
    }
    Ok(Some(values))
}

/// A basis over the rational numbers that fits all the images. Whether it is
/// right remains to be proved.
pub(super) struct Candidate {
    /// The generators and then the basis: integer coefficients without a
    /// common factor, the leading one first and positive.
    pub(super) polynomials: Vec<Vec<BigInt>>,
    pub(super) primes: Vec<u64>,
}

/// The generators as the engine has them.
pub(super) fn generators(trace: &Trace, polys: &[IntegralTerms]) -> Option<Vec<Vec<BigInt>>> {
    let engine = &trace.engine;
    let monomial = |i: u32| engine.layout.unpack(engine.table.words(&engine.layout, i));
    engine
        .origins
        .iter()
        .zip(&engine.monomials)
        .map(|(&origin, monomials)| {
            let terms: HashMap<&[usize], &BigInt> =
                polys[origin].iter().map(|(m, c)| (&m[..], c)).collect();
            // Not one lost modulo the first prime.
            (monomials.len() == terms.len()).then(|| {
                monomials
                    .iter()
                    .map(|&m| terms[&monomial(m)[..]].clone())
                    .collect()
            })
        })
        .collect()
}

pub(super) fn candidate(
    trace: &Trace,
    generators: &[Vec<BigInt>],
    primes: &mut Primes,
) -> Result<Option<Candidate>, Failure> {
    let mut images = Images {
        primes: vec![],
        values: vec![],
    };
    let columns = trace.steps.iter().flat_map(|s| &s.columns);
    let sizes: Vec<usize> = columns.map(|c| c.len() - 1).collect();
    let mut found: Vec<Vec<BigInt>> = vec![];
    let mut start = 0;
    let mut misfits = 0;
    let mut enough = LANES;
    loop {
        within_work()?;
        let Some(batch) = primes.batch() else {
            return Ok(None);
        };
        let Some(image) = trace.repeat(generators, batch)? else {
            // One of these primes doesn't fit the first one, or the other way
            // round.
            misfits += 1;
            if misfits > 1 && images.primes.len() < LANES * misfits {
                return Ok(None);
            }
            continue;
        };
        for (i, p) in batch.into_iter().enumerate() {
            images.primes.push(p);
            let basis = &image[trace.engine.inputs..];
            images
                .values
                .push(basis.iter().flat_map(|f| &f[1..]).map(|c| c[i]).collect());
        }
        if images.primes.len() < enough {
            continue;
        }
        enough = more(images.primes.len());
        // What earlier primes gave has to fit these ones.
        let lengths = found
            .iter()
            .map(|f| f.len() * (10 + f[0].bits() as usize / 8));
        turns::long(LANES * lengths.sum::<usize>())?;
        let mut at = 0;
        for (f, size) in found.iter().zip(&sizes) {
            for (p, v) in images.primes.iter().zip(&images.values).rev().take(LANES) {
                let field = Half::new(*p);
                let lead = residue(&f[0], *p) as u32;
                let fits = |(c, r): (&BigInt, &u32)| residue(c, *p) as u32 == field.mul(lead, *r);
                if lead == 0 || !f[1..].iter().zip(&v[at..]).all(fits) {
                    start = 0;
                }
            }
            at += size;
        }
        if start == 0 {
            found.clear();
        }
        let primes = images.primes.len();
        // With the check of what is there already, below.
        turns::long(10 * primes * primes)?;
        let remainders = Remainders::new(&images.primes, 0);
        while found.len() < sizes.len() {
            within_work()?;
            let size = sizes[found.len()];
            let Some(f) = integral(&images, &remainders, start..start + size)? else {
                break;
            };
            start += size;
            found.push(f);
        }
        if found.len() == sizes.len() {
            let mut polynomials = generators.to_vec();
            polynomials.append(&mut found);
            return Ok(Some(Candidate {
                polynomials,
                primes: images.primes,
            }));
        }
    }
}

/// The reduced basis of the ideal of `polys`, each polynomial without zero
/// coefficients: integer coefficients without a common factor, the leading one
/// first and positive, by decreasing monomial. `None` when the order isn't
/// global, an exponent is too large, or there is no proof.
pub(super) fn groebner(
    polys: &[IntegralTerms],
    variables: usize,
    order: MonomialOrder,
) -> PResult<Option<Vec<IntegralTerms>>> {
    let homogeneous: Vec<IntegralTerms> = polys
        .iter()
        .filter(|f| !f.is_empty())
        .map(|f| {
            let degree = |m: &[usize]| m.iter().sum::<usize>();
            let top = f.iter().map(|(m, _)| degree(m)).max().unwrap_or(0);
            let term = |(m, c): &(Vec<usize>, BigInt)| {
                let mut m = m.clone();
                m.push(top - degree(&m));
                (m, c.clone())
            };
            f.iter().map(term).collect()
        })
        .collect();
    // A constant generates everything, and a homogeneous ideal has none
    // unless it's given.
    let constant = |f: &IntegralTerms| f.iter().all(|(m, _)| m.iter().all(|e| *e == 0));
    if homogeneous.iter().any(constant) {
        return Ok(Some(vec![vec![(vec![0; variables], BigInt::one())]]));
    }
    for bits in [8, 16, 32] {
        let (Some(layout), Some(plain)) = (
            Layout::homogeneous(variables, bits, order),
            Layout::new(variables, bits, order),
        ) else {
            return Ok(None);
        };
        match attempts(&homogeneous, &layout, &plain) {
            Ok(basis) => return Ok(basis),
            Err(failure) => failure.stopped()?,
        }
    }
    Ok(None)
}

/// With how many primes to try again what `primes` didn't suffice for. A try
/// costs the square of their number, so all tries cost a few times the last one.
pub(super) fn more(primes: usize) -> usize {
    primes + (primes / 8).next_multiple_of(LANES).max(LANES)
}

/// How many primes may give a trace that turns out wrong. One in a billion does.
const ATTEMPTS: usize = 3;

fn attempts(
    polys: &[IntegralTerms],
    layout: &Layout,
    plain: &Layout,
) -> Result<Option<Vec<IntegralTerms>>, Failure> {
    let mut primes = Primes::new(polys);
    for _ in 0..ATTEMPTS {
        let Some(p) = primes.next() else {
            break;
        };
        let Some(trace) = Trace::new(layout, plain, polys, p)? else {
            continue;
        };
        let Some(generators) = generators(&trace, polys) else {
            continue;
        };
        let Some(candidate) = candidate(&trace, &generators, &mut primes)? else {
            continue;
        };
        let proof = prove(&trace, &candidate, &mut primes)?;
        if proof == Verdict::TooLarge {
            return Ok(None);
        }
        if proof == Verdict::Proved {
            let polynomials = &candidate.polynomials;
            let terms = |(i, m): &(usize, Vec<Vec<usize>>)| {
                let f = polynomials.get(*i)?;
                (m.len() == f.len()).then(|| m.iter().cloned().zip(f.iter().cloned()).collect())
            };
            return Ok(trace.result.iter().map(terms).collect());
        }
    }
    Ok(None)
}
