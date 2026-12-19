//! The norm `res_a(g(a), h(a, X))` multimodularly: `g` and `h` scaled to
//! integer coefficients, the images of the resultant modulo 31-bit primes
//! by evaluating `X` on a grid (one variable at a time), Euclid's
//! algorithm in `GF(p)[a]` and Newton interpolation, then the Chinese
//! remainder theorem up to a Hadamard bound.
//!
//! With `n = deg g` and `m = deg_a h`, `res(g, h) = lc(g)**m * prod
//! h(a_i, X)`. That holds for every specialization of `X` and `p` with `p`
//! not dividing `lc(g)`, even where `h` drops degree in `a` (to `m'`):
//! then `res(g, h) = lc(g)**(m - m') * res(g, h(X = t))`. So no prime other
//! than those of `lc(g)`, and no point, is unlucky.
//!
//! The bound: a coefficient of `det S(X)` is at most `max |det S(z)|`
//! over the unit polycircle, and Hadamard's inequality bounds that by
//! `prod_i (sum_j |S_ij|_1**2)**(1/2)`: rows of `g`, `(sum_j g_j**2)`;
//! rows of `h`, `(sum_j |h_j|_1**2)` with `h_j` the coefficient of `a**j`.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};

use crate::densebasic::{Dmp, dmp_from_dict, dmp_to_dict, dmp_zero};
use crate::domain::Coef;
use crate::euclidtools::modres::{interpolate, res_mod};
use crate::zmod::{self, Crt, Primes};

/// More dense coefficients per power of `a` than this, or grid points:
/// leave it to the PRS (only for very sparse, very high degree inputs).
const MAX_DENSE: usize = 1 << 24;

/// `h` with integer coefficients: per power of `a`, a dense array in `X`
/// (the first variable outermost).
struct Scaled {
    /// `h_j` for `j = 0..=m`.
    h: Vec<Vec<BigInt>>,
    /// `deg_{x_i} h` for each variable.
    hdeg: Vec<usize>,
    /// The degree bounds `n * deg_{x_i} h` of the norm.
    ndeg: Vec<usize>,
}

/// `res_a(modulus, sum_j parts[j]*a**j)` over `QQ`, or `None` when the
/// dense arrays would be too large.
pub(super) fn norm(parts: &[Dmp], u: usize, modulus: &[BigRational]) -> Option<Dmp> {
    let n = modulus.len() - 1;
    let k = u + 1;
    let terms: Vec<Vec<(Vec<usize>, BigRational)>> = parts
        .iter()
        .map(|p| {
            dmp_to_dict(p, u)
                .into_iter()
                .map(|(m, c)| match c {
                    Coef::Rat(r) => (m, r),
                    _ => unreachable!("a rational coefficient"),
                })
                .collect()
        })
        .collect();
    let Some(m) = terms.iter().rposition(|t| !t.is_empty()) else {
        return Some(dmp_zero(u));
    };
    let terms = &terms[..=m];

    // Integer g and h: res(E*g, D*h) = E**m * D**n * res(g, h).
    let e = modulus
        .iter()
        .fold(BigInt::one(), |acc, c| acc.lcm(c.denom()));
    let g: Vec<BigInt> = modulus
        .iter()
        .map(|c| c.numer() * (&e / c.denom()))
        .collect();
    let d = terms
        .iter()
        .flatten()
        .fold(BigInt::one(), |acc, (_, c)| acc.lcm(c.denom()));
    let mut hdeg = vec![0usize; k];
    for (mon, _) in terms.iter().flatten() {
        for (hd, &mi) in hdeg.iter_mut().zip(mon) {
            *hd = (*hd).max(mi);
        }
    }
    let hsize = dense_size(&hdeg)?;
    let ndeg: Vec<usize> = hdeg.iter().map(|&x| n * x).collect();
    dense_size(&ndeg)?;
    let hstrides = strides(&hdeg);
    let h: Vec<Vec<BigInt>> = terms
        .iter()
        .map(|t| {
            let mut dense = vec![BigInt::zero(); hsize];
            for (mon, c) in t {
                let idx: usize = mon.iter().zip(&hstrides).map(|(a, b)| a * b).sum();
                dense[idx] = c.numer() * (&d / c.denom());
            }
            dense
        })
        .collect();
    let scaled = Scaled { h, hdeg, ndeg };

    let crt = reconstruct(&g, &scaled, &bound_squared(&g, &scaled.h, m))?;

    let scale = e.pow(m as u32) * d.pow(n as u32);
    let nstrides = strides(&scaled.ndeg);
    let mut out = vec![];
    for (idx, v) in crt.values.iter().enumerate() {
        let c = zmod::symmetric(v, &crt.modulus);
        if c.is_zero() {
            continue;
        }
        let mut rest = idx;
        let monom: Vec<usize> = nstrides
            .iter()
            .map(|s| {
                let x = rest / s;
                rest %= s;
                x
            })
            .collect();
        out.push((monom, Coef::Rat(BigRational::new(c, scale.clone()))));
    }
    Some(dmp_from_dict(&out, u, &crate::domain::Dom::QQ))
}

/// The number of entries of a dense array with these degrees.
fn dense_size(deg: &[usize]) -> Option<usize> {
    let size = deg
        .iter()
        .try_fold(1usize, |acc, &x| acc.checked_mul(x.checked_add(1)?))?;
    (size <= MAX_DENSE).then_some(size)
}

/// Row-major strides, the first variable outermost.
fn strides(deg: &[usize]) -> Vec<usize> {
    let mut s = vec![1; deg.len()];
    for i in (0..deg.len().saturating_sub(1)).rev() {
        s[i] = s[i + 1] * (deg[i + 1] + 1);
    }
    s
}

/// The square of the Hadamard bound on the coefficients of `res(g, h)`.
fn bound_squared(g: &[BigInt], h: &[Vec<BigInt>], m: usize) -> BigInt {
    let n = g.len() - 1;
    let grow: BigInt = g.iter().map(|c| c * c).sum();
    let hrow: BigInt = h
        .iter()
        .map(|hj| {
            let l1: BigInt = hj.iter().map(|c| c.abs()).sum();
            &l1 * &l1
        })
        .sum();
    grow.pow(m as u32) * hrow.pow(n as u32)
}

fn reconstruct(g: &[BigInt], h: &Scaled, b2: &BigInt) -> Option<Crt> {
    if bela_par::threads() > 1
        && !bela_par::in_worker()
        && let Some(crt) = par::reconstruct(g, h, b2)
    {
        return crt;
    }
    let mut crt = Crt::new();
    let mut primes = Primes::new();
    while &crt.modulus * &crt.modulus <= 4 * b2 {
        let p = primes.next()?;
        let gp: Vec<u64> = g.iter().map(|c| zmod::residue(c, p)).collect();
        if gp[0] == 0 {
            continue;
        }
        let hp = residues(h, p);
        let image = Image { g: &gp, h, p };
        crt.add_image(&image.at(&hp, 0), p);
    }
    Some(crt)
}

/// `h_j mod p` for each `j`.
fn residues(h: &Scaled, p: u64) -> Vec<Vec<u64>> {
    h.h.iter()
        .map(|hj| hj.iter().map(|c| zmod::residue(c, p)).collect())
        .collect()
}

/// The images of the norm modulo one prime.
struct Image<'a> {
    g: &'a [u64],
    h: &'a Scaled,
    p: u64,
}

impl Image<'_> {
    /// The norm of `hs` (`h_j` dense in the variables `l..`) as a dense
    /// array in those variables, of degrees `ndeg[l..]`.
    fn at(&self, hs: &[Vec<u64>], l: usize) -> Vec<u64> {
        if l == self.h.hdeg.len() {
            return vec![self.leaf(hs)];
        }
        let nd = self.h.ndeg[l];
        let xs: Vec<u64> = (0..=nd as u64).collect();
        let mut sub = self.scratch(hs, l);
        let values: Vec<Vec<u64>> = xs.iter().map(|&t| self.point(hs, l, t, &mut sub)).collect();
        let inner_n = values[0].len();
        let mut out = vec![0u64; (nd + 1) * inner_n];
        let mut ys = vec![0u64; nd + 1];
        for r in 0..inner_n {
            if let Some(c) = self.row(&values, r, &xs, &mut ys) {
                for (e, c) in c.into_iter().enumerate() {
                    out[e * inner_n + r] = c;
                }
            }
        }
        out
    }

    /// Scratch space for [`Image::point`] at level `l`.
    fn scratch(&self, hs: &[Vec<u64>], l: usize) -> Vec<Vec<u64>> {
        let inner_h = hs[0].len() / (self.h.hdeg[l] + 1);
        vec![vec![0u64; inner_h]; hs.len()]
    }

    /// The norm of `hs` at `x_l = t`, dense in the variables `l + 1..`.
    fn point(&self, hs: &[Vec<u64>], l: usize, t: u64, sub: &mut [Vec<u64>]) -> Vec<u64> {
        let p = self.p;
        let hd = self.h.hdeg[l];
        let inner_h = hs[0].len() / (hd + 1);
        for (s, hj) in sub.iter_mut().zip(hs) {
            // Horner in x_l over the slices of h_j.
            s.copy_from_slice(&hj[hd * inner_h..]);
            for e in (0..hd).rev() {
                let slice = &hj[e * inner_h..(e + 1) * inner_h];
                for (si, &c) in s.iter_mut().zip(slice) {
                    *si = zmod::add(zmod::mul(*si, t, p), c, p);
                }
            }
        }
        self.at(sub, l + 1)
    }

    /// The coefficients in `x_l` of entry `r` of the values at the points
    /// `xs`, or `None` when they are all zero.
    fn row(&self, values: &[Vec<u64>], r: usize, xs: &[u64], ys: &mut [u64]) -> Option<Vec<u64>> {
        for (y, v) in ys.iter_mut().zip(values) {
            *y = v[r];
        }
        if ys.iter().all(|&y| y == 0) {
            return None;
        }
        Some(interpolate(xs, ys, self.p))
    }

    /// `res(g, h)` with `h = sum_j hs[j][0]*a**j` (formal degree `m`).
    fn leaf(&self, hs: &[Vec<u64>]) -> u64 {
        let p = self.p;
        let m = hs.len() - 1;
        let Some(top) = hs.iter().rposition(|v| v[0] != 0) else {
            return 0;
        };
        let b: Vec<u64> = hs[..=top].iter().rev().map(|v| v[0]).collect();
        let r = res_mod(self.g.to_vec(), b, p);
        zmod::mul(zmod::pow(self.g[0], (m - top) as u64, p), r, p)
    }
}

/// [`reconstruct`] on the pool (design §6.2): the primes are chosen
/// serially exactly as the serial loop chooses them (they depend only on
/// `lc(g)` and the bound), the `(prime, point)` grid of the first variable
/// is evaluated in parallel (each unit a run of points, each point a full
/// recursive evaluation), the interpolation in the first variable runs per
/// `(prime, entry)`, and the Chinese remaindering is done in prime order.
/// Every image is the serial loop's, so the result is identical.
mod par {
    use super::*;

    /// Below about this many word operations (about 1 ms) the serial loop
    /// is faster than dispatching.
    const MIN_OPS: usize = 150_000;

    /// The primes [`super::reconstruct`] uses, in its order, or `None`
    /// when they run out (as the serial loop's `?`).
    fn primes_for(g: &[BigInt], b2: &BigInt) -> Option<Vec<u64>> {
        let mut out = vec![];
        let mut modulus = BigInt::one();
        let mut primes = Primes::new();
        while &modulus * &modulus <= 4 * b2 {
            let p = primes.next()?;
            if zmod::residue(&g[0], p) == 0 {
                continue;
            }
            modulus *= p;
            out.push(p);
        }
        Some(out)
    }

    /// An estimate of the serial loop's word operations with this many
    /// primes: per grid leaf a resultant (`n*(m+1)`) and its share of
    /// the interpolations, and per prime the Horner evaluations of the
    /// first variable.
    fn ops(g: &[BigInt], h: &Scaled, primes: usize) -> usize {
        let n = g.len() - 1;
        let m1 = h.h.len();
        let leaves: usize = h.ndeg.iter().map(|d| d + 1).product();
        let interp: usize = h.ndeg.iter().map(|d| d + 1).sum();
        let hsize = h.h[0].len();
        primes.saturating_mul(
            leaves
                .saturating_mul(n * m1 + interp)
                .saturating_add((h.ndeg[0] + 1).saturating_mul(m1 * hsize)),
        )
    }

    /// Split `0..len` into about `parts` runs.
    fn runs(len: usize, parts: usize) -> Vec<(usize, usize)> {
        let parts = parts.clamp(1, len.max(1));
        let size = len.div_ceil(parts);
        (0..len)
            .step_by(size.max(1))
            .map(|a| (a, (a + size).min(len)))
            .collect()
    }

    /// `Some(serial result)`, or `None` when the input is too small for
    /// the pool.
    pub(super) fn reconstruct(g: &[BigInt], h: &Scaled, b2: &BigInt) -> Option<Option<Crt>> {
        let Some(primes) = primes_for(g, b2) else {
            return Some(None);
        };
        if primes.is_empty() || ops(g, h, primes.len()) < MIN_OPS {
            return None;
        }
        let w = bela_par::threads();
        let per_prime = (4 * w).div_ceil(primes.len());
        let images: Vec<(Vec<u64>, Vec<Vec<u64>>)> = bela_par::map_plain(&primes, 2, |&p| {
            (
                g.iter().map(|c| zmod::residue(c, p)).collect(),
                residues(h, p),
            )
        });
        let image = |i: usize| Image {
            g: &images[i].0,
            h,
            p: primes[i],
        };
        // The grid: (prime, run of points of x_0).
        let nd = h.ndeg[0];
        let xs: Vec<u64> = (0..=nd as u64).collect();
        let units: Vec<(usize, usize, usize)> = (0..primes.len())
            .flat_map(|i| {
                runs(nd + 1, per_prime)
                    .into_iter()
                    .map(move |(a, b)| (i, a, b))
            })
            .collect();
        let values: Vec<Vec<Vec<u64>>> = bela_par::map_plain(&units, 2, |&(i, a, b)| {
            let img = image(i);
            let hs = &images[i].1;
            let mut sub = img.scratch(hs, 0);
            xs[a..b]
                .iter()
                .map(|&t| img.point(hs, 0, t, &mut sub))
                .collect()
        });
        let mut grid: Vec<Vec<Vec<u64>>> = vec![Vec::with_capacity(nd + 1); primes.len()];
        for (&(i, _, _), v) in units.iter().zip(values) {
            grid[i].extend(v);
        }
        // The interpolation in x_0: (prime, run of entries).
        let inner_n = grid[0][0].len();
        let units: Vec<(usize, usize, usize)> = (0..primes.len())
            .flat_map(|i| {
                runs(inner_n, per_prime)
                    .into_iter()
                    .map(move |(a, b)| (i, a, b))
            })
            .collect();
        let rows: Vec<Vec<Option<Vec<u64>>>> = bela_par::map_plain(&units, 2, |&(i, a, b)| {
            let img = image(i);
            let mut ys = vec![0u64; nd + 1];
            (a..b).map(|r| img.row(&grid[i], r, &xs, &mut ys)).collect()
        });
        let mut outs = vec![vec![0u64; (nd + 1) * inner_n]; primes.len()];
        for (&(i, a, _), rs) in units.iter().zip(rows) {
            for (r, c) in (a..).zip(rs) {
                for (e, c) in c.into_iter().flatten().enumerate() {
                    outs[i][e * inner_n + r] = c;
                }
            }
        }
        let mut crt = Crt::new();
        for (out, &p) in outs.iter().zip(&primes) {
            crt.add_image(out, p);
        }
        Some(Some(crt))
    }
}

// The phase-2 benchmark (docs/design/parallelism.md §13).
#[cfg(all(test, unix))]
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../bench/phase2/norm.rs"
));
