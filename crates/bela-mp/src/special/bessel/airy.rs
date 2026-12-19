//! `ctx.airyai(z, derivative)` and `ctx.airybi(z, derivative)` for
//! `derivative` 0 or 1 (`mpmath/functions/bessel.py`): `0F1` series near
//! the origin, the `2F0` asymptotic series for `Ai` with `re(z) > 4`.
//!
//! The constants `_airyai_C1`, ... are memoized as mpmath's `c_memo`
//! does (per thread here, per process in mpmath): a value computed at a
//! higher precision is reused, rounded, at a lower one, so results depend
//! on the evaluation history exactly as in mpmath.

use std::cell::RefCell;
use std::collections::HashMap;

use super::super::ctx::{Kw, R, add_prec, prec, value_err};
use super::super::elem::{exp, gamma, sqrt};
use super::super::elem_extra::{cbrt, isnormal, root};
use super::super::hypercomb::{Term, hypercomb, term};
use super::super::value::V;

thread_local! {
    static CACHE: RefCell<HashMap<&'static str, (i64, V)>> = RefCell::new(HashMap::new());
}

/// `c_memo(f)(ctx)`.
fn memo(name: &'static str, f: fn() -> R<V>) -> R<V> {
    let p = prec();
    if let Some((cp, v)) = CACHE.with(|c| c.borrow().get(name).cloned())
        && cp >= p
    {
        return Ok(v.pos());
    }
    let v = f()?;
    CACHE.with(|c| c.borrow_mut().insert(name, (p, v.clone())));
    Ok(v)
}

fn third(k: i64) -> V {
    V::R(crate::mpf::from_int(k, 0, crate::mpf::ROUND_FAST))
        .div(&V::int(3))
        .expect("nonzero")
}

fn ai_c1() -> R<V> {
    memo("_airyai_C1", || {
        V::int(1).div(&(cbrt(&V::int(9))? * gamma(&third(2))?))
    })
}

fn ai_c2() -> R<V> {
    memo("_airyai_C2", || {
        V::int(-1).div(&(cbrt(&V::int(3))? * gamma(&third(1))?))
    })
}

fn bi_c1() -> R<V> {
    memo("_airybi_C1", || {
        V::int(1).div(&(root(&V::int(3), 6)? * gamma(&third(2))?))
    })
}

fn bi_c2() -> R<V> {
    memo("_airybi_C2", || {
        root(&V::int(3), 6)?.div(&gamma(&third(1))?)
    })
}

/// `max(0, int(1.5*ctx.mag(z)))`, or 0 for `z = 0`.
fn extraprec(z: &V) -> R<i64> {
    if z.is_zero() {
        return Ok(0);
    }
    let m = z.mag().expect("nonzero");
    Ok(crate::mpf::precision(
        &((m * 3) / 2).max(crate::exponent::Exponent::ZERO),
    )?)
}

/// `z**3/9` at `extra` more bits.
fn w3(z: &V, extra: i64) -> R<V> {
    add_prec(extra);
    let w = z.pow(&V::int(3)).and_then(|w| w.div(&V::int(9)));
    add_prec(-extra);
    w
}

/// `(w, r, u)` = `(z**1.5, -0.75/w, -2*w/3)` at `extra` more bits.
fn asym_args(z: &V, extra: i64) -> R<(V, V, V)> {
    add_prec(extra);
    let res = (|| {
        let w = z.pow(&V::f(1.5))?;
        let r = V::f(-0.75).div(&w)?;
        let u = (-2 * &w).div(&V::int(3))?;
        Ok((w, r, u))
    })();
    add_prec(-extra);
    res
}

/// The two `0F1` terms `[c1]*z**k1 0F1(b1; w) + [c2]*z**k2 0F1(b2; w)`.
fn two_0f1(t1: (Vec<V>, Vec<V>, V), t2: (Vec<V>, Vec<V>, V), w: &V) -> Vec<Term> {
    vec![
        term(t1.0, t1.1, vec![], vec![], vec![], vec![t1.2], w.clone()),
        term(t2.0, t2.1, vec![], vec![], vec![], vec![t2.2], w.clone()),
    ]
}

/// Values at `+-inf` (`not ctx.isnormal(z) and z`): `Some` result, or
/// `ValueError` for an essential singularity.
fn at_infinity(z: &V, n: u32, bi: bool) -> R<V> {
    let inf = z.eq(&V::inf());
    let ninf = z.eq(&V::ninf());
    if bi {
        if inf {
            return Ok(z.clone());
        }
        if n == 0 && ninf {
            return V::int(1).div(z);
        }
    } else if (n == 0 && inf) || ninf {
        return V::int(1).div(z);
    }
    value_err("essential singularity")
}

/// `ctx.airyai(z, derivative)`.
pub(crate) fn airyai(z: &V, n: u32) -> R<V> {
    let z = z.cv();
    if !isnormal(&z) && z.truthy() {
        return at_infinity(&z, n, false);
    }
    let extra = extraprec(&z)?;
    let h = |_: &[V]| -> R<Vec<Term>> {
        if z.re_().gti(4) {
            let (_, r, u) = asym_args(&z, extra)?;
            let sp = 2 * sqrt(&V::pi())?;
            let (c, a) = if n == 1 {
                let c = (-exp(&u)?).div(&sp)? * root(&z, 4)?;
                (c, vec![V::q(-1, 6), V::q(7, 6)])
            } else {
                let c = exp(&u)?.div(&(sp * root(&z, 4)?))?;
                (c, vec![V::q(1, 6), V::q(5, 6)])
            };
            return Ok(vec![term(
                vec![c],
                vec![V::int(1)],
                vec![],
                vec![],
                a,
                vec![],
                r,
            )]);
        }
        let w = w3(&z, extra)?;
        Ok(if n == 1 {
            let c1 = ai_c1()? * V::f(0.5);
            let c2 = ai_c2()?;
            two_0f1(
                (vec![c1, z.clone()], vec![V::int(1), V::int(2)], V::q(5, 3)),
                (vec![c2], vec![V::int(1)], V::q(1, 3)),
                &w,
            )
        } else {
            let c1 = ai_c1()?;
            let c2 = ai_c2()?;
            two_0f1(
                (vec![c1], vec![V::int(1)], V::q(2, 3)),
                (vec![&z * c2], vec![V::int(1)], V::q(4, 3)),
                &w,
            )
        })
    };
    hypercomb(h, &[], &Kw::default())
}

/// `ctx.airybi(z, derivative)`.
pub(crate) fn airybi(z: &V, n: u32) -> R<V> {
    let z = z.cv();
    if !isnormal(&z) && z.truthy() {
        return at_infinity(&z, n, true);
    }
    let extra = extraprec(&z)?;
    let h = |_: &[V]| -> R<Vec<Term>> {
        let w = w3(&z, extra)?;
        Ok(if n == 1 {
            let c1 = bi_c1()? * V::f(0.5);
            let c2 = bi_c2()?;
            two_0f1(
                (vec![c1, z.clone()], vec![V::int(1), V::int(2)], V::q(5, 3)),
                (vec![c2], vec![V::int(1)], V::q(1, 3)),
                &w,
            )
        } else {
            let c1 = bi_c1()?;
            let c2 = bi_c2()?;
            two_0f1(
                (vec![c1], vec![V::int(1)], V::q(2, 3)),
                (vec![&z * c2], vec![V::int(1)], V::q(4, 3)),
                &w,
            )
        })
    };
    hypercomb(h, &[], &Kw::default())
}
