//! The LLL reduction of an integer lattice basis
//! (`sympy/polys/matrices/lll.py`).

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{Signed as _, ToPrimitive as _, Zero as _};

use crate::domain::{Coef, Dom, q_add, q_div, q_mul};
use crate::matrices::{DMError, DMResult, DMat};

mod exact;
mod fraction_free;

type Q = BigRational;

fn qi(n: i64) -> Q {
    Q::from_integer(BigInt::from(n))
}

const DEPENDENT: &str = "input matrix contains linearly dependent rows";

/// `closest_integer(x)`: `floor(x + 1/2)` through a Python float, as
/// `math.floor` of a `PythonMPQ` computes it.
fn closest_integer(x: &Q) -> BigInt {
    let v = q_add(x, &Q::new(1.into(), 2.into()), false);
    let f = v.to_f64().unwrap_or(0.0).floor();
    Q::from_float(f).map(|r| r.to_integer()).unwrap_or_default()
}

fn as_int(c: &Coef) -> BigInt {
    match c {
        Coef::Int(n) => n.clone(),
        _ => panic!("an integer"),
    }
}

/// `_ddm_lll(x, delta, return_transform)`.
pub fn lll(x: &DMat, delta: &Q, transform: bool) -> DMResult<(DMat, Option<DMat>)> {
    lll_dispatch(x, delta, transform, None)
}

/// Numerical factorization needs exact rounding and certified removal, not
/// the source-compatible (float-rounded) public, noncanonical LLL basis.
/// All vectors of squared length <= bound remain in the returned lattice.
pub fn recombination_lll(x: &DMat, bound: &BigInt) -> DMResult<DMat> {
    lll_dispatch(x, &Q::new(3.into(), 4.into()), false, Some(bound)).map(|v| v.0)
}

/// Exact recombination LLL with a common divisor in all but the last column.
/// If the divisor cannot be used, reduce without scaling.
pub fn scaled_recombination_lll(x: &DMat, bound: &BigInt, scale: &BigInt) -> DMResult<DMat> {
    if scale.is_zero()
        || !x.a.iter().all(|row| {
            row.iter()
                .take(x.cols.saturating_sub(1))
                .all(|c| matches!(c, Coef::Int(n) if n.is_multiple_of(scale)))
        })
    {
        return recombination_lll(x, bound);
    }
    let delta = Q::new(3.into(), 4.into());
    match fraction_free::reduce_scaled(x, &delta, false, Some(bound), &(scale * scale)) {
        Err(DMError::Rank(_)) => lll_inner(x, &delta, false, Some(bound)),
        result => result,
    }
    .map(|v| v.0)
}

fn lll_dispatch(
    x: &DMat,
    delta: &Q,
    transform: bool,
    removal_bound: Option<&BigInt>,
) -> DMResult<(DMat, Option<DMat>)> {
    match fraction_free::reduce(x, delta, transform, removal_bound) {
        // The public source rounds through f64. On rank-deficient inputs,
        // that can leave a nonzero residual instead of reporting rank loss.
        // Retain those source quirks, as well as its original rank errors.
        Err(DMError::Rank(_)) => lll_inner(x, delta, transform, removal_bound),
        result => result,
    }
}

// The ordered rational implementation is both the rank-deficient fallback
// and the differential oracle for the integral full-rank representation.
#[allow(clippy::needless_range_loop)]
fn lll_inner(
    x: &DMat,
    delta: &Q,
    transform: bool,
    removal_bound: Option<&BigInt>,
) -> DMResult<(DMat, Option<DMat>)> {
    if Q::new(1.into(), 4.into()) >= *delta || *delta >= qi(1) {
        return Err(DMError::Value("delta must lie in range (0.25, 1)".into()));
    }
    if x.rows > x.cols {
        return Err(DMError::Shape(
            "input matrix must have shape (m, n) with m <= n".into(),
        ));
    }
    if x.dom != Dom::ZZ {
        return Err(DMError::Domain("input matrix domain must be ZZ".into()));
    }
    let (m, n) = (x.rows, x.cols);
    let mut y: Vec<Vec<BigInt>> = x.a.iter().map(|r| r.iter().map(as_int).collect()).collect();
    let mut ys: Vec<Vec<Q>> = vec![vec![Q::zero(); n]; m];
    let mut mu: Vec<Vec<Q>> = vec![vec![Q::zero(); m]; m];
    let mut g: Vec<Q> = vec![Q::zero(); m];
    let half = Q::new(1.into(), 2.into());
    let mut t: Option<Vec<Vec<BigInt>>> = transform.then(|| {
        (0..m)
            .map(|i| (0..m).map(|j| BigInt::from((i == j) as i64)).collect())
            .collect()
    });
    for i in 0..m {
        ys[i] = y[i].iter().map(|z| Q::from_integer(z.clone())).collect();
        for j in 0..i {
            // Use the same cross-cancelling rational kernels as QQ, rather
            // than num-rational's generic arithmetic (and binary gcd).
            let dot = (0..n).fold(Q::zero(), |s, z| {
                q_add(
                    &s,
                    &q_mul(&Q::from_integer(y[i][z].clone()), &ys[j][z]),
                    false,
                )
            });
            if g[j].is_zero() {
                return Err(DMError::Rank(DEPENDENT.into()));
            }
            mu[i][j] = q_div(&dot, &g[j]);
            let row: Vec<Q> = (0..n)
                .map(|z| q_add(&ys[i][z], &q_mul(&mu[i][j], &ys[j][z]), true))
                .collect();
            ys[i] = row;
        }
        g[i] = (0..n).fold(Q::zero(), |s, z| {
            q_add(&s, &q_mul(&ys[i][z], &ys[i][z]), false)
        });
    }
    let lovasz = |g: &[Q], mu: &[Vec<Q>], k: usize| -> bool {
        g[k] >= q_mul(
            &q_add(delta, &q_mul(&mu[k][k - 1], &mu[k][k - 1]), true),
            &g[k - 1],
        )
    };
    let small = |mu: &[Vec<Q>], k: usize, j: usize| mu[k][j].abs() <= half;
    let reduce = |y: &mut Vec<Vec<BigInt>>,
                  mu: &mut Vec<Vec<Q>>,
                  t: &mut Option<Vec<Vec<BigInt>>>,
                  r0: usize,
                  r1: usize| {
        let r = if removal_bound.is_some() {
            let v = q_add(&mu[r0][r1], &half, false);
            v.numer().div_floor(v.denom())
        } else {
            closest_integer(&mu[r0][r1])
        };
        let rq = Q::from_integer(r.clone());
        y[r0] = (0..n).map(|z| &y[r0][z] - &r * &y[r1][z]).collect();
        for z in 0..r1 {
            mu[r0][z] = q_add(&mu[r0][z], &q_mul(&rq, &mu[r1][z]), true);
        }
        mu[r0][r1] = q_add(&mu[r0][r1], &rq, true);
        if let Some(t) = t.as_mut() {
            t[r0] = (0..m).map(|z| &t[r0][z] - &r * &t[r1][z]).collect();
        }
    };
    let mut k = 1;
    let mut steps = 0;
    while k < m {
        steps += 1;
        bela_par::work::charge(m);
        if removal_bound.is_some() && (steps > 100_000 || bela_par::work::stop()) {
            return Err(DMError::Value("recombination LLL work limit".into()));
        }
        if !small(&mu, k, k - 1) {
            reduce(&mut y, &mut mu, &mut t, k, k - 1);
        }
        if lovasz(&g, &mu, k) {
            for l in (0..k.saturating_sub(1)).rev() {
                if !small(&mu, k, l) {
                    reduce(&mut y, &mut mu, &mut t, k, l);
                }
            }
            k += 1;
        } else {
            let nu = mu[k][k - 1].clone();
            let alpha = q_add(&g[k], &q_mul(&q_mul(&nu, &nu), &g[k - 1]), false);
            if alpha.is_zero() {
                return Err(DMError::Rank(DEPENDENT.into()));
            }
            let beta = q_div(&g[k - 1], &alpha);
            mu[k][k - 1] = q_mul(&nu, &beta);
            g[k] = q_mul(&g[k], &beta);
            g[k - 1] = alpha;
            y.swap(k, k - 1);
            for z in 0..k - 1 {
                let tmp = mu[k][z].clone();
                mu[k][z] = mu[k - 1][z].clone();
                mu[k - 1][z] = tmp;
            }
            for i in k + 1..m {
                let xi = mu[i][k].clone();
                mu[i][k] = q_add(&mu[i][k - 1], &q_mul(&nu, &xi), true);
                mu[i][k - 1] = q_add(&q_mul(&mu[k][k - 1], &mu[i][k]), &xi, false);
            }
            if let Some(t) = t.as_mut() {
                t.swap(k, k - 1);
            }
            k = (k - 1).max(1);
        }
    }
    let to_dm = |v: Vec<Vec<BigInt>>, r: usize, c: usize| {
        DMat::new(
            v.into_iter()
                .map(|row| row.into_iter().map(Coef::Int).collect())
                .collect(),
            r,
            c,
            Dom::ZZ,
        )
    };
    let tm = t.map(|t| to_dm(t, m, m));
    if let Some(bound) = removal_bound {
        let bound = Q::from_integer(bound.clone());
        // A vector involving the last basis row has squared length at least
        // its Gram-Schmidt norm. Remove only a trailing row with norm > bound;
        // repeat. This is a certificate, independent of LLL quality or delta.
        while g.last().is_some_and(|v| *v > bound) {
            g.pop();
            y.pop();
        }
    }
    let rows = y.len();
    Ok((to_dm(y, rows, n), tm))
}
