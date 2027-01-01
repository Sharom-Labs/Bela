//! The gcd over an algebraic number field `QQ(a)`, multimodularly.
//!
//! The remainders of Euclid's algorithm over `QQ(a)` have coefficients that
//! grow with each step, where the gcd itself has short ones. So the gcd is
//! computed in `R = GF(p)[z]/(m)`, for the minimal polynomial `m` and several
//! primes `p`: in one variable by Euclid's algorithm, in several ones by
//! evaluating the last variable and interpolating (W. S. Brown, "On Euclid's
//! algorithm and the computation of polynomial greatest common divisors",
//! J. ACM 18, 1971). Rational reconstruction gives a candidate. `R` need not
//! be a field: a prime that meets an element without an inverse is left out.
//!
//! **Why the result is right.** The candidate `h` divides `f` and `g`, which is
//! checked over `QQ(a)`. It remains that it isn't too small. Let `d` be the gcd
//! with the leading coefficient 1 in the lexicographic order. Take `p` so that
//! the leading coefficients of `f` and `g` are units of `R`, their coefficients
//! and those of `m` have no `p` in a denominator, and `m` has no double factor
//! modulo `p`. Then the coefficients of `QQ(a)` without `p` in a denominator are
//! integrally closed, and by Gauss's lemma those of `d` are such ones. So `d`
//! modulo `p`, with its leading monomial, divides `f` and `g` modulo `p`, and
//! hence their gcd there, whose leading monomial is no smaller. The
//! leading monomial of `h` is the least one of these, and `h` divides `d`, so
//! they are equal.

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Zero as _};

use super::Gcd;
use crate::densearith::dmp_div;
use crate::densebasic::{Dmp, Monom, dmp_from_dict, dmp_one, dmp_to_dict, dmp_zero_p};
use crate::domain::{Coef, Dom, PResult, within_work};
use crate::zmod::{Crt, Primes, add, inv, mul, ratrecon, residue, sub};

/// More words for a dense polynomial than this: leave it to other algorithms.
const LARGEST: usize = 1 << 21;

/// So many primes in a row that don't work, and it is left to them too.
const FAILURES: usize = 20;

/// `GF(p)[z]/(m)` with `p < 2**31`. An element has its `n = deg m` coefficients
/// in a row, the constant one first.
struct Ring {
    p: u64,
    n: usize,
    /// `m` without its leading term, which has the coefficient 1.
    m: Vec<u64>,
}

impl Ring {
    fn new(m: &[BigRational], p: u64) -> Option<Ring> {
        let mut low = rational_residues(m, p)?;
        low.reverse();
        let lead = low.pop()?;
        if lead == 0 {
            return None;
        }
        let scale = inv(lead, p);
        let n = low.len();
        let m: Vec<u64> = low.iter().map(|c| mul(*c, scale, p)).collect();
        // No double factor: `m'` is a unit.
        let mut derivative: Vec<u64> = (1..n).map(|i| mul(m[i], i as u64 % p, p)).collect();
        derivative.push(n as u64 % p);
        let ring = Ring { p, n, m };
        if n > 1 {
            ring.inverse(&derivative)?;
        }
        Some(ring)
    }

    fn mul(&self, a: &[u64], b: &[u64]) -> Vec<u64> {
        let (n, p) = (self.n, self.p);
        let mut long = vec![0u64; 2 * n - 1];
        for (i, &x) in a.iter().enumerate() {
            if x != 0 {
                for (j, &y) in b.iter().enumerate() {
                    long[i + j] = (long[i + j] + x * y) % p;
                }
            }
        }
        for top in (n..2 * n - 1).rev() {
            let c = long[top];
            if c != 0 {
                for (k, &y) in self.m.iter().enumerate() {
                    let at = &mut long[top - n + k];
                    *at = sub(*at, c * y % p, p);
                }
            }
        }
        long.truncate(n);
        long
    }

    /// The inverse, or `None` for an element that isn't a unit.
    fn inverse(&self, a: &[u64]) -> Option<Vec<u64>> {
        let p = self.p;
        let degree = |f: &[u64]| f.iter().rposition(|c| *c != 0);
        let mut r0 = self.m.clone();
        r0.push(1);
        let mut r1 = a.to_vec();
        r1.push(0);
        let (mut s0, mut s1) = (vec![0u64; self.n + 1], vec![0u64; self.n + 1]);
        s1[0] = 1;
        loop {
            let d1 = degree(&r1)?;
            let scale = inv(r1[d1], p);
            if d1 == 0 {
                s1.truncate(self.n);
                return Some(s1.iter().map(|c| mul(*c, scale, p)).collect());
            }
            while let Some(d0) = degree(&r0).filter(|d0| *d0 >= d1) {
                let q = p - mul(r0[d0], scale, p);
                let shift = d0 - d1;
                for i in 0..=d1 {
                    r0[i + shift] = (r0[i + shift] + q * r1[i]) % p;
                }
                for i in 0..=self.n - shift {
                    s0[i + shift] = (s0[i + shift] + q * s1[i]) % p;
                }
            }
            std::mem::swap(&mut r0, &mut r1);
            std::mem::swap(&mut s0, &mut s1);
        }
    }

    // Polynomials in one variable have their coefficients in a row, the
    // constant one first, and the leading one isn't zero.

    fn trim(&self, f: &mut Vec<u64>) {
        let length = f
            .iter()
            .rposition(|c| *c != 0)
            .map_or(0, |i| i / self.n + 1);
        f.truncate(length * self.n);
    }

    fn scaled(&self, f: &[u64], c: &[u64]) -> Vec<u64> {
        f.chunks_exact(self.n)
            .flat_map(|a| {
                if is_zero(a) {
                    a.to_vec()
                } else {
                    self.mul(a, c)
                }
            })
            .collect()
    }

    fn monic(&self, f: &[u64]) -> Option<Vec<u64>> {
        let lead = self.inverse(&f[f.len() - self.n..])?;
        Some(self.scaled(f, &lead))
    }

    /// The remainder in `f` and the quotient, for a monic `g`.
    fn divide(&self, f: &mut Vec<u64>, g: &[u64]) -> Vec<u64> {
        let (n, p) = (self.n, self.p);
        let Some(steps) = (f.len() + n).checked_sub(g.len()) else {
            return vec![];
        };
        let below = g.len() - n;
        let mut quotient = vec![0; steps];
        for at in (0..steps).step_by(n).rev() {
            let c = f[at + below..at + below + n].to_vec();
            if !is_zero(&c) {
                for (b, x) in g[..below].chunks_exact(n).zip(f[at..].chunks_exact_mut(n)) {
                    if !is_zero(b) {
                        for (x, y) in x.iter_mut().zip(self.mul(b, &c)) {
                            *x = sub(*x, y, p);
                        }
                    }
                }
            }
            quotient[at..at + n].copy_from_slice(&c);
        }
        f.truncate(below);
        self.trim(f);
        quotient
    }

    /// The monic gcd, zero for two zeros. `None` if something has no inverse.
    fn gcd(&self, f: &[u64], g: &[u64]) -> PResult<Option<Vec<u64>>> {
        let (mut a, mut b) = (f.to_vec(), g.to_vec());
        self.trim(&mut a);
        self.trim(&mut b);
        if a.len() < b.len() {
            std::mem::swap(&mut a, &mut b);
        }
        bela_par::work::charge(1 + a.len() * b.len() / 16);
        within_work()?;
        while !b.is_empty() {
            let Some(monic) = self.monic(&b) else {
                return Ok(None);
            };
            if b.len() == self.n {
                return Ok(Some(monic));
            }
            self.divide(&mut a, &monic);
            (a, b) = (monic, a);
        }
        Ok(if a.is_empty() {
            Some(a)
        } else {
            self.monic(&a)
        })
    }

    /// The value at a number.
    fn value(&self, f: &[u64], t: u64) -> Vec<u64> {
        let mut out = vec![0; self.n];
        for a in f.chunks_exact(self.n).rev() {
            for (x, c) in out.iter_mut().zip(a) {
                *x = (*x * t + c) % self.p;
            }
        }
        out
    }

    /// The gcd of the polynomials in the last variable that are the
    /// coefficients of `f`, each of `size` words.
    fn content(&self, f: &[u64], size: usize) -> PResult<Option<Vec<u64>>> {
        let mut content = vec![];
        for a in f.chunks_exact(size).filter(|a| !is_zero(a)) {
            match self.gcd(&content, a)? {
                Some(c) => content = c,
                None => return Ok(None),
            }
            if content.len() == self.n {
                break;
            }
        }
        Ok(Some(content))
    }

    /// `f` divided by its content.
    fn divided(&self, f: &[u64], size: usize, content: &[u64]) -> Vec<u64> {
        if content.len() == self.n {
            return f.to_vec();
        }
        let mut out = Vec::with_capacity(f.len());
        for a in f.chunks_exact(size) {
            let mut a = a.to_vec();
            self.trim(&mut a);
            let mut quotient = self.divide(&mut a, content);
            quotient.resize(size, 0);
            out.extend(quotient);
        }
        out
    }

    /// The gcd of two polynomials, not zero, in `sizes.len()` variables with the
    /// degrees below `sizes`, the coefficients of all monomials in a row. Its
    /// last coefficient that isn't zero, the leading one, is 1.
    fn gcd_in(&self, f: &[u64], g: &[u64], sizes: &[usize]) -> PResult<Option<Vec<u64>>> {
        let (&last, rest) = sizes.split_last().expect("a variable");
        if rest.is_empty() {
            let h = self.gcd(f, g)?;
            return Ok(h.map(|mut h| {
                h.resize(f.len(), 0);
                h
            }));
        }
        let (n, p) = (self.n, self.p);
        let size = last * n;
        macro_rules! unless_none {
            ($e:expr) => {
                match $e {
                    Some(x) => x,
                    None => return Ok(None),
                }
            };
        }
        let (cf, cg) = (
            unless_none!(self.content(f, size)?),
            unless_none!(self.content(g, size)?),
        );
        let common = unless_none!(self.gcd(&cf, &cg)?);
        let (f, g) = (self.divided(f, size, &cf), self.divided(g, size, &cg));
        let lead = |f: &[u64]| {
            let chunks = f.chunks_exact(size);
            chunks
                .rev()
                .find(|a| !is_zero(a))
                .expect("not zero")
                .to_vec()
        };
        let scale = unless_none!(self.gcd(&lead(&f), &lead(&g))?);
        let degree = |f: &[u64]| {
            let degrees = f
                .chunks_exact(size)
                .filter_map(|a| a.iter().rposition(|c| *c != 0));
            degrees.max().expect("not zero") / n
        };
        // The degree of the gcd with the leading coefficient `scale` is less.
        let points = scale.len() / n + degree(&f).min(degree(&g));
        let cells = f.len() / size;
        // Newton's form: the values so far and the product of `t - t_i`.
        let mut sum = vec![0u64; cells * points * n];
        let mut product = vec![1u64];
        let mut least = usize::MAX;
        let mut t = 0;
        let mut failures = 0;
        while product.len() <= points {
            t += 1;
            if failures > FAILURES + points {
                return Ok(None);
            }
            let s = self.value(&scale, t);
            if self.inverse(&s).is_none() {
                failures += 1;
                continue;
            }
            bela_par::work::charge((f.len() + g.len()) / 16);
            within_work()?;
            let at = |f: &[u64]| -> Vec<u64> {
                f.chunks_exact(size)
                    .flat_map(|a| self.value(a, t))
                    .collect()
            };
            let Some(h) = self.gcd_in(&at(&f), &at(&g), rest)? else {
                failures += 1;
                continue;
            };
            let top = h.iter().rposition(|c| *c != 0).expect("not zero") / n;
            if top == 0 {
                // Only the contents have something in common.
                let mut out = common;
                out.resize(cells * size, 0);
                return Ok(Some(out));
            }
            if top > least {
                failures += 1;
                continue;
            }
            if top < least {
                least = top;
                sum.fill(0);
                product = vec![1];
            }
            let h = self.scaled(&h, &s);
            let count = product.len() - 1;
            bela_par::work::charge(cells * count * n / 16);
            let weight = product.iter().rev().fold(0, |v, c| (v * t + c) % p);
            let weight = inv(weight, p);
            for (new, old) in h.chunks_exact(n).zip(sum.chunks_exact_mut(points * n)) {
                let now = self.value(&old[..count * n], t);
                for (i, (a, b)) in new.iter().zip(now).enumerate() {
                    let c = mul(sub(*a, b, p), weight, p);
                    if c != 0 {
                        for (k, w) in product.iter().enumerate() {
                            let x = &mut old[k * n + i];
                            *x = (*x + c * w) % p;
                        }
                    }
                }
            }
            product.insert(0, 0);
            for k in 0..=count {
                product[k] = sub(product[k], t * product[k + 1] % p, p);
            }
        }
        let content = unless_none!(self.content(&sum, points * n)?);
        let sum = self.divided(&sum, points * n, &content);
        let mut out = Vec::with_capacity(f.len());
        for a in sum.chunks_exact(points * n) {
            let mut a = a.to_vec();
            self.trim(&mut a);
            let mut a = self.product(&a, &common);
            if a.len() > size {
                // This prime or the points were no good.
                return Ok(None);
            }
            a.resize(size, 0);
            out.extend(a);
        }
        let top = out.iter().rposition(|c| *c != 0).expect("not zero") / n;
        let lead = unless_none!(self.inverse(&out[top * n..][..n]));
        Ok(Some(self.scaled(&out, &lead)))
    }

    fn product(&self, f: &[u64], g: &[u64]) -> Vec<u64> {
        let n = self.n;
        if f.is_empty() || g.is_empty() {
            return vec![];
        }
        let mut out = vec![0; f.len() + g.len() - n];
        for (i, a) in f.chunks_exact(n).enumerate() {
            for (j, b) in g.chunks_exact(n).enumerate() {
                for (x, y) in out[(i + j) * n..].iter_mut().zip(self.mul(a, b)) {
                    *x = add(*x, y, self.p);
                }
            }
        }
        self.trim(&mut out);
        out
    }
}

fn is_zero(a: &[u64]) -> bool {
    a.iter().all(|c| *c == 0)
}

fn rational_residues(a: &[BigRational], p: u64) -> Option<Vec<u64>> {
    a.iter()
        .map(|c| {
            let d = residue(c.denom(), p);
            (d != 0).then(|| mul(residue(c.numer(), p), inv(d, p), p))
        })
        .collect()
}

/// A polynomial times a number, with integers for the coefficients of the
/// powers of `a`: where they are in a row of all, and they.
struct Integral(Vec<(usize, BigInt)>);

impl Integral {
    fn new(f: &[(Monom, Coef)], sizes: &[usize], n: usize) -> Option<Integral> {
        let mut terms: Vec<(usize, &BigRational)> = vec![];
        for (monom, c) in f {
            let at = monom.iter().zip(sizes).fold(0, |at, (e, s)| at * s + e) * n;
            match c {
                Coef::Alg(a) if a.len() <= n => {
                    terms.extend(a.iter().rev().enumerate().map(|(i, q)| (at + i, q)));
                }
                Coef::GRat(c) if n == 2 => terms.extend([(at, &c.0), (at + 1, &c.1)]),
                _ => return None,
            }
        }
        let common = terms
            .iter()
            .fold(BigInt::one(), |l, (_, q)| l.lcm(q.denom()));
        let integer = |(at, q): (usize, &BigRational)| (at, q.numer() * (&common / q.denom()));
        Some(Integral(terms.into_iter().map(integer).collect()))
    }

    fn image(&self, size: usize, p: u64) -> Vec<u64> {
        let mut out = vec![0; size];
        for (at, c) in &self.0 {
            out[*at] = residue(c, p);
        }
        out
    }
}

/// `(h, f/h, g/h)` with the monic gcd `h` of two polynomials in `u + 1`
/// variables over `k`, a number field or `QQ_I`. `None` for those that are left
/// to other algorithms.
pub(super) fn cofactors(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Option<Gcd<Dmp>>> {
    if dmp_zero_p(f, u) || dmp_zero_p(g, u) {
        return Ok(None);
    }
    let gaussian: Vec<BigRational> = [1, 0, 1].map(|c| BigRational::from(BigInt::from(c))).into();
    let modulus = match k {
        Dom::Alg(field) => &field.modulus,
        Dom::QQ_I => &gaussian,
        _ => return Ok(None),
    };
    let n = modulus.len() - 1;
    let (ft, gt) = (dmp_to_dict(f, u), dmp_to_dict(g, u));
    let mut sizes = vec![1; u + 1];
    for (monom, _) in ft.iter().chain(&gt) {
        for (s, e) in sizes.iter_mut().zip(monom) {
            *s = (*s).max(e + 1);
        }
    }
    let Some(size) = sizes
        .iter()
        .try_fold(n, |a, s| a.checked_mul(*s))
        .filter(|size| *size <= LARGEST && n > 0)
    else {
        return Ok(None);
    };
    let (Some(fi), Some(gi)) = (Integral::new(&ft, &sizes, n), Integral::new(&gt, &sizes, n))
    else {
        return Ok(None);
    };
    let top = |f: &[u64]| f.iter().rposition(|c| *c != 0).map(|i| i / n);
    let first = |f: &Integral| f.0.iter().map(|(at, _)| at / n).max();
    let mut crt = Crt::new();
    let mut least = usize::MAX;
    let (mut count, mut next, mut failures) = (0, 1, 0);
    let mut candidate: Option<Vec<BigRational>> = None;
    for p in Primes::new() {
        within_work()?;
        if failures > FAILURES {
            break;
        }
        failures += 1;
        let Some(ring) = Ring::new(modulus, p) else {
            continue;
        };
        let (fp, gp) = (fi.image(size, p), gi.image(size, p));
        let fits = |image: &[u64], f: &Integral| {
            let top = top(image);
            top == first(f) && top.is_some_and(|t| ring.inverse(&image[t * n..][..n]).is_some())
        };
        if !fits(&fp, &fi) || !fits(&gp, &gi) {
            continue;
        }
        let Some(h) = ring.gcd_in(&fp, &gp, &sizes)? else {
            continue;
        };
        let degree = top(&h).expect("not zero");
        if degree == 0 {
            return Ok(Some((dmp_one(u, k), f.clone(), g.clone())));
        }
        if degree > least {
            continue;
        }
        failures = 0;
        if degree < least {
            least = degree;
            (crt, count, next, candidate) = (Crt::new(), 0, 1, None);
        }
        if let Some(c) = candidate.take()
            && rational_residues(&c, p).is_some_and(|c| c == h)
        {
            let h = polynomial(&c, &sizes, n, k);
            let (cff, rest) = dmp_div(f, &h, u, k)?;
            if dmp_zero_p(&rest, u) {
                let (cfg, rest) = dmp_div(g, &h, u, k)?;
                if dmp_zero_p(&rest, u) {
                    return Ok(Some((h, cff, cfg)));
                }
            }
        }
        crt.add_image(&h, p);
        count += 1;
        bela_par::work::charge(size * count / 8);
        if count >= next {
            next = count + 1 + count / 4;
            let lifted = crt.values.iter().map(|v| {
                if v.is_zero() {
                    Some(BigRational::zero())
                } else {
                    ratrecon(v, &crt.modulus)
                }
            });
            candidate = lifted.collect();
        }
    }
    Ok(None)
}

/// The polynomial with these coefficients of all monomials and powers of `a`.
fn polynomial(c: &[BigRational], sizes: &[usize], n: usize, k: &Dom) -> Dmp {
    let mut terms = vec![];
    for (at, c) in c.chunks_exact(n).enumerate() {
        let Some(top) = c.iter().rposition(|c| !c.is_zero()) else {
            continue;
        };
        let mut rest = at;
        let mut monom: Monom = vec![0; sizes.len()];
        for (e, s) in monom.iter_mut().zip(sizes).rev() {
            (*e, rest) = (rest % s, rest / s);
        }
        let c = match k {
            Dom::QQ_I => Coef::GRat(Box::new((c[0].clone(), c[1].clone()))),
            _ => Coef::Alg(Arc::new(c[..=top].iter().rev().cloned().collect())),
        };
        terms.push((monom, c));
    }
    dmp_from_dict(&terms, sizes.len() - 1, k)
}

#[cfg(test)]
#[path = "number_field/tests.rs"]
mod tests;
