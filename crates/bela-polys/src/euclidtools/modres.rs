//! Multimodular resultants of univariate polynomials over `ZZ`, `ZZ[u]` or
//! `QQ[u]`: images modulo word-size primes by evaluation at points of
//! `GF(p)`, Euclid's algorithm and interpolation, combined by the Chinese
//! remainder theorem up to a diagonally scaled Hadamard bound.
//!
//! The resultant is the Sylvester determinant whichever way it is
//! computed, so this gives what `dup_prs_resultant` gives, without the
//! subresultant PRS's exact divisions of growing polynomials in `u`
//! (`log_to_real` takes resultants of degree-`2n` polynomials in two
//! variables).

use std::sync::Arc;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, ToPrimitive as _, Zero as _};

use crate::domain::{Coef, Dom};
use crate::rings::{PolyRing, SPoly};
use crate::zmod::{self, Crt, Primes};

/// Below this `deg f + deg g` the PRS is cheap enough.
const MIN_DEGREE_SUM: usize = 8;

/// A coefficient as a dense polynomial in `u`, lowest degree first.
type UPoly = Vec<BigInt>;

/// The ring `K[u]` (one symbol, `K` = `ZZ` or `QQ`) of a domain.
fn univariate_ring(k: &Dom) -> Option<&Arc<PolyRing>> {
    match k {
        Dom::Poly(r) if r.symbols.len() == 1 && matches!(r.dom, Dom::ZZ | Dom::QQ) => Some(r),
        _ => None,
    }
}

/// `f` (highest degree first) with integer coefficients in `u`, and the
/// positive denominator cleared.
fn to_dense(f: &[Coef]) -> Option<(Vec<UPoly>, BigInt)> {
    let mut den = BigInt::one();
    for c in f {
        let Coef::Poly(p) = c else { return None };
        for c in p.terms.as_map().values() {
            match c {
                Coef::Int(_) => {}
                Coef::Rat(q) => den = den.lcm(q.denom()),
                _ => return None,
            }
        }
    }
    let mut out = Vec::with_capacity(f.len());
    for c in f {
        let Coef::Poly(p) = c else { return None };
        let deg = p.terms.as_map().keys().map(|m| m[0]).max().unwrap_or(0);
        let mut v = vec![BigInt::zero(); deg + 1];
        for (m, c) in p.terms.as_map() {
            v[m[0]] = match c {
                Coef::Int(n) => n * &den,
                Coef::Rat(q) => q.numer() * (&den / q.denom()),
                _ => return None,
            };
        }
        while v.len() > 1 && v.last().is_some_and(|x| x.is_zero()) {
            v.pop();
        }
        out.push(v);
    }
    Some((out, den))
}

fn l1(p: &UPoly) -> BigInt {
    p.iter().map(|c| c.abs()).sum()
}

/// A squared coefficient bound for res_v(f, g). Let A_ij be the l1 norm
/// in u of entry ij of the Sylvester matrix S(u). For any positive column
/// weights w_j, Hadamard and Cauchy's coefficient inequality give
///
/// ```text
/// |[u^k] det S|^2 <= product_i(sum_j A_ij^2 w_j^2) / product_j w_j^2.
/// ```
///
/// Choose dyadic weights by approximate matrix equilibration, but evaluate
/// this bound with integers and round UP. Floating point only selects the
/// weights; it cannot affect certification. Keep the unscaled bound too.
fn resultant_bound_squared(f: &[UPoly], g: &[UPoly]) -> BigInt {
    let (n, m) = (f.len() - 1, g.len() - 1);
    let size = n + m;
    let squares = |p: &[UPoly]| p.iter().map(|c| l1(c).pow(2)).collect::<Vec<_>>();
    let (ff, gg) = (squares(f), squares(g));
    let mut best =
        ff.iter().sum::<BigInt>().pow(m as u32) * gg.iter().sum::<BigInt>().pow(n as u32);
    // Do not allocate a quadratic matrix for very high degrees, or spend
    // time optimizing a bound which already needs only one word-size prime.
    if size > 64 || best.bits() <= 59 {
        return best;
    }
    let mut a = vec![vec![BigInt::zero(); size]; size];
    for (start, count, squares) in [(0, m, &ff), (m, n, &gg)] {
        for shift in 0..count {
            a[start + shift][shift..shift + squares.len()].clone_from_slice(squares);
        }
    }
    if a.iter().any(|row| row.iter().all(|v| v.is_zero()))
        || (0..size).any(|j| a.iter().all(|row| row[j].is_zero()))
    {
        return BigInt::zero();
    }
    let at = |exponents: &[usize]| {
        let h: BigInt = a
            .iter()
            .map(|row| {
                row.iter()
                    .zip(exponents)
                    .map(|(v, e)| v << (2 * e))
                    .sum::<BigInt>()
            })
            .product();
        let shift = 2 * exponents.iter().sum::<usize>();
        // ceil(h / 2^shift), without constructing the denominator.
        let q = &h >> shift;
        if (&q << shift) == h { q } else { q + 1 }
    };
    // Work in log2 space: arbitrary-height coefficients must not overflow
    // f64, and sparse columns must not underflow during normalization.
    let logs: Vec<Vec<f64>> = a
        .iter()
        .map(|row| {
            row.iter()
                .map(|v| {
                    if v.is_zero() {
                        f64::NEG_INFINITY
                    } else {
                        let shift = v.bits().saturating_sub(53) as usize;
                        (v >> shift).to_f64().unwrap().log2() + shift as f64
                    }
                })
                .collect()
        })
        .collect();
    let logsum = |xs: &[f64]| {
        let top = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if top.is_finite() {
            top + xs.iter().map(|v| (v - top).exp2()).sum::<f64>().log2()
        } else {
            top
        }
    };
    let mut weights = vec![0.0; size];
    for step in 0..32 {
        let row_logs: Vec<_> = logs
            .iter()
            .map(|row| {
                logsum(
                    &row.iter()
                        .zip(&weights)
                        .map(|(a, w)| a + 2.0 * w)
                        .collect::<Vec<_>>(),
                )
            })
            .collect();
        if row_logs.iter().any(|v| !v.is_finite()) {
            return best;
        }
        for j in 0..size {
            let mass = logsum(
                &(0..size)
                    .map(|i| logs[i][j] + 2.0 * weights[j] - row_logs[i])
                    .collect::<Vec<_>>(),
            );
            if !mass.is_finite() {
                return best;
            }
            weights[j] -= mass / 2.0;
        }
        // A common shift cancels in the bound. Limit the search, not the
        // arithmetic proof, to avoid enormous trial integers.
        let mean = weights.iter().sum::<f64>() / size as f64;
        for w in &mut weights {
            *w = (*w - mean).clamp(-64.0, 64.0);
        }
        if step == 7 || step == 31 {
            let rounded: Vec<_> = weights.iter().map(|w| w.round() as i64).collect();
            let low = *rounded.iter().min().unwrap();
            let exponents: Vec<_> = rounded.iter().map(|w| (w - low) as usize).collect();
            best = best.min(at(&exponents));
        }
    }
    best
}

fn deg_u(f: &[UPoly]) -> usize {
    f.iter()
        .map(|c| {
            if c.iter().all(|x| x.is_zero()) {
                0
            } else {
                c.len() - 1
            }
        })
        .max()
        .unwrap_or(0)
}

/// A degree bound in u from the Sylvester determinant. Every determinant
/// monomial has total v-degree n*m in its selected input coefficients.
/// If T_f and T_g are the total degrees, its u-degree is consequently at
/// most m*T_f + n*T_g - n*m. Take the better of this and the rectangular
/// bidegree bound. This also accounts for zero coefficients.
fn resultant_degree(f: &[UPoly], g: &[UPoly]) -> usize {
    let (n, m) = (f.len() - 1, g.len() - 1);
    let total_degree = |p: &[UPoly]| {
        p.iter()
            .enumerate()
            .filter(|(_, c)| c.iter().any(|x| !x.is_zero()))
            .map(|(i, c)| p.len() - 1 - i + c.len() - 1)
            .max()
            .unwrap_or(0)
    };
    (n * deg_u(g) + m * deg_u(f)).min(m * total_degree(f) + n * total_degree(g) - n * m)
}

/// `res(a, b)` over `GF(p)`, coefficients highest degree first, with
/// `deg a = n` and `deg b = m` (nonzero leading coefficients).
pub fn res_mod(mut a: Vec<u64>, mut b: Vec<u64>, p: u64) -> u64 {
    let mut acc = 1u64;
    loop {
        let (n, m) = (a.len() - 1, b.len() - 1);
        if m == 0 {
            return zmod::mul(acc, zmod::pow(b[0], n as u64, p), p);
        }
        // r = a mod b, in place.
        let lb_inv = zmod::inv(b[0], p);
        let mut r = a;
        for i in 0..=(n.saturating_sub(m)) {
            if n < m {
                break;
            }
            let c = zmod::mul(r[i], lb_inv, p);
            if c != 0 {
                for j in 0..=m {
                    r[i + j] = zmod::sub(r[i + j], zmod::mul(c, b[j], p), p);
                }
            }
        }
        let start = if n >= m { n - m + 1 } else { 0 };
        let mut r: Vec<u64> = r[start..].to_vec();
        let lead = r.iter().position(|&x| x != 0);
        let Some(lead) = lead else { return 0 };
        r.drain(..lead);
        let dr = r.len() - 1;
        // res(a, b) = (-1)**(n*m) * lc(b)**(n - deg r) * res(b, r)
        acc = zmod::mul(acc, zmod::pow(b[0], (n - dr) as u64, p), p);
        if (n * m) % 2 == 1 {
            acc = zmod::sub(0, acc, p);
        }
        a = b;
        b = r;
    }
}

fn eval_mod(c: &[u64], x: u64, p: u64) -> u64 {
    // lowest degree first
    c.iter()
        .rev()
        .fold(0, |acc, &ci| zmod::add(zmod::mul(acc, x, p), ci, p))
}

/// The coefficients (lowest degree first) of the polynomial of degree at
/// most `xs.len() - 1` through the points, over `GF(p)` (Newton form).
pub fn interpolate(xs: &[u64], ys: &[u64], p: u64) -> Vec<u64> {
    interpolate_while(xs, ys, p, || true).expect("nothing stops it")
}

/// [`interpolate`], or `None` once `go_on` is false. It is asked before each
/// of the `2*xs.len()` passes over the points.
pub(super) fn interpolate_while(
    xs: &[u64],
    ys: &[u64],
    p: u64,
    mut go_on: impl FnMut() -> bool,
) -> Option<Vec<u64>> {
    let n = xs.len();
    // The points ascend, so the differences are at most the last one:
    // their inverses by `inv(i) = -(p / i) * inv(p mod i)`.
    let top = (xs[n - 1] - xs[0]) as usize;
    let mut invs = vec![0u64; top + 1];
    if top >= 1 {
        invs[1] = 1;
    }
    for i in 2..=top {
        let q = p / i as u64;
        invs[i] = zmod::sub(0, zmod::mul(q, invs[(p % i as u64) as usize], p), p);
    }
    let mut d = ys.to_vec();
    for j in 1..n {
        if !go_on() {
            return None;
        }
        for i in (j..n).rev() {
            let num = zmod::sub(d[i], d[i - 1], p);
            d[i] = zmod::mul(num, invs[(xs[i] - xs[i - j]) as usize], p);
        }
    }
    // Horner on the Newton form.
    let mut c = vec![0u64; n];
    for i in (0..n).rev() {
        if !go_on() {
            return None;
        }
        // c = c*(x - xs[i]) + d[i]
        let xi = xs[i];
        let mut prev = 0u64;
        for ck in c.iter_mut() {
            let old = *ck;
            *ck = zmod::sub(prev, zmod::mul(old, xi, p), p);
            prev = old;
        }
        c[0] = zmod::add(c[0], d[i], p);
    }
    Some(c)
}

/// Scalar resultant over ZZ, via exact images and a certified CRT bound.
/// Leave small, sparse and high-height cases to the PRS: repeated dense
/// field divisions are well suited to moderately sized dense inputs.
pub(super) fn dup_zz_resultant(f: &[Coef], g: &[Coef], k: &Dom) -> Option<Coef> {
    if *k != Dom::ZZ || f.len().min(g.len()) < 16 || f.len().max(g.len()) > 513 {
        return None;
    }
    fn coefficients(f: &[Coef]) -> Option<(Vec<&BigInt>, BigInt)> {
        let mut normsquared = BigInt::zero();
        let mut nonzero = 0;
        let mut values = Vec::with_capacity(f.len());
        for c in f {
            let Coef::Int(c) = c else { return None };
            if !c.is_zero() {
                nonzero += 1;
                normsquared += c * c;
            }
            values.push(c);
        }
        if values[0].is_zero() || nonzero * 4 < f.len() {
            return None;
        }
        Some((values, normsquared))
    }
    let (f, f2) = coefficients(f)?;
    let (g, g2) = coefficients(g)?;
    let (n, m) = (f.len() - 1, g.len() - 1);
    if m as u64 * f2.bits() + n as u64 * g2.bits() > 131_072 {
        return None;
    }
    // Hadamard: the Sylvester determinant has m rows with norm ||f||
    // and n with norm ||g||. The resultant is integral, so floor the
    // square root and recover the signed representative once M > 2H.
    let twice_bound = (f2.pow(m as u32) * g2.pow(n as u32)).sqrt() << 1usize;
    let mut crt = Crt::new();
    for p in Primes::new() {
        // Preserve the true degrees before applying the Euclidean sign
        // and leading-coefficient factors. A zero image alone proves nothing.
        if zmod::residue(f[0], p) == 0 || zmod::residue(g[0], p) == 0 {
            continue;
        }
        let fp = f.iter().map(|x| zmod::residue(x, p)).collect();
        let gp = g.iter().map(|x| zmod::residue(x, p)).collect();
        crt.add_image(&[res_mod(fp, gp, p)], p);
        if crt.modulus > twice_bound {
            return Some(Coef::Int(zmod::symmetric(&crt.values[0], &crt.modulus)));
        }
    }
    None
}

/// `dup_resultant(f, g, K[u])` for `K` = `ZZ` or `QQ`, multimodularly, or
/// `None` when it doesn't apply (other domains, small degrees).
pub(super) fn dup_resultant_univariate_ground(f: &[Coef], g: &[Coef], k: &Dom) -> Option<Coef> {
    let ring = univariate_ring(k)?;
    // Keep degree ordering for the reconstruction, but undo its determinant sign.
    let flip = super::resultant_swap_sign(f.len() as i64 - 1, g.len() as i64 - 1);
    let (f, g) = if f.len() < g.len() { (g, f) } else { (f, g) };
    let (n, m) = (f.len().checked_sub(1)?, g.len().checked_sub(1)?);
    if n == 0 || m == 0 || n + m < MIN_DEGREE_SUM {
        return None;
    }
    let (fz, cf) = to_dense(f)?;
    let (gz, cg) = to_dense(g)?;
    let d = resultant_degree(&fz, &gz);
    let h2 = resultant_bound_squared(&fz, &gz);
    let crt = reconstruct(&fz, &gz, d, &h2)?;
    // res(cf*f, cg*g) = cf**m * cg**n * res(f, g)
    let scale = cf.pow(m as u32) * cg.pow(n as u32);
    let mut terms = vec![];
    for (e, v) in crt.values.iter().enumerate() {
        let c = zmod::symmetric(v, &crt.modulus);
        let c = if flip { -c } else { c };
        if c.is_zero() {
            continue;
        }
        let c = match ring.dom {
            Dom::ZZ => Coef::Int(c),
            _ => Coef::Rat(BigRational::new(c, scale.clone())),
        };
        terms.push((vec![e], c));
    }
    Some(Coef::Poly(Arc::new(SPoly::from_terms(ring, terms))))
}

fn reconstruct(fz: &[UPoly], gz: &[UPoly], d: usize, h2: &BigInt) -> Option<Crt> {
    if bela_par::threads() > 1
        && !bela_par::in_worker()
        && let Some(crt) = par::reconstruct(fz, gz, d, h2)
    {
        return crt;
    }
    let mut crt = Crt::new();
    let mut primes = Primes::new();
    while &crt.modulus * &crt.modulus <= 4 * h2 {
        let p = primes.next()?;
        let fp: Vec<Vec<u64>> = fz
            .iter()
            .map(|c| c.iter().map(|x| zmod::residue(x, p)).collect())
            .collect();
        let gp: Vec<Vec<u64>> = gz
            .iter()
            .map(|c| c.iter().map(|x| zmod::residue(x, p)).collect())
            .collect();
        if fp[0].iter().all(|&x| x == 0) || gp[0].iter().all(|&x| x == 0) {
            continue;
        }
        let (mut xs, mut ys) = (Vec::with_capacity(d + 1), Vec::with_capacity(d + 1));
        let mut x = 0u64;
        while xs.len() <= d {
            if x >= p {
                return None;
            }
            let fa: Vec<u64> = fp.iter().map(|c| eval_mod(c, x, p)).collect();
            let ga: Vec<u64> = gp.iter().map(|c| eval_mod(c, x, p)).collect();
            if fa[0] != 0 && ga[0] != 0 {
                xs.push(x);
                ys.push(res_mod(fa, ga, p));
            }
            x += 1;
        }
        crt.add_image(&interpolate(&xs, &ys, p), p);
    }
    Some(crt)
}

/// `f mod p`, coefficient by coefficient.
fn residues(f: &[UPoly], p: u64) -> Vec<Vec<u64>> {
    f.iter()
        .map(|c| c.iter().map(|x| zmod::residue(x, p)).collect())
        .collect()
}

/// [`reconstruct`] on the pool (design §6.2). The primes and each prime's
/// points are chosen serially exactly as the serial loop chooses them
/// (they depend only on the leading coefficients), the resultants at the
/// `(prime, point)` grid are computed in parallel, in runs of points, then
/// each prime's interpolation, and the Chinese remaindering is done in
/// prime order: every image is the serial loop's.
mod par {
    use super::*;

    /// Below about this many word operations (about 1 ms) the serial loop
    /// is faster than dispatching.
    const MIN_OPS: usize = 150_000;

    /// A prime, its residues of `f` and `g`, and its points.
    struct Plan {
        p: u64,
        fp: Vec<Vec<u64>>,
        gp: Vec<Vec<u64>>,
        xs: Vec<u64>,
    }

    /// `Some(serial result)`, or `None` when the input is too small for
    /// the pool.
    pub(super) fn reconstruct(
        fz: &[UPoly],
        gz: &[UPoly],
        d: usize,
        h2: &BigInt,
    ) -> Option<Option<Crt>> {
        let (n, m) = (fz.len() - 1, gz.len() - 1);
        // Per point: two evaluations of `(n + m + 2)` coefficients of
        // degree `deg_u`, and Euclid in about `n*m` operations; per prime
        // an interpolation through `d + 1` points.
        let per_point = (n + m + 2) * (deg_u(fz).max(deg_u(gz)) + 1) + n * m + d;
        let per_prime = (d + 1).saturating_mul(per_point);
        if per_prime < 1000 {
            return None;
        }
        // The primes and points, as the serial loop chooses them.
        let mut plans: Vec<Plan> = vec![];
        let mut modulus = BigInt::one();
        let mut primes = Primes::new();
        while &modulus * &modulus <= 4 * h2 {
            let Some(p) = primes.next() else {
                return Some(None);
            };
            let fp = residues(fz, p);
            let gp = residues(gz, p);
            if fp[0].iter().all(|&x| x == 0) || gp[0].iter().all(|&x| x == 0) {
                continue;
            }
            let mut xs = Vec::with_capacity(d + 1);
            let mut x = 0u64;
            while xs.len() <= d {
                if x >= p {
                    return Some(None);
                }
                if eval_mod(&fp[0], x, p) != 0 && eval_mod(&gp[0], x, p) != 0 {
                    xs.push(x);
                }
                x += 1;
            }
            modulus *= p;
            plans.push(Plan { p, fp, gp, xs });
        }
        if plans.is_empty() || plans.len().saturating_mul(per_prime) < MIN_OPS {
            return None;
        }
        let w = bela_par::threads();
        let runs = (4 * w).div_ceil(plans.len()).clamp(1, d + 1);
        let size = (d + 1).div_ceil(runs);
        let units: Vec<(usize, usize, usize)> = (0..plans.len())
            .flat_map(|i| {
                (0..=d)
                    .step_by(size)
                    .map(move |a| (i, a, (a + size).min(d + 1)))
            })
            .collect();
        let values: Vec<Vec<u64>> = bela_par::map_plain(&units, 2, |&(i, a, b)| {
            let Plan { p, fp, gp, xs } = &plans[i];
            xs[a..b]
                .iter()
                .map(|&x| {
                    let fa: Vec<u64> = fp.iter().map(|c| eval_mod(c, x, *p)).collect();
                    let ga: Vec<u64> = gp.iter().map(|c| eval_mod(c, x, *p)).collect();
                    res_mod(fa, ga, *p)
                })
                .collect()
        });
        let mut ys: Vec<Vec<u64>> = vec![Vec::with_capacity(d + 1); plans.len()];
        for (&(i, _, _), v) in units.iter().zip(values) {
            ys[i].extend(v);
        }
        let idx: Vec<usize> = (0..plans.len()).collect();
        let images: Vec<Vec<u64>> =
            bela_par::map_plain(&idx, 2, |&i| interpolate(&plans[i].xs, &ys[i], plans[i].p));
        let mut crt = Crt::new();
        for (image, plan) in images.iter().zip(&plans) {
            crt.add_image(image, plan.p);
        }
        Some(Some(crt))
    }
}

#[cfg(test)]
mod tests;

// The phase-2 benchmark (docs/design/parallelism.md §13).
#[cfg(all(test, unix))]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bench/phase2/modres.rs"
));
