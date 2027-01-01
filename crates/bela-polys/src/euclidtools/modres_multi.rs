//! Resultants in several variables over `ZZ` and `QQ`, multimodularly: the
//! other variables are evaluated on a grid in `GF(p)`, and the values of the
//! resultant interpolated and combined for several primes.
//!
//! The resultant is the Sylvester determinant for the degrees `n` and `m` of
//! `f` and `g` in the first variable, which commutes with every evaluation and
//! every prime, also where a leading coefficient vanishes ([`Image::value`]).
//! Its degree in each other variable and its coefficients are bounded: the
//! latter by Hadamard's inequality on the unit circles, with the sum of the
//! absolute values of the coefficients for each entry. So enough points and
//! primes give the resultant itself, like the remainder sequence does.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed as _, Zero as _};

use super::modres::{interpolate_while, res_mod};
use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict};
use crate::densetools::dmp_clear_denoms;
use crate::domain::{Coef, Dom, PResult, PolyError, within_work};
use crate::zmod::{Crt, Primes, add, mul, pow, residue, sub, symmetric};

/// More steps than this ([`steps`]): leave it to the remainder sequence.
const LARGEST: usize = 1 << 27;

/// With more steps than this, what is sparse is left to the remainder sequence,
/// which may need next to nothing where the grid is large.
const LARGEST_SPARSE: usize = 1 << 20;

/// Sparse: less than one in so many coefficients isn't zero.
const SPARSE: usize = 8;

/// The coefficients of the powers of the first variable, the constant one
/// first, each dense in the other variables, the next one outermost.
struct Dense {
    rows: Vec<Vec<BigInt>>,
    degrees: Vec<usize>,
    /// The degree in all variables together.
    total: usize,
    /// The number of coefficients that aren't zero.
    terms: usize,
}

impl Dense {
    fn new(f: &Dmp, u: usize) -> Option<Dense> {
        let terms = dmp_to_dict(f, u);
        let mut degrees = vec![0; u];
        let (mut n, mut total) = (0, 0);
        for (monom, _) in &terms {
            n = n.max(monom[0]);
            total = total.max(monom.iter().sum());
            for (d, e) in degrees.iter_mut().zip(&monom[1..]) {
                *d = (*d).max(*e);
            }
        }
        let size = degrees
            .iter()
            .try_fold(n + 1, |s, d| usize::checked_mul(s, d + 1));
        let size = size.filter(|s| *s <= LARGEST / 64)? / (n + 1);
        let count = terms.len();
        let mut rows = vec![vec![BigInt::zero(); size]; n + 1];
        for (monom, c) in terms {
            let others = monom[1..].iter().zip(&degrees);
            let at = others.fold(0, |at, (e, d)| at * (d + 1) + e);
            rows[monom[0]][at] = c.as_int().clone();
        }
        Some(Dense {
            rows,
            degrees,
            total,
            terms: count,
        })
    }

    fn degree(&self) -> usize {
        self.rows.len() - 1
    }

    fn is_sparse(&self) -> bool {
        self.terms < self.rows.len() * self.rows[0].len() / SPARSE
    }

    /// The square of the norm of a row of the matrix, with the sum of the
    /// absolute values for each entry.
    fn norm(&self) -> BigInt {
        let sum = |c: &Vec<BigInt>| c.iter().map(|c| c.abs()).sum::<BigInt>();
        self.rows.iter().map(sum).map(|s| &s * &s).sum()
    }

    fn image(&self, p: u64) -> Vec<Vec<u64>> {
        let row = |row: &Vec<BigInt>| row.iter().map(|c| residue(c, p)).collect();
        self.rows.iter().map(row).collect()
    }
}

struct Image<'a> {
    p: u64,
    f: &'a [usize],
    g: &'a [usize],
    /// The bounds of the degrees of the resultant.
    degrees: &'a [usize],
}

impl Image<'_> {
    /// The resultant in the variables from `level` on, dense.
    fn resultant(&self, f: &[Vec<u64>], g: &[Vec<u64>], level: usize) -> PResult<Vec<u64>> {
        let Some(&degree) = self.degrees.get(level) else {
            bela_par::work::charge(1 + f.len() * g.len() / 16);
            within_work()?;
            return Ok(vec![self.value(f, g)]);
        };
        let points: Vec<u64> = (0..=degree as u64).collect();
        let size = f.len() * f[0].len() + g.len() * g[0].len();
        let values: Vec<Vec<u64>> = points
            .iter()
            .map(|&t| {
                bela_par::work::charge(size / 16);
                within_work()?;
                let f = self.at(f, self.f[level], t);
                self.resultant(&f, &self.at(g, self.g[level], t), level + 1)
            })
            .collect::<PResult<_>>()?;
        let inner = values[0].len();
        let mut out = vec![0; points.len() * inner];
        for i in 0..inner {
            let column: Vec<u64> = values.iter().map(|v| v[i]).collect();
            if column.iter().any(|c| *c != 0) {
                let go_on = || {
                    bela_par::work::charge(1 + points.len() / 16);
                    !bela_par::work::stop()
                };
                let coefficients = interpolate_while(&points, &column, self.p, go_on)
                    .ok_or_else(|| PolyError::NotImplemented("work limit reached".into()))?;
                for (e, c) in coefficients.into_iter().enumerate() {
                    out[e * inner + i] = c;
                }
            }
        }
        Ok(out)
    }

    /// The rows with the outermost variable, of this degree, set to `t`.
    fn at(&self, rows: &[Vec<u64>], degree: usize, t: u64) -> Vec<Vec<u64>> {
        let inner = rows[0].len() / (degree + 1);
        let value = |row: &Vec<u64>| {
            let mut sum = vec![0; inner];
            for part in row.chunks_exact(inner).rev() {
                for (s, c) in sum.iter_mut().zip(part) {
                    *s = add(mul(*s, t, self.p), *c, self.p);
                }
            }
            sum
        };
        rows.iter().map(value).collect()
    }

    /// The determinant for the degrees `n` and `m`, also if the coefficients of
    /// `x**n` or `x**m` are zero. With `deg f = k < n` the first `n - k` columns
    /// have the leading coefficient of `g` only, below the `m` rows of `f`.
    fn value(&self, f: &[Vec<u64>], g: &[Vec<u64>]) -> u64 {
        let p = self.p;
        let (n, m) = (f.len() - 1, g.len() - 1);
        let strip = |f: &[Vec<u64>]| {
            let top = f.iter().rposition(|c| c[0] != 0)?;
            Some(f[..=top].iter().rev().map(|c| c[0]).collect::<Vec<u64>>())
        };
        let (Some(f), Some(g)) = (strip(f), strip(g)) else {
            return 0;
        };
        let (less_f, less_g) = (n + 1 - f.len(), m + 1 - g.len());
        if less_f > 0 && less_g > 0 {
            return 0;
        }
        let lead = if less_f > 0 { g[0] } else { f[0] };
        let factor = pow(lead, (less_f + less_g) as u64, p);
        let value = mul(factor, res_mod(f, g, p), p);
        if less_f * m % 2 == 1 {
            sub(0, value, p)
        } else {
            value
        }
    }
}

/// About how many steps the resultant modulo one prime takes, with these bounds
/// of its degrees: at each level the values at the points, and for each
/// coefficient in the further variables an interpolation, which is quadratic.
fn steps(f: &Dense, g: &Dense, degrees: &[usize]) -> usize {
    let grid = |degrees: &[usize]| {
        let points = degrees.iter().map(|d| d + 1);
        points.fold(1, usize::saturating_mul)
    };
    let size = |f: &Dense, level: usize| f.rows.len().saturating_mul(grid(&f.degrees[level..]));
    let mut all = grid(degrees).saturating_mul(f.degree() * g.degree() + 20);
    for (level, d) in degrees.iter().enumerate() {
        let points = d + 1;
        let values = points.saturating_mul(size(f, level).saturating_add(size(g, level)));
        let passes = points.saturating_mul(points).saturating_mul(2);
        let interpolation = passes.saturating_mul(grid(&degrees[level + 1..]));
        let once = values.saturating_add(interpolation);
        all = all.saturating_add(once.saturating_mul(grid(&degrees[..level])));
    }
    all
}

/// The resultant of two polynomials in `u + 1` variables, or `None` if it is
/// left to the remainder sequence.
pub(super) fn resultant(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<Option<Dmp>> {
    if u == 0 || !matches!(k, Dom::ZZ | Dom::QQ) {
        return Ok(None);
    }
    let (cf, f) = dmp_clear_denoms(f, u, k, Some(&Dom::ZZ), true);
    let (cg, g) = dmp_clear_denoms(g, u, k, Some(&Dom::ZZ), true);
    let (Some(f), Some(g)) = (Dense::new(&f, u), Dense::new(&g, u)) else {
        return Ok(None);
    };
    let (n, m) = (f.degree(), g.degree());
    // Short sequences have no time to grow, and the grid grows with `u`.
    let least = if u > 2 { u + 1 } else { 2 };
    if n.min(m) < least || n + m < 6 {
        return Ok(None);
    }
    // Each product in the determinant has `m` entries of `f` and `n` of `g`, and
    // the degrees of their powers of the first variable are `n*m` in all.
    let total = m * f.total + n * g.total - n * m;
    let degrees: Vec<usize> = f
        .degrees
        .iter()
        .zip(&g.degrees)
        .map(|(a, b)| (m * a + n * b).min(total))
        .collect();
    let bound = f.norm().pow(m as u32) * g.norm().pow(n as u32);
    let primes = bound.bits() as usize / 62 + 1;
    let work = primes.saturating_mul(steps(&f, &g, &degrees));
    if work > LARGEST || (work > LARGEST_SPARSE && (f.is_sparse() || g.is_sparse())) {
        return Ok(None);
    }
    let mut crt = Crt::new();
    for p in Primes::new() {
        if &crt.modulus * &crt.modulus > 4 * &bound {
            break;
        }
        let image = Image {
            p,
            f: &f.degrees,
            g: &g.degrees,
            degrees: &degrees,
        };
        crt.add_image(&image.resultant(&f.image(p), &g.image(p), 0)?, p);
    }
    // res(a*f, b*g) = a**m * b**n * res(f, g)
    let scale = cf.as_int().pow(m as u32) * cg.as_int().pow(n as u32);
    let mut terms = vec![];
    for (at, c) in crt.values.iter().enumerate() {
        let c = symmetric(c, &crt.modulus);
        if c.is_zero() {
            continue;
        }
        let (mut rest, mut monom) = (at, vec![0; u]);
        for (e, d) in monom.iter_mut().zip(&degrees).rev() {
            (*e, rest) = (rest % (d + 1), rest / (d + 1));
        }
        let c = match k {
            Dom::ZZ => Coef::Int(c),
            _ => Coef::Rat(BigRational::new(c, scale.clone())),
        };
        terms.push((monom, c));
    }
    Ok(Some(dmp_from_dict(&terms, u - 1, k)))
}

#[cfg(test)]
#[path = "modres_multi/tests.rs"]
mod tests;
