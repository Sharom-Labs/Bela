//! Sparse multivariate Hensel lifting over `ZZ` (Monagan and Tuncer's
//! MTSHL).
//!
//! Wang's lifting (`dmp_zz_wang_hensel_lifting`) recovers the variables
//! `x_2, ..., x_n` of the factors one at a time. In the `j`-th step it
//! expands the factors as Taylor series in `x_j - a_j` and finds the Taylor
//! coefficients by solving multivariate polynomial diophantine problems
//! (MDPs), recursively and with dense polynomials, which costs time
//! exponential in the number of variables when the evaluation point is
//! nonzero and the factors are sparse.
//!
//! This keeps Wang's outer structure (the same evaluation point, the same
//! leading coefficient correction and the same Taylor expansion) and solves
//! the MDPs by sparse interpolation instead (see [`mdp`]): first with the
//! support of the previous Taylor coefficient as the form (the strong SHL
//! assumption, Algorithm 5 of Monagan and Tuncer, J. Symbolic Comput. 99
//! (2020) 189-230), then with the support of the factors (the weak
//! assumption, Kaltofen 1985), then Zippel's interpolation with a form from
//! one random image (MDSolver), and Wang's dense solver as the last resort.
//!
//! Every candidate solution is checked at a random point, each step checks
//! the lifted factorization at a random point, and the final factors are
//! multiplied out over the integers and compared with `f`. Randomness
//! affects only the running time: the factors returned are the unique
//! factors Wang's lifting computes. Port of the reference implementation
//! `sympy/polys/sparsehensel.py` (branch `perf/sparse-hensel-lifting` of
//! the owner's SymPy clone).

#[cfg(test)]
use std::cell::Cell;

use num_bigint::BigInt;

use crate::densebasic::{Dmp, dmp_degree_list, dmp_from_dict, dmp_to_dict};
use crate::domain::{Coef, Dom, PResult, PolyError};

mod field;
mod mdp;
mod poly;
#[cfg(test)]
mod tests;
mod uni;

use field::{BigPrime, Field, M61, Mersenne61, Rng};
use mdp::MdpSolver;
use poly::{Ctx, Map, Mono, Sp};

/// How many times a solver redraws its random evaluation points before it
/// gives up and lets the caller fall back to a more robust method.
const RETRIES: usize = 3;

/// The seed of the private generator; the choices affect only running time.
const SEED: u64 = 0x6d74_7368_6c5f_7365;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fail {
    /// A random choice was unlucky (an evaluation made two univariate
    /// images share a factor, or two monomials evaluate to the same value).
    Unlucky,
    /// The assumed support (form) of a solution was wrong.
    Form,
    /// The diophantine problem has no polynomial solution within the degree
    /// bounds, so the univariate images were extraneous.
    NoSolution,
}

/// Which solvers ran, for tests.
#[cfg(test)]
#[derive(Debug, Default, Clone, Copy)]
struct Stats {
    sparse: usize,
    mdsolver: usize,
    dense: usize,
    fallback: usize,
}

#[cfg(test)]
thread_local! {
    static STATS: Cell<Stats> = Cell::new(Stats::default());
}

#[cfg(test)]
fn bump(f: impl FnOnce(&mut Stats)) {
    STATS.with(|s| {
        let mut v = s.get();
        f(&mut v);
        s.set(v);
    });
}

/// Count a solver's success (tests only).
macro_rules! count {
    ($field:ident) => {{
        #[cfg(test)]
        $crate::factortools::mtshl::bump(|s| s.$field += 1);
    }};
}
use count;

pub use bela_polys_support::hensel::{
    HenselLifting, hensel_lifting, hensel_lifting_override, set_hensel_lifting,
};

/// Sparse parallel Hensel lifting (MTSHL). Takes the same arguments as
/// `dmp_zz_wang_hensel_lifting` and returns the same factors: `f` in
/// `Z[x_0, ..., x_u]`, its univariate factors `hs` at `x_i = a_{i-1}`, the
/// leading coefficients `lcs` of the true factors (polynomials in
/// `x_1, ..., x_u`) and Wang's prime `p`. `ExtraneousFactors` when `hs`
/// don't lift to factors of `f`.
pub fn dmp_zz_sparse_hensel_lifting(
    f: &Dmp,
    hs: &[Vec<Coef>],
    lcs: &[Dmp],
    a: &[Coef],
    p: &BigInt,
    u: usize,
) -> PResult<Vec<Dmp>> {
    let result = if *p > BigInt::from(M61) {
        lift(BigPrime::new(p.clone()), f, hs, lcs, a, u, SEED)
    } else {
        lift(Mersenne61, f, hs, lcs, a, u, SEED)
    };
    match result {
        Some(r) => r,
        // The univariate factors are not coprime modulo P (P divides their
        // resultant), which is very unlikely, or the monomials don't fit
        // the packing: use Wang's lifting.
        None => {
            count!(fallback);
            super::dmp_zz_wang_hensel_lifting(f, hs, lcs, a, p, u)
        }
    }
}

/// `None` asks the caller to fall back to Wang's lifting.
fn lift<F: Field>(
    k: F,
    f: &Dmp,
    hs: &[Vec<Coef>],
    lcs: &[Dmp],
    a: &[Coef],
    u: usize,
    seed: u64,
) -> Option<PResult<Vec<Dmp>>> {
    let degs: Vec<usize> = dmp_degree_list(f, u)
        .iter()
        .map(|&d| d.max(0) as usize)
        .collect();
    let r = hs.len();
    let maxdeg = degs.iter().copied().max().unwrap_or(0);
    // Every polynomial formed is a product of at most r factors, each of
    // degree at most maxdeg + 1 in every variable.
    let need = ((r + 2) * (maxdeg + 2)) as u64;
    let bits = 64 - need.leading_zeros() + 1;
    if bits as usize * (u + 1) > Mono::BITS as usize {
        return None;
    }
    let ctx = Ctx {
        k,
        nvars: u + 1,
        bits,
        mask: (1 << bits) - 1,
        bounds: degs,
        rng: Rng::new(seed),
    };
    let kf = &ctx.k;

    let fd: Map<Mono, BigInt> = dmp_to_dict(f, u)
        .into_iter()
        .map(|(e, c)| (ctx.pack(&e), c.as_int().clone()))
        .collect();
    let aa: Vec<F::E> = a.iter().map(|x| kf.elem(x.as_int())).collect();

    // images of f and of the leading coefficients with x_{j+1}, ... evaluated
    let reduce = |d: &Map<Mono, BigInt>| -> Sp<F::E> {
        d.iter()
            .map(|(&m, c)| (m, kf.elem(c)))
            .filter(|(_, c)| !kf.is_zero(c))
            .collect()
    };
    let images = |top: Sp<F::E>| -> Vec<Sp<F::E>> {
        // images[j] for j = 1 ..= u; images[0] is unused
        let mut s = vec![top];
        for j in (2..=u).rev() {
            let next = ctx.eval_var(&s[0], j, &aa[j - 1]);
            s.insert(0, next);
        }
        s.insert(0, Sp::default());
        s
    };
    let s = images(reduce(&fd));
    let lcd: Vec<Vec<Sp<F::E>>> = lcs
        .iter()
        .map(|lc| {
            let d: Map<Mono, BigInt> = dmp_to_dict(lc, u - 1)
                .into_iter()
                .map(|(e, c)| {
                    let mut ex = vec![0];
                    ex.extend(e);
                    (ctx.pack(&ex), c.as_int().clone())
                })
                .collect();
            images(reduce(&d))
        })
        .collect();

    let mut hd: Vec<Sp<F::E>> = hs
        .iter()
        .map(|h| {
            let n = h.len() - 1;
            h.iter()
                .enumerate()
                .map(|(i, c)| ((n - i) as Mono, kf.elem(c.as_int())))
                .filter(|(_, c)| !kf.is_zero(c))
                .collect()
        })
        .collect();
    let hdeg: Vec<usize> = hs.iter().map(|h| h.len() - 1).collect();

    for j in 1..=u {
        let l: Vec<&Sp<F::E>> = lcd.iter().map(|ls| &ls[j]).collect();
        match lift_step(&ctx, &s[j], &hd, &l, &hdeg, j, &aa) {
            Ok(h) => hd = h,
            Err(Fail::NoSolution) => return Some(Err(PolyError::ExtraneousFactors)),
            Err(_) => return None,
        }
    }

    // The result must be exact: multiply the factors over the integers.
    let factors: Vec<Map<Mono, BigInt>> = hd
        .iter()
        .map(|h| h.iter().map(|(&m, c)| (m, kf.to_symmetric(c))).collect())
        .collect();
    let mut prod = factors[0].clone();
    for g in &factors[1..] {
        prod = mul_exact(&prod, g);
    }
    if prod != fd {
        return Some(Err(PolyError::ExtraneousFactors));
    }
    Some(Ok(factors
        .iter()
        .map(|g| {
            let terms: Vec<(Vec<usize>, Coef)> = g
                .iter()
                .map(|(&m, c)| (ctx.unpack(m), Coef::Int(c.clone())))
                .collect();
            dmp_from_dict(&terms, u, &Dom::ZZ)
        })
        .collect()))
}

fn mul_exact(f: &Map<Mono, BigInt>, g: &Map<Mono, BigInt>) -> Map<Mono, BigInt> {
    let mut h: Map<Mono, BigInt> = Map::default();
    for (&ma, ca) in f {
        for (&mb, cb) in g {
            *h.entry(ma + mb).or_default() += ca * cb;
        }
    }
    h.retain(|_, c| !num_traits::Zero::is_zero(c));
    h
}

/// The coefficient of `y**k` in `prev*h` (both lists of Taylor
/// coefficients).
fn prefix_coeff<F: Field>(ctx: &Ctx<F>, prev: &[Sp<F::E>], h: &[Sp<F::E>], k: usize) -> Sp<F::E> {
    let mut acc = Sp::default();
    for t in 0..=k {
        let (a, b) = (&prev[t], &h[k - t]);
        if !a.is_empty() && !b.is_empty() {
            ctx.add_mul_assign(&mut acc, a, b);
        }
    }
    acc
}

/// Check `prod(h_t) == a_t` (lists of Taylor coefficients) at a random
/// point.
fn random_check<F: Field>(ctx: &Ctx<F>, a_t: &[Sp<F::E>], h_t: &[Vec<Sp<F::E>>], n: usize) -> bool {
    let k = &ctx.k;
    let tables = ctx.power_tables(&ctx.random_point(n));
    let y = ctx.nonzero();
    let value = |t: &[Sp<F::E>]| {
        t.iter().rev().fold(k.zero(), |acc, f| {
            k.mul_add(&ctx.eval_point(f, &tables, n), &acc, &y)
        })
    };
    let prod = h_t.iter().fold(k.one(), |acc, t| k.mul(&acc, &value(t)));
    prod == value(a_t)
}

/// The `j`-th step of MTSHL (Algorithm 5 of Monagan and Tuncer 2020): lift
/// the factors `h` of `a` at `x_j = alpha_j` to factors of `a`, given the
/// true leading coefficients `l`.
fn lift_step<F: Field>(
    ctx: &Ctx<F>,
    a: &Sp<F::E>,
    h: &[Sp<F::E>],
    l: &[&Sp<F::E>],
    hdeg: &[usize],
    j: usize,
    aa: &[F::E],
) -> Result<Vec<Sp<F::E>>, Fail> {
    let alpha = &aa[j - 1];
    let r = h.len();
    let at = ctx.taylor(a, j, alpha);
    let dj = at.len().saturating_sub(1);

    let mut hc: Vec<Vec<Sp<F::E>>> = vec![];
    for ((hi, lc), &d) in h.iter().zip(l).zip(hdeg) {
        let lower: Sp<F::E> = hi
            .iter()
            .filter(|&(&m, _)| ctx.deg0(m) < d)
            .map(|(&m, c)| (m, c.clone()))
            .collect();
        let mut t: Vec<Sp<F::E>> = ctx
            .taylor(lc, j, alpha)
            .iter()
            .map(|tk| ctx.shift(tk, d as Mono))
            .collect();
        if t.len() < dj + 1 {
            t.resize(dj + 1, Sp::default());
        }
        ctx.add_assign(&mut t[0], &lower);
        hc.push(t);
    }

    let mut solver = MdpSolver::new(ctx, hc.iter().map(|t| t[0].clone()).collect(), j, aa)?;

    // pre[l][k]: the k-th Taylor coefficient of hc[0]*...*hc[l] (l >= 1).
    let mut pre: Vec<Vec<Sp<F::E>>> = vec![vec![]];
    for li in 1..r {
        let first = if li == 1 { &hc[0][0] } else { &pre[li - 1][0] };
        let mut row = vec![ctx.mul(first, &hc[li][0])];
        row.resize(dj + 1, Sp::default());
        pre.push(row);
    }
    let update_pre = |pre: &mut Vec<Vec<Sp<F::E>>>, hc: &[Vec<Sp<F::E>>], k: usize| {
        for li in 1..r {
            let v = {
                let prev = if li == 1 { &hc[0] } else { &pre[li - 1] };
                prefix_coeff(ctx, prev, &hc[li], k)
            };
            pre[li][k] = v;
        }
    };

    let mut prev: Vec<Sp<F::E>> = hc
        .iter()
        .zip(hdeg)
        .map(|(t, &d)| {
            t[0].iter()
                .filter(|&(&m, _)| ctx.deg0(m) < d)
                .map(|(&m, c)| (m, c.clone()))
                .collect()
        })
        .collect();
    let weak = prev.clone();

    for k in 1..=dj {
        update_pre(&mut pre, &hc, k);
        let full = if r == 1 { &hc[0][k] } else { &pre[r - 1][k] };
        let c = ctx.sub(&at[k], full);
        if c.is_empty() {
            continue;
        }
        let sigma = if prev == weak {
            solver.solve(&c, &[&prev])?
        } else {
            solver.solve(&c, &[&prev, &weak])?
        };
        let mut changed = false;
        for (i, s) in sigma.into_iter().enumerate() {
            if !s.is_empty() {
                ctx.add_assign(&mut hc[i][k], &s);
                prev[i] = s;
                changed = true;
            }
        }
        if changed {
            update_pre(&mut pre, &hc, k);
        }
    }

    // Fail early if the factors don't lift; after the last step the exact
    // check in the caller is enough.
    if j < ctx.nvars - 1 && !random_check(ctx, &at, &hc, j) {
        return Err(Fail::NoSolution);
    }
    Ok(hc.iter().map(|t| ctx.untaylor(t, j, alpha)).collect())
}
