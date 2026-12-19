//! Bounded Zippel interpolation over word-size prime fields, certified over ZZ.
//!
//! Sparse supports are discovered one variable at a time. A monomial shear
//! makes the leading coefficients monomials without expanding the support;
//! their gcd fixes the scale of every univariate image. CRT only guesses an
//! integer answer: exact division and a degree-preserving image certify it.
//! Unlucky images, support collisions and exhausted work bounds return None.

use std::collections::{BTreeMap, BTreeSet};

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{Signed as _, Zero as _};

use super::{Monom, MonomialOrder, SPoly};
use crate::domain::{Coef, Dom, PResult};
use crate::euclidtools::modgcd_zz::gcd_mod as gcd;
use crate::zmod::{self, Crt, Primes};

const MAX_TERMS: usize = 128;
const MAX_DEGREE: usize = 512;
const MAX_IMAGES: usize = 8192;
const MAX_PRIMES: usize = 8;
type Image = BTreeMap<Monom, u64>;
type Triple = (SPoly, SPoly, SPoly);

/// Keep the inexpensive heuristic for small dense boxes. The bounds are also
/// important for rejected guesses: this path must not create a new slow tail.
pub(super) fn eligible(f: &SPoly, g: &SPoly) -> bool {
    let n = f.ring.ngens();
    (4..=32).contains(&n)
        && f.ring == g.ring
        && f.ring.dom == Dom::ZZ
        && f.ring.order == MonomialOrder::Lex
        && f.terms.len().min(g.terms.len()) >= 2
        && f.terms.len().max(g.terms.len()) >= 24
        && f.terms.len().max(g.terms.len()) <= 4096
        && (0..n)
            .map(|i| {
                f.degree_in(i)
                    .unwrap()
                    .max(g.degree_in(i).unwrap())
                    .saturating_add(1)
            })
            .fold(1usize, usize::saturating_mul)
            >= 16384
        && f.terms
            .values()
            .chain(g.terms.values())
            .all(|c| matches!(c, Coef::Int(v) if v.bits() <= 1024))
}

struct Input {
    terms: Vec<(Monom, BigInt)>,
    degree: usize,
    leading: (Monom, BigInt),
}

impl Input {
    fn shear(f: &SPoly, weights: &[usize]) -> Option<Self> {
        let mut terms = Vec::with_capacity(f.terms.len());
        for (m, c) in f.terms.iter() {
            // A narrow weighted width can hide enormous homogeneous
            // exponents. Bound power-table allocations before any image.
            if m.iter().any(|&e| e > MAX_DEGREE) {
                return None;
            }
            let degree = m
                .iter()
                .zip(weights)
                .try_fold(0usize, |sum, (e, w)| sum.checked_add(e.checked_mul(*w)?))?;
            let mut m = m.clone();
            m[0] = degree;
            terms.push((m, c.as_int().clone()));
        }
        let low = terms.iter().map(|(m, _)| m[0]).min()?;
        for (m, _) in &mut terms {
            m[0] -= low;
        }
        let degree = terms.iter().map(|(m, _)| m[0]).max()?;
        if degree > MAX_DEGREE {
            return None;
        }
        let mut top = terms.iter().filter(|(m, _)| m[0] == degree);
        let leading = top.next()?.clone();
        if top.next().is_some() {
            return None;
        }
        Some(Self {
            terms,
            degree,
            leading,
        })
    }

    fn residues(&self, p: u64) -> Vec<(Monom, u64)> {
        self.terms
            .iter()
            .map(|(m, c)| (m.clone(), zmod::residue(c, p)))
            .collect()
    }
}

fn evaluate(terms: &[(Monom, u64)], degree: usize, point: &[u64], p: u64) -> Vec<u64> {
    let mut powers = vec![vec![]; point.len()];
    for i in 1..point.len() {
        let degree = terms.iter().map(|(m, _)| m[i]).max().unwrap_or(0);
        powers[i] = vec![1; degree + 1];
        for j in 1..=degree {
            powers[i][j] = zmod::mul(powers[i][j - 1], point[i], p);
        }
    }
    let mut out = vec![0; degree + 1];
    for (m, c) in terms {
        let value = (1..m.len()).fold(*c, |v, i| zmod::mul(v, powers[i][m[i]], p));
        out[degree - m[0]] = zmod::add(out[degree - m[0]], value, p);
    }
    out
}

fn monomial(m: &[usize], point: &[u64], p: u64) -> u64 {
    (1..m.len()).fold(1, |v, i| {
        zmod::mul(v, zmod::pow(point[i], m[i] as u64, p), p)
    })
}

struct Images<'a> {
    f: Vec<(Monom, u64)>,
    g: Vec<(Monom, u64)>,
    input_f: &'a Input,
    input_g: &'a Input,
    leading: &'a Monom,
    scale: u64,
    p: u64,
    count: usize,
    work: usize,
}

impl Images<'_> {
    fn at(&mut self, point: &[u64], degree: Option<usize>) -> Option<Vec<u64>> {
        self.count += 1;
        if self.count > MAX_IMAGES {
            return None;
        }
        let cost = self
            .input_f
            .degree
            .saturating_mul(self.input_g.degree)
            .saturating_add((self.f.len() + self.g.len()).saturating_mul(point.len()));
        self.work = self.work.checked_sub(cost)?;
        let f = evaluate(&self.f, self.input_f.degree, point, self.p);
        let g = evaluate(&self.g, self.input_g.degree, point, self.p);
        if f[0] == 0 || g[0] == 0 {
            return None;
        }
        let mut h = gcd(f, g, self.p);
        if degree.is_some_and(|d| h.len() != d + 1) {
            return None;
        }
        let scale = zmod::mul(self.scale, monomial(self.leading, point, self.p), self.p);
        for c in &mut h {
            *c = zmod::mul(*c, scale, self.p);
        }
        Some(h)
    }
}

/// Inverse of the evaluation matrix [nodes[j]**(i+offset)]. Distinct nonzero
/// nodes are required; a collision is an unlucky sparse skeleton, not an error.
fn inverse(nodes: &[u64], offset: usize, p: u64) -> Option<Vec<Vec<u64>>> {
    let n = nodes.len();
    if n > MAX_TERMS || nodes.iter().copied().collect::<BTreeSet<_>>().len() != n {
        return None;
    }
    let mut matrix = vec![vec![0; 2 * n]; n];
    for (i, row) in matrix.iter_mut().enumerate() {
        for (j, &node) in nodes.iter().enumerate() {
            row[j] = zmod::pow(node, (i + offset) as u64, p);
        }
        row[n + i] = 1;
    }
    for col in 0..n {
        let pivot = (col..n).find(|&i| matrix[i][col] != 0)?;
        matrix.swap(col, pivot);
        let inv = zmod::inv(matrix[col][col], p);
        for v in &mut matrix[col] {
            *v = zmod::mul(*v, inv, p);
        }
        let pivot = matrix[col].clone();
        for (i, row) in matrix.iter_mut().enumerate() {
            if i == col {
                continue;
            }
            let factor = row[col];
            if factor == 0 {
                continue;
            }
            for (value, &entry) in row[col..].iter_mut().zip(&pivot[col..]) {
                *value = zmod::sub(*value, zmod::mul(factor, entry, p), p);
            }
        }
    }
    Some(matrix.into_iter().map(|row| row[n..].to_vec()).collect())
}

fn dot(a: &[u64], b: &[u64], p: u64) -> u64 {
    a.iter()
        .zip(b)
        .fold(0, |v, (&a, &b)| zmod::add(v, zmod::mul(a, b, p), p))
}

fn interpolate(
    f: &Input,
    g: &Input,
    leading: &Monom,
    scale: &BigInt,
    p: u64,
    trial: usize,
) -> Option<(usize, Image)> {
    if zmod::residue(&f.leading.1, p) == 0 || zmod::residue(&g.leading.1, p) == 0 {
        return None;
    }
    let n = leading.len();
    let alpha: Vec<u64> = (0..n)
        .map(|i| 2 + ((i + 1) * 17 + trial * 31) as u64)
        .collect();
    let mut images = Images {
        f: f.residues(p),
        g: g.residues(p),
        input_f: f,
        input_g: g,
        leading,
        scale: zmod::residue(scale, p),
        p,
        count: 0,
        work: 8_000_000,
    };
    let initial = images.at(&alpha, None)?;
    let degree = initial.len() - 1;
    if degree == 0 {
        return Some((0, BTreeMap::new()));
    }
    let mut support: Image = initial
        .into_iter()
        .enumerate()
        .filter(|(_, c)| *c != 0)
        .map(|(i, c)| {
            let mut m = vec![0; n];
            m[0] = degree - i;
            (m, c)
        })
        .collect();
    for k in 1..n {
        let df = f.terms.iter().map(|(m, _)| m[k]).max()?;
        let dg = g.terms.iter().map(|(m, _)| m[k]).max()?;
        let bound = df.min(dg) + leading[k];
        if bound > 32 {
            return None;
        }
        let ys: Vec<_> = (0..=bound).map(|j| alpha[k] + j as u64 + 1).collect();
        // Dense samples index the nodes, not the powers: transpose the
        // inverse used by the sparse (power-indexed) evaluations.
        let transposed = inverse(&ys, 0, p)?;
        let dense_inverse: Vec<Vec<u64>> = (0..ys.len())
            .map(|j| (0..ys.len()).map(|i| transposed[i][j]).collect())
            .collect();
        let mut groups: BTreeMap<usize, Vec<Monom>> = BTreeMap::new();
        for m in support.keys() {
            groups.entry(m[0]).or_default().push(m.clone());
        }
        let samples = groups.values().map(Vec::len).max()?;
        let mut inverses = BTreeMap::new();
        for (&degree, monoms) in &groups {
            let nodes: Vec<_> = monoms.iter().map(|m| monomial(m, &alpha, p)).collect();
            inverses.insert(degree, inverse(&nodes, 1, p)?);
        }
        let mut values: BTreeMap<Monom, Vec<u64>> =
            support.keys().cloned().map(|m| (m, vec![])).collect();
        for &y in &ys {
            let mut replies = vec![];
            for r in 0..samples {
                let mut point = alpha.clone();
                for i in 1..k {
                    point[i] = zmod::pow(alpha[i], (r + 1) as u64, p);
                }
                point[k] = y;
                replies.push(images.at(&point, Some(degree))?);
            }
            for (&exponent, monoms) in &groups {
                let rhs: Vec<_> = replies[..monoms.len()]
                    .iter()
                    .map(|h| h[degree - exponent])
                    .collect();
                for (m, row) in monoms.iter().zip(&inverses[&exponent]) {
                    values.get_mut(m)?.push(dot(row, &rhs, p));
                }
            }
        }
        support.clear();
        for (m, ys) in values {
            for (exponent, row) in dense_inverse.iter().enumerate() {
                let coefficient = dot(row, &ys, p);
                if coefficient != 0 {
                    let mut m = m.clone();
                    m[k] = exponent;
                    support.insert(m, coefficient);
                }
            }
        }
        if support.len() > MAX_TERMS {
            return None;
        }
    }
    // Reject a missed sparse support before feeding it to integer CRT. Exact
    // integer certification below is still required; this is only a filter.
    for extra in [101, 113] {
        let point: Vec<_> = alpha.iter().map(|v| v + extra).collect();
        let h = images.at(&point, Some(degree))?;
        let terms: Vec<_> = support.iter().map(|(m, c)| (m.clone(), *c)).collect();
        if evaluate(&terms, degree, &point, p) != h {
            return None;
        }
    }
    Some((degree, support))
}

fn strip_monomial(f: &SPoly) -> (Monom, SPoly) {
    let low = f.tail_degrees().unwrap();
    (
        low.clone(),
        SPoly::from_terms(
            &f.ring,
            f.terms
                .iter()
                .map(|(m, c)| (m.iter().zip(&low).map(|(a, b)| a - b).collect(), c.clone())),
        ),
    )
}

fn unshear(f: &SPoly, weights: &[usize]) -> Option<SPoly> {
    let mut terms = vec![];
    let mut low = i64::MAX;
    for (m, c) in f.terms.iter() {
        let main = m[0] as i64
            - m.iter()
                .zip(weights)
                .skip(1)
                .map(|(a, b)| (a * b) as i64)
                .sum::<i64>();
        low = low.min(main);
        terms.push((m.clone(), c.clone(), main));
    }
    if terms.is_empty() {
        return None;
    }
    Some(SPoly::from_terms(
        &f.ring,
        terms.into_iter().map(|(mut m, c, e)| {
            m[0] = (e - low) as usize;
            (m, c)
        }),
    ))
}

fn width(f: &SPoly, weights: &[usize]) -> usize {
    let mut low = usize::MAX;
    let mut high = 0;
    for m in f.terms.keys() {
        let e = m.iter().zip(weights).map(|(a, b)| a * b).sum();
        low = low.min(e);
        high = high.max(e);
    }
    high - low
}

pub(super) fn certified(
    f: &SPoly,
    g: &SPoly,
    line_bound: Option<usize>,
) -> PResult<Option<Triple>> {
    if f.ring != g.ring
        || f.ring.dom != Dom::ZZ
        || f.ring.order != MonomialOrder::Lex
        || f.is_zero()
        || g.is_zero()
    {
        return Ok(None);
    }
    let n = f.ring.ngens();
    if !(2..=32).contains(&n) {
        return Ok(None);
    }
    if !f
        .terms
        .values()
        .chain(g.terms.values())
        .all(|c| matches!(c,Coef::Int(v) if v.bits()<=1024))
    {
        return Ok(None);
    }
    let (fm, fp) = strip_monomial(f);
    let (gm, gp) = strip_monomial(g);
    let (fc, fp) = fp.primitive()?;
    let (gc, gp) = gp.primitive()?;
    let ground = Dom::ZZ.gcd(&fc, &gc);
    let common: Monom = fm.iter().zip(&gm).map(|(a, b)| *a.min(b)).collect();
    let mut selected = None;
    for trial in 0..8 {
        let weights: Vec<_> = (0..n)
            .map(|i| {
                if i == 0 || trial == 0 {
                    return 1;
                }
                let mut value = (i as u64)
                    .wrapping_mul(0x9e3779b97f4a7c15)
                    .wrapping_add((trial as u64).wrapping_mul(0xbf58476d1ce4e5b9));
                value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
                value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
                1 + ((value ^ (value >> 31)) % 4) as usize
            })
            .collect();
        if let (Some(a), Some(b)) = (Input::shear(&fp, &weights), Input::shear(&gp, &weights)) {
            selected = Some((weights, a, b));
            break;
        }
    }
    let Some((weights, a, b)) = selected else {
        return Ok(None);
    };
    let leading: Monom = a
        .leading
        .0
        .iter()
        .zip(&b.leading.0)
        .enumerate()
        .map(|(i, (x, y))| if i == 0 { 0 } else { *x.min(y) })
        .collect();
    let scale = a.leading.1.gcd(&b.leading.1);
    let mut best = usize::MAX;
    let mut support: Vec<Monom> = vec![];
    let mut crt = Crt::new();
    for (trial, p) in Primes::new().take(MAX_PRIMES).enumerate() {
        let Some((degree, image)) = interpolate(&a, &b, &leading, &scale, p, trial) else {
            continue;
        };
        if degree > best {
            continue;
        }
        if degree < best {
            best = degree;
            support.clear();
            crt = Crt::new();
        }
        let candidate = if degree == 0 {
            SPoly::one(&f.ring)
        } else {
            let union: Vec<_> = support
                .iter()
                .cloned()
                .chain(image.keys().cloned())
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            if !support.is_empty() {
                let old: BTreeMap<_, _> = support.into_iter().zip(crt.values).collect();
                crt.values = union
                    .iter()
                    .map(|m| old.get(m).cloned().unwrap_or_else(BigInt::zero))
                    .collect();
            }
            support = union;
            crt.add_image(
                &support
                    .iter()
                    .map(|m| image.get(m).copied().unwrap_or(0))
                    .collect::<Vec<_>>(),
                p,
            );
            let candidate = SPoly::from_terms(
                &f.ring,
                support.iter().zip(&crt.values).filter_map(|(m, c)| {
                    let c = zmod::symmetric(c, &crt.modulus);
                    (!c.is_zero()).then(|| (m.clone(), Coef::Int(c)))
                }),
            );
            if candidate.is_zero() {
                continue;
            }
            let candidate = strip_monomial(&candidate).1.primitive()?.1;
            let Some(candidate) = unshear(&candidate, &weights) else {
                continue;
            };
            candidate
        };
        if width(&candidate, &weights) != degree {
            continue;
        }
        if (0..n).any(|i| {
            candidate
                .degree_in(i)
                .unwrap()
                .checked_add(common[i])
                .is_none_or(|degree| degree > f.degree_in(i).unwrap().min(g.degree_in(i).unwrap()))
        }) {
            continue;
        }
        let mut h = candidate.mul_ground(&ground);
        if h.lc().as_int().is_negative() {
            h = h.neg();
        }
        h = SPoly::from_terms(
            &f.ring,
            h.terms.iter().map(|(m, c)| {
                (
                    m.iter().zip(&common).map(|(a, b)| a + b).collect(),
                    c.clone(),
                )
            }),
        );
        if line_bound.is_some_and(|d| super::line_gcd::degree(&h) != Some(d)) {
            continue;
        }
        let Some(cff) = f.exact_div_bounded(&h)? else {
            continue;
        };
        let Some(cfg) = g.exact_div_bounded(&h)? else {
            continue;
        };
        // The image preserves both input degrees, so it bounds the true gcd
        // degree from above. Exact division gives the opposite bound. Any
        // remaining degree-zero factor would divide the monomial leading
        // coefficients; all such contents were explicitly removed/restored.
        return Ok(Some((h, cff, cfg)));
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
