//! Orthogonal polynomials and functions of any degree
//! (`mpmath/functions/orthogonal.py`): `legendre`, `legenp` (type 2),
//! `hermite`, `chebyt`, `chebyu`, `gegenbauer` and `jacobi`, through the
//! Gauss function and `hypercomb`.

use super::ctx::{Kw, R, add_prec, prec};
use super::elem::{fdiv, fmul, fneg_exact};
use super::hyper::hyper;
use super::hypercomb::{Term, hypercomb, term};
use super::hypsum::convert_param;
use super::value::{V, mpq};

/// `ctx.hyp2f1(a, b, c, z)`.
fn hyp2f1(a: V, b: V, c: V, z: &V) -> R<V> {
    hyper(&[a, b], &[c], z, &Kw::default())
}

/// `-1/2 * n` as mpmath computes `q*n` with `q = -mpq_1_2`: exact for an
/// integer or rational `n`.
fn neg_half(n: &V) -> V {
    match n {
        V::Z(k) => mpq(-k.clone(), 2.into()),
        V::Q(p, q) => mpq(-p.clone(), q * 2),
        _ => n * V::q(-1, 2),
    }
}

/// `legendre(n, x)` (`defun_wrapped`).
pub(crate) fn legendre(n: &V, x: &V) -> R<V> {
    let mut n = n.clone();
    if n.isint() {
        let k = n.to_int()?;
        // Python's (n + (n < 0)) & 1 uses arbitrary-width integers.
        // Numerical argument conversion can round a noninteger degree to
        // an integer far outside i64 even at low working precision.
        let odd = k.bit(0) ^ (k.sign() == num_bigint::Sign::Minus);
        n = V::Z(k);
        // Accuracy near zeros
        if odd {
            if x.is_zero() {
                return Ok(x.clone());
            }
            if let Some(mag) = x.mag() {
                if mag < -2 * prec() - 10 {
                    return Ok(x.clone());
                }
                if mag < -5 {
                    add_prec(crate::mpf::precision(&-mag)?);
                }
            }
        }
    }
    let z = (1 - x).div(&V::int(2))?;
    hyp2f1(-&n, &n + 1, V::int(1), &z)
}

/// `legenp(n, m, z, type=2)`: the associated Legendre function of the
/// first kind.
pub(crate) fn legenp(n: &V, m: &V, z: &V) -> R<V> {
    if m.is_zero() {
        return super::wrapped(|| legendre(n, z));
    }
    let h = |p: &[V]| -> R<Vec<Term>> {
        let (n, m) = (&p[0], &p[1]);
        let g = m * V::f(0.5);
        Ok(vec![term(
            vec![1 + z, 1 - z],
            vec![g.clone(), -&g],
            vec![],
            vec![1 - m],
            vec![-n, n + 1],
            vec![1 - m],
            V::f(0.5) * (1 - z),
        )])
    };
    hypercomb(h, &[n.clone(), m.clone()], &Kw::default())
}

/// `_hermite_param(ctx, n, z, 0)`: the terms of `H_n(z)`.
fn hermite_terms(n: &V, z: &V) -> R<Vec<Term>> {
    let (n, _) = convert_param(n);
    if z.is_zero() {
        return Ok(vec![term(
            vec![V::int(2), V::pi()],
            vec![n.clone(), V::f(0.5)],
            vec![],
            vec![neg_half(&(&n - 1))],
            vec![],
            vec![],
            V::int(0),
        )]);
    }
    let can_use_2f0 = (-&n).isnpint() || z.re().gti(0) || (z.re().eqi(0) && z.im().gti(0));
    let expprec = prec() * 4 + 20;
    let w = z.clone();
    let w2 = fmul(&w, &w, expprec);
    let rw2 = fdiv(&V::int(1), &w2, expprec)?;
    let nrw2 = fneg_exact(&rw2);
    let nw = fneg_exact(&w);
    let a = vec![neg_half(&n), neg_half(&(&n - 1))];
    if can_use_2f0 {
        return Ok(vec![term(
            vec![V::int(2), w],
            vec![n.clone(), n.clone()],
            vec![],
            vec![],
            a,
            vec![],
            nrw2,
        )]);
    }
    Ok(vec![
        term(
            vec![V::int(2), nw.clone()],
            vec![n.clone(), n.clone()],
            vec![],
            vec![],
            a,
            vec![],
            nrw2,
        ),
        term(
            vec![V::int(2), V::pi(), nw],
            vec![&n + 2, V::f(0.5), V::int(1)],
            vec![],
            vec![neg_half(&n)],
            vec![neg_half(&(&n - 1))],
            vec![V::q(3, 2)],
            w2,
        ),
    ])
}

/// `hermite(n, z)`.
pub(crate) fn hermite(n: &V, z: &V) -> R<V> {
    hypercomb(|_| hermite_terms(n, z), &[], &Kw::default())
}

/// `chebyt(n, x)` (`defun_wrapped`).
pub(crate) fn chebyt(n: &V, x: &V) -> R<V> {
    if x.is_zero() && n.isint() && n.re().to_int()?.bit(0) {
        return Ok(x * V::int(0));
    }
    let z = (1 - x).div(&V::int(2))?;
    hyp2f1(-n, n.clone(), V::q(1, 2), &z)
}

/// `chebyu(n, x)` (`defun_wrapped`).
pub(crate) fn chebyu(n: &V, x: &V) -> R<V> {
    if x.is_zero() && n.isint() && n.re().to_int()?.bit(0) {
        return Ok(x * V::int(0));
    }
    let z = (1 - x).div(&V::int(2))?;
    Ok((n + 1) * hyp2f1(-n, n + 2, V::q(3, 2), &z)?)
}

/// `gegenbauer(n, a, z)` (`defun_wrapped`).
pub(crate) fn gegenbauer(n: &V, a: &V, z: &V) -> R<V> {
    // Special cases: a+0.5, a*2 poles
    if a.isnpint() {
        return Ok(V::int(0) * (z + n));
    }
    let w = V::f(0.5) * (1 - z);
    let terms = |n: &V, a: &V| -> Vec<Term> {
        let a2 = 2 * a;
        vec![term(
            vec![],
            vec![],
            vec![n + &a2],
            vec![n + 1, a2.clone()],
            vec![-n, n + &a2],
            vec![a + V::f(0.5)],
            w.clone(),
        )]
    };
    if (a + V::f(0.5)).isnpint() {
        if (n + 1).isnpint() {
            return Err(super::ctx::Er::NotImpl);
        }
        return hypercomb(
            |p| Ok(terms(n, &p[0])),
            std::slice::from_ref(a),
            &Kw::default(),
        );
    }
    hypercomb(
        |p| Ok(terms(&p[0], a)),
        std::slice::from_ref(n),
        &Kw::default(),
    )
}

/// `jacobi(n, a, b, x)` (`defun_wrapped`).
pub(crate) fn jacobi(n: &V, a: &V, b: &V, x: &V) -> R<V> {
    if !a.isnpint() {
        let h = |p: &[V]| -> R<Vec<Term>> {
            let n = &p[0];
            Ok(vec![term(
                vec![],
                vec![],
                vec![a + n + 1],
                vec![n + 1, a + 1],
                vec![-n, a + b + n + 1],
                vec![a + 1],
                (1 - x) * V::f(0.5),
            )])
        };
        return hypercomb(h, std::slice::from_ref(n), &Kw::default());
    }
    if !b.isint() {
        let h = |p: &[V]| -> R<Vec<Term>> {
            let (n, a) = (&p[0], &p[1]);
            Ok(vec![term(
                vec![],
                vec![],
                vec![-b],
                vec![n + 1, -b - n],
                vec![-n, a + b + n + 1],
                vec![b + 1],
                (x + 1) * V::f(0.5),
            )])
        };
        return hypercomb(h, &[n.clone(), a.clone()], &Kw::default());
    }
    // XXX: determine appropriate limit
    Err(super::ctx::Er::NotImpl)
}
