//! Tanh-sinh and Gauss-Legendre quadrature: mpmath's `quad(f, [a, b], method='tanh-sinh',
//! error=True)` (`mpmath/calculus/quadrature.py`: `QuadratureRule` and
//! `TanhSinh`), for one interval with possibly infinite ends. The
//! integrand takes and returns raw values; a complex value is
//! `(re, Some(im))`.
//!
//! Ported from mpmath, Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause.

use crate::elefun::{mpf_exp, mpf_ln10, mpf_log, mpf_pi};
use crate::mpf::{
    Mpf, Rnd, from_int, mpf_abs, mpf_add, mpf_div, mpf_eq, mpf_hypot, mpf_le, mpf_lt, mpf_mul,
    mpf_neg, mpf_pos, mpf_pow_int, mpf_shift, mpf_sub, mpf_sum, to_float,
};

const RND: Rnd = Rnd::Nearest;

/// A value of the integrand: the real part and the imaginary part, if any.
pub type QVal = (Mpf, Option<Mpf>);

fn one() -> Mpf {
    Mpf::one()
}

fn div(a: &Mpf, b: &Mpf, p: i64) -> Mpf {
    mpf_div(a, b, p, RND).unwrap_or_else(|_| Mpf::nan())
}

fn qadd(a: &QVal, b: &QVal, p: i64) -> QVal {
    let re = mpf_add(&a.0, &b.0, p, RND);
    let im = match (&a.1, &b.1) {
        (None, None) => None,
        (Some(x), None) | (None, Some(x)) => Some(mpf_pos(x, p, RND)),
        (Some(x), Some(y)) => Some(mpf_add(x, y, p, RND)),
    };
    (re, im)
}

fn qsub(a: &QVal, b: &QVal, p: i64) -> QVal {
    let nb = (
        mpf_neg(&b.0, 0, RND),
        b.1.as_ref().map(|y| mpf_neg(y, 0, RND)),
    );
    qadd(a, &nb, p)
}

fn qscale(a: &QVal, s: &Mpf, p: i64) -> QVal {
    (
        mpf_mul(&a.0, s, p, RND),
        a.1.as_ref().map(|y| mpf_mul(y, s, p, RND)),
    )
}

fn qdivr(a: &QVal, s: &Mpf, p: i64) -> QVal {
    (div(&a.0, s, p), a.1.as_ref().map(|y| div(y, s, p)))
}

fn qabs(a: &QVal, p: i64) -> Mpf {
    match &a.1 {
        None => mpf_abs(&a.0, p, RND),
        Some(im) => mpf_hypot(&a.0, im, p, RND).unwrap_or_else(|_| Mpf::nan()),
    }
}

fn qeq(a: &QVal, b: &QVal) -> bool {
    let z = Mpf::zero();
    mpf_eq(&a.0, &b.0) && mpf_eq(a.1.as_ref().unwrap_or(&z), b.1.as_ref().unwrap_or(&z))
}

/// `TanhSinh.calc_nodes(degree, prec)` on `[-1, 1]`, computed at the
/// working precision `wp` (`prec + 20`).
fn calc_nodes(degree: i64, prec: i64, wp: i64) -> Vec<(Mpf, Mpf)> {
    let p = wp + 20;
    let mut nodes = vec![];
    let tol = mpf_shift(&one(), -prec - 10);
    let pi4 = mpf_shift(&mpf_pi(p, RND), -2);
    let t0 = mpf_shift(&one(), -degree);
    let h = if degree == 1 {
        nodes.push((Mpf::zero(), mpf_shift(&mpf_pi(p, RND), -1)));
        t0.clone()
    } else {
        mpf_shift(&t0, 1)
    };
    let expt0 = mpf_exp(&t0, p, RND);
    let mut a = mpf_mul(&pi4, &expt0, p, RND);
    let mut b = div(&pi4, &expt0, p);
    let udelta = mpf_exp(&h, p, RND);
    let urdelta = div(&one(), &udelta, p);
    for _ in 0..=(20 * (1i64 << degree)) {
        let c = mpf_exp(&mpf_sub(&a, &b, p, RND), p, RND);
        let d = div(&one(), &c, p);
        let co = mpf_shift(&mpf_add(&c, &d, p, RND), -1);
        let si = mpf_shift(&mpf_sub(&c, &d, p, RND), -1);
        let x = div(&si, &co, p);
        let co2 = mpf_pow_int(&co, &2.into(), p, RND).unwrap_or_else(|_| Mpf::nan());
        let w = div(&mpf_add(&a, &b, p, RND), &co2, p);
        let diff = mpf_abs(&mpf_sub(&x, &one(), p, RND), p, RND);
        if mpf_le(&diff, &tol) {
            break;
        }
        nodes.push((x.clone(), w.clone()));
        nodes.push((mpf_neg(&x, 0, RND), w));
        a = mpf_mul(&a, &udelta, p, RND);
        b = mpf_mul(&b, &urdelta, p, RND);
    }
    nodes
}

/// Standard tanh-sinh node sets kept, like mpmath's `standard_cache`
/// (which is unbounded); the oldest is dropped beyond this.
const TS_CACHE_LIMIT: usize = 64;

type Nodes = std::rc::Rc<Vec<(Mpf, Mpf)>>;
type TsCache = Vec<((i64, i64, i64), Nodes)>;
type TsTransformedCache = Vec<((Mpf, Mpf, i64, i64, i64), Nodes)>;

thread_local! {
    /// `TanhSinh.standard_cache`: the nodes on `[-1, 1]` by
    /// `(degree, prec, wp)`, oldest first.
    static TS_NODES: std::cell::RefCell<TsCache> = const { std::cell::RefCell::new(Vec::new()) };
    /// `QuadratureRule.transformed_cache`: retain the exact rounded nodes
    /// for repeated integrations over the same interval and precision.
    static TS_TRANSFORMED: std::cell::RefCell<TsTransformedCache> = const { std::cell::RefCell::new(Vec::new()) };
}

/// [`calc_nodes`], computed once per `(degree, prec, wp)` while cached.
fn ts_standard_nodes(degree: i64, prec: i64, wp: i64) -> Vec<(Mpf, Mpf)> {
    let key = (degree, prec, wp);
    let hit = TS_NODES.with_borrow(|c| c.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()));
    let nodes = hit.unwrap_or_else(|| {
        let nodes = std::rc::Rc::new(calc_nodes(degree, prec, wp));
        TS_NODES.with_borrow_mut(|c| {
            if c.len() == TS_CACHE_LIMIT {
                c.remove(0);
            }
            c.push((key, nodes.clone()));
        });
        nodes
    });
    (*nodes).clone()
}

/// Tanh-sinh nodes on `[a, b]`, shared without copying every multiprecision
/// abscissa and weight. As with standard nodes, bound retained interval sets.
fn ts_nodes(degree: i64, prec: i64, wp: i64, a: &Mpf, b: &Mpf) -> Nodes {
    let hit = TS_TRANSFORMED.with_borrow(|cache| {
        cache.iter().find_map(|((ca, cb, cd, cp, cw), nodes)| {
            (ca == a && cb == b && *cd == degree && *cp == prec && *cw == wp).then(|| nodes.clone())
        })
    });
    if let Some(nodes) = hit {
        return nodes;
    }
    let nodes = std::rc::Rc::new(transform_nodes(
        ts_standard_nodes(degree, prec, wp),
        a,
        b,
        wp,
    ));
    TS_TRANSFORMED.with_borrow_mut(|cache| {
        if cache.len() == TS_CACHE_LIMIT {
            cache.remove(0);
        }
        cache.push(((a.clone(), b.clone(), degree, prec, wp), nodes.clone()));
    });
    nodes
}

/// Forget the cached quadrature nodes.
pub fn clear_node_caches() {
    let ts = TS_NODES.with_borrow_mut(std::mem::take);
    let transformed = TS_TRANSFORMED.with_borrow_mut(std::mem::take);
    let gl = GL_NODES.with_borrow_mut(std::mem::take);
    drop((ts, transformed, gl));
}

/// `QuadratureRule.transform_nodes(nodes, a, b)` at precision `p`.
fn transform_nodes(nodes: Vec<(Mpf, Mpf)>, a: &Mpf, b: &Mpf, p: i64) -> Vec<(Mpf, Mpf)> {
    let o = one();
    if mpf_eq(a, &mpf_neg(&o, 0, RND)) && mpf_eq(b, &o) {
        return nodes;
    }
    let half = Mpf::half();
    if a.is_inf() || a.is_ninf() || b.is_inf() || b.is_ninf() {
        if a.is_ninf() && b.is_inf() {
            let p05 = mpf_neg(&half, 0, RND);
            return nodes
                .into_iter()
                .map(|(x, w)| {
                    let x2 = mpf_mul(&x, &x, p, RND);
                    let px1 = mpf_sub(&o, &x2, p, RND);
                    let spx1 =
                        crate::elefun::mpf_pow(&px1, &p05, p, RND).unwrap_or_else(|_| Mpf::nan());
                    let x = mpf_mul(&x, &spx1, p, RND);
                    let w = mpf_mul(&w, &div(&spx1, &px1, p), p, RND);
                    (x, w)
                })
                .collect();
        }
        if a.is_ninf() || b.is_inf() {
            let (base, sign) = if a.is_ninf() {
                (mpf_add(b, &o, p, RND), -1)
            } else {
                (mpf_sub(a, &o, p, RND), 1)
            };
            return nodes
                .into_iter()
                .map(|(x, w)| {
                    let u = div(&from_int(2, p, RND), &mpf_add(&x, &o, p, RND), p);
                    let x = if sign < 0 {
                        mpf_sub(&base, &u, p, RND)
                    } else {
                        mpf_add(&base, &u, p, RND)
                    };
                    let u2 = mpf_pow_int(&u, &2.into(), p, RND).unwrap_or_else(|_| Mpf::nan());
                    let w = mpf_mul(&w, &mpf_mul(&half, &u2, p, RND), p, RND);
                    (x, w)
                })
                .collect();
        }
        // a == inf or b == -inf: the reversed interval, negated.
        return transform_nodes(nodes, b, a, p)
            .into_iter()
            .map(|(x, w)| (x, mpf_neg(&w, 0, RND)))
            .collect();
    }
    let c = mpf_shift(&mpf_sub(b, a, p, RND), -1);
    let d = mpf_shift(&mpf_add(b, a, p, RND), -1);
    nodes
        .into_iter()
        .map(|(x, w)| {
            (
                mpf_add(&d, &mpf_mul(&c, &x, p, RND), p, RND),
                mpf_mul(&c, &w, p, RND),
            )
        })
        .collect()
}

/// `ctx.fdot((w, f(x)) for x, w in nodes)`: the exact products, summed
/// with one rounding.
fn fdot<E>(
    f: &mut dyn FnMut(&Mpf) -> Result<QVal, E>,
    nodes: &[(Mpf, Mpf)],
    p: i64,
) -> Result<QVal, E> {
    let (mut re, mut im) = (vec![], vec![]);
    for (x, w) in nodes {
        let (r, i) = f(x)?;
        re.push(mpf_mul(w, &r, 0, RND));
        if let Some(i) = i {
            im.push(mpf_mul(w, &i, 0, RND));
        }
    }
    let re = mpf_sum(&re, p, RND, false);
    let im = (!im.is_empty()).then(|| mpf_sum(&im, p, RND, false));
    Ok((re, im))
}

/// `log10(x)` as a float, or None for zero (mpmath's `-inf`).
fn log10(x: &Mpf) -> Option<f64> {
    if x.is_zero() {
        return None;
    }
    let l = mpf_log(x, 53, RND).ok()?;
    Some(to_float(&div(&l, &mpf_ln10(53, RND), 53), RND))
}

/// `QuadratureRule.estimate_error(results, prec, epsilon)`.
fn estimate_error(results: &[QVal], prec: i64, epsilon: &Mpf, p: i64) -> Mpf {
    let n = results.len();
    if n == 2 {
        return qabs(&qsub(&results[0], &results[1], p), p);
    }
    if qeq(&results[n - 1], &results[n - 2]) && qeq(&results[n - 2], &results[n - 3]) {
        return Mpf::zero();
    }
    let d1 = log10(&qabs(&qsub(&results[n - 1], &results[n - 2], p), p));
    let d2 = log10(&qabs(&qsub(&results[n - 1], &results[n - 3], p), p));
    let d3 = -prec as f64;
    let ninf = f64::NEG_INFINITY;
    let (d1, d2) = (d1.unwrap_or(ninf), d2.unwrap_or(ninf));
    if d1.is_nan() || d2.is_nan() {
        return epsilon.clone();
    }
    let q = d1 * d1 / d2;
    let m = [q, 2.0 * d1, d3]
        .into_iter()
        .filter(|v| !v.is_nan())
        .fold(ninf, f64::max);
    let d4 = 0f64.min(m);
    let k = d4.trunc() as i64;
    if k == 0 {
        // Not converging: the values differ by more than 1, perhaps.
        let gap = qabs(&qsub(&results[n - 1], &results[n - 2], p), p);
        let one = Mpf::one();
        return if mpf_lt(&one, &gap) { gap } else { one };
    }
    mpf_pow_int(&from_int(10, p, RND), &k.into(), p, RND).unwrap_or_else(|_| Mpf::zero())
}

/// `TanhSinh.guess_degree(prec)`.
fn guess_degree(prec: i64) -> i64 {
    let g = (4.0 + 0f64.max((prec as f64 / 30.0).log2())) as i64;
    g + 2
}

/// `quadts(f, [a, b], error=True)` at precision `prec`: the integral and
/// the error estimate. `f` is called at the working precision
/// `prec + 20`, which it is given.
pub fn quadts<E>(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, E>,
    a: &Mpf,
    b: &Mpf,
    prec: i64,
) -> Result<(QVal, Mpf), E> {
    // The integrand underflows at far nodes, which mpmath takes in its
    // stride; binary exponents remain exact.
    quadts_(f, a, b, prec)
}

fn quadts_<E>(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, E>,
    a: &Mpf,
    b: &Mpf,
    prec: i64,
) -> Result<(QVal, Mpf), E> {
    let epsilon = mpf_shift(&one(), -2 - prec);
    let m = guess_degree(prec);
    let wp = prec + 20;
    let (mut a, mut b) = (a.clone(), b.clone());
    let mut zero_result = (Mpf::zero(), None);
    if mpf_eq(&a, &b) {
        return Ok(((mpf_pos(&zero_result.0, prec, RND), None), Mpf::zero()));
    }
    let both = a.is_ninf() && b.is_inf();
    if both {
        a = Mpf::zero();
        b = Mpf::inf();
    }
    let mut g = |x: &Mpf| -> Result<QVal, E> {
        if both {
            let nx = mpf_neg(x, 0, RND);
            let l = f(&nx, wp)?;
            let r = f(x, wp)?;
            Ok(qadd(&l, &r, wp))
        } else {
            f(x, wp)
        }
    };
    let mut results: Vec<QVal> = vec![];
    let mut err = Mpf::zero();
    for degree in 1..=m {
        let nodes = ts_nodes(degree, prec, wp, &a, &b);
        let h = mpf_shift(&one(), -degree);
        let mut s: QVal = match results.last() {
            Some(prev) => qdivr(prev, &mpf_shift(&h, 1), wp),
            None => (Mpf::zero(), None),
        };
        s = qadd(&s, &fdot(&mut g, &nodes, wp)?, wp);
        let result = qscale(&s, &h, wp);
        results.push(result);
        if degree > 1 {
            err = estimate_error(&results, prec, &epsilon, wp);
            if mpf_le(&err, &epsilon) {
                break;
            }
        }
    }
    zero_result = qadd(&zero_result, results.last().expect("a degree"), wp);
    let v = (
        mpf_pos(&zero_result.0, prec, RND),
        zero_result.1.map(|i| mpf_pos(&i, prec, RND)),
    );
    Ok((v, err))
}

thread_local! {
    /// `GaussLegendre.standard_cache`: the nodes on `[-1, 1]` by
    /// `(degree, prec)`.
    static GL_NODES: std::cell::RefCell<GlCache> = std::cell::RefCell::new(GlCache::new());
}

type GlCache = std::collections::HashMap<(i64, i64), std::rc::Rc<Vec<(Mpf, Mpf)>>>;

/// `GaussLegendre.calc_nodes(degree, prec)`: the abscissas and weights of
/// the rule of degree `3*2**(degree - 1)` on `[-1, 1]`, by Newton
/// iteration on the Legendre polynomial at precision `1.5*prec`.
fn gl_calc_nodes(degree: i64, prec: i64) -> Vec<(Mpf, Mpf)> {
    let epsilon = mpf_shift(&one(), -prec - 8);
    let p = (prec as f64 * 1.5) as i64;
    let int = |n: i64| from_int(n, p, RND);
    if degree == 1 {
        let x = crate::mpf::mpf_sqrt(&div(&int(3), &int(5), p), p, RND).expect("positive");
        let w = div(&int(5), &int(9), p);
        return vec![
            (mpf_neg(&x, 0, RND), w.clone()),
            (Mpf::zero(), div(&int(8), &int(9), p)),
            (x, w),
        ];
    }
    let n = 3 * (1i64 << (degree - 1));
    let upto = n / 2 + 1;
    let mut nodes = Vec::with_capacity(n as usize);
    for j in 1..upto {
        // the asymptotic formula for the roots
        let guess = (std::f64::consts::PI * (j as f64 - 0.25) / (n as f64 + 0.5)).cos();
        let mut r = crate::mpf::from_float(guess, 53, RND);
        let t4 = loop {
            let (mut t1, mut t2) = (one(), Mpf::zero());
            for j1 in 1..=n {
                // t3, t2, t1 = t2, t1, ((2*j1-1)*r*t1 - (j1-1)*t2)/j1
                let a = mpf_mul(
                    &crate::mpf::mpf_mul_int(&r, &(2 * j1 - 1).into(), p, RND),
                    &t1,
                    p,
                    RND,
                );
                let b = crate::mpf::mpf_mul_int(&t2, &(j1 - 1).into(), p, RND);
                let next = div(&mpf_sub(&a, &b, p, RND), &int(j1), p);
                t2 = std::mem::replace(&mut t1, next);
            }
            let r2 = mpf_pow_int(&r, &2.into(), p, RND).unwrap_or_else(|_| Mpf::nan());
            let num = crate::mpf::mpf_mul_int(
                &mpf_sub(&mpf_mul(&r, &t1, p, RND), &t2, p, RND),
                &n.into(),
                p,
                RND,
            );
            let t4 = div(&num, &mpf_sub(&r2, &one(), p, RND), p);
            let a = div(&t1, &t4, p);
            r = mpf_sub(&r, &a, p, RND);
            if mpf_lt(&mpf_abs(&a, p, RND), &epsilon) {
                break t4;
            }
        };
        let r2 = mpf_pow_int(&r, &2.into(), p, RND).unwrap_or_else(|_| Mpf::nan());
        let t42 = mpf_pow_int(&t4, &2.into(), p, RND).unwrap_or_else(|_| Mpf::nan());
        let w = div(
            &int(2),
            &mpf_mul(&mpf_sub(&one(), &r2, p, RND), &t42, p, RND),
            p,
        );
        nodes.push((r.clone(), w.clone()));
        nodes.push((mpf_neg(&r, 0, RND), w));
    }
    nodes
}

/// `quadgl(f, [a, b], error=True)` (`quad(..., method='gauss-legendre')`)
/// at precision `prec`: the integral and the error estimate. `f` is called
/// at the working precision `prec + 20`, which it is given.
pub fn quadgl<E>(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, E>,
    a: &Mpf,
    b: &Mpf,
    prec: i64,
) -> Result<(QVal, Mpf), E> {
    // The integrand underflows at far nodes, which mpmath takes in its
    // stride; binary exponents remain exact.
    quadgl_(f, a, b, prec)
}

fn quadgl_<E>(
    f: &mut dyn FnMut(&Mpf, i64) -> Result<QVal, E>,
    a: &Mpf,
    b: &Mpf,
    prec: i64,
) -> Result<(QVal, Mpf), E> {
    let epsilon = mpf_shift(&one(), -2 - prec);
    let m = guess_degree(prec);
    let wp = prec + 20;
    if mpf_eq(a, b) {
        return Ok(((Mpf::zero(), None), Mpf::zero()));
    }
    let (mut a, mut b) = (a.clone(), b.clone());
    let both = a.is_ninf() && b.is_inf();
    if both {
        a = Mpf::zero();
        b = Mpf::inf();
    }
    let mut g = |x: &Mpf| -> Result<QVal, E> {
        if both {
            let l = f(&mpf_neg(x, 0, RND), wp)?;
            let r = f(x, wp)?;
            Ok(qadd(&l, &r, wp))
        } else {
            f(x, wp)
        }
    };
    let mut results: Vec<QVal> = vec![];
    let mut err = Mpf::zero();
    for degree in 1..=m {
        let standard = GL_NODES.with(|c| {
            c.borrow_mut()
                .entry((degree, prec))
                .or_insert_with(|| std::rc::Rc::new(gl_calc_nodes(degree, prec)))
                .clone()
        });
        let nodes = transform_nodes((*standard).clone(), &a, &b, wp);
        results.push(fdot(&mut g, &nodes, wp)?);
        if degree > 1 {
            err = estimate_error(&results, prec, &epsilon, wp);
            if mpf_le(&err, &epsilon) {
                break;
            }
        }
    }
    let r = results.last().expect("a degree");
    let v = (
        mpf_pos(&r.0, prec, RND),
        r.1.as_ref().map(|i| mpf_pos(i, prec, RND)),
    );
    Ok((v, err))
}

#[cfg(test)]
#[path = "quadrature/tests.rs"]
mod tests;
