//! Refinement of one positive real root under a Möbius transform, the
//! continued-fraction step that both isolation and refinement iterate.
//!
//! A Möbius transform `(a, b, c, d)` maps `x` to `(a*x + b)/(c*x + d)`; the
//! polynomial carried along with it is the original one composed with the
//! transform, so its positive roots are the root's preimages.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, Zero};

use super::bounds::lower_bound_int;
use super::zpoly::{self, ZPoly};
use super::{Mobius, qcmp};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};

/// `_mobius_from_interval((s, t), F)`.
pub fn mobius_from_interval(s: &BigRational, t: &BigRational) -> Mobius {
    [
        s.numer().clone(),
        t.numer().clone(),
        s.denom().clone(),
        t.denom().clone(),
    ]
}

/// `_mobius_to_interval(M, F)`: the open interval as `(lo, hi)`.
pub fn mobius_to_interval(m: &Mobius) -> (BigRational, BigRational) {
    let [a, b, c, d] = m;
    let s = BigRational::new(a.clone(), c.clone());
    let t = BigRational::new(b.clone(), d.clone());
    if qcmp(&s, &t).is_le() { (s, t) } else { (t, s) }
}

/// The interval's width `|a/c - b/d|`.
fn width(m: &Mobius) -> BigRational {
    let [a, b, c, d] = m;
    (BigRational::new(a.clone(), c.clone()) - BigRational::new(b.clone(), d.clone())).abs()
}

/// `dup_step_refine_real_root(f, M, K, fast)`.
pub fn step_refine(f: ZPoly, m: Mobius, fast: bool) -> (ZPoly, Mobius) {
    let [mut a, mut b, mut c, mut d] = m;
    if a == b && c == d {
        return (f, [a, b, c, d]);
    }
    let mut f = f;
    let mut big_a = lower_bound_int(&f);
    if fast && big_a > BigInt::from(16) {
        f = zpoly::scale(&f, &big_a);
        a *= &big_a;
        c *= &big_a;
        big_a = BigInt::one();
    }
    if big_a >= BigInt::one() {
        f = zpoly::shift(&f, &big_a);
        b += &big_a * &a;
        d += &big_a * &c;
        if zpoly::tc_is_zero(&f) {
            return (f, [b.clone(), b, d.clone(), d]);
        }
    }
    let g = f;
    let f = zpoly::shift1(&g);
    let (a1, b1, c1, d1) = (a.clone(), &a + &b, c.clone(), &c + &d);
    if zpoly::tc_is_zero(&f) {
        return (f, [b1.clone(), b1, d1.clone(), d1]);
    }
    if zpoly::sign_variations(&f) == 1 {
        (f, [a1, b1, c1, d1])
    } else {
        let mut f = zpoly::shift1(&zpoly::reverse(&g));
        if zpoly::tc_is_zero(&f) {
            f = zpoly::rshift1(f);
        }
        (f, [b.clone(), a + b, d.clone(), c + d])
    }
}

/// What `dup_inner_refine_real_root` refines towards.
#[derive(Clone, Copy, Default)]
pub struct Refinement<'a> {
    pub eps: Option<&'a BigRational>,
    pub steps: Option<usize>,
    pub disjoint: Option<&'a BigRational>,
    pub fast: bool,
}

/// `dup_inner_refine_real_root(f, M, K, ..., mobius=True)`.
pub fn inner_refine(f: ZPoly, m: Mobius, r: Refinement<'_>) -> (ZPoly, Mobius) {
    let fast = r.fast;
    let (mut f, mut m) = (f, m);
    while m[2].is_zero() {
        (f, m) = step_refine(f, m, fast);
    }
    match (r.eps, r.steps) {
        (Some(eps), Some(steps)) => {
            for _ in 0..steps {
                if width(&m) < *eps {
                    break;
                }
                (f, m) = step_refine(f, m, fast);
            }
        }
        (eps, steps) => {
            if let Some(eps) = eps {
                while width(&m) >= *eps {
                    (f, m) = step_refine(f, m, fast);
                }
            }
            for _ in 0..steps.unwrap_or(0) {
                (f, m) = step_refine(f, m, fast);
            }
        }
    }
    if let Some(x) = r.disjoint {
        loop {
            let (u, v) = mobius_to_interval(&m);
            if v <= *x || *x <= u {
                break;
            }
            (f, m) = step_refine(f, m, fast);
        }
    }
    (f, m)
}

/// `dup_inner_refine_real_root(f, M, K, steps=1, mobius=True)`, the step
/// the disjoining loops and `RealInterval` take.
pub(crate) fn refine_once(f: ZPoly, m: Mobius, fast: bool) -> (ZPoly, Mobius) {
    inner_refine(
        f,
        m,
        Refinement {
            steps: Some(1),
            fast,
            ..Refinement::default()
        },
    )
}

/// `dup_outer_refine_real_root(f, s, t, K, ...)` for `0 <= s < t`.
pub fn outer_refine(
    f: &[BigInt],
    s: &BigRational,
    t: &BigRational,
    r: Refinement<'_>,
) -> PResult<(BigRational, BigRational)> {
    let m = mobius_from_interval(s, t);
    let f = zpoly::transform(f, &m);
    if zpoly::sign_variations(&f) != 1 {
        return Err(PolyError::Other(format!(
            "RefinementFailed: there should be exactly one root in ({s}, {t}) interval"
        )));
    }
    let (_, m) = inner_refine(f, m, r);
    Ok(mobius_to_interval(&m))
}

/// The refinement `dup_refine_real_root` runs on a polynomial already over
/// `ZZ`.
pub(crate) fn refine_real_root_zz(
    f: &[BigInt],
    s: &BigRational,
    t: &BigRational,
    r: Refinement<'_>,
) -> PResult<(BigRational, BigRational)> {
    if s == t {
        return Ok((s.clone(), t.clone()));
    }
    let (mut s, mut t) = if s > t {
        (t.clone(), s.clone())
    } else {
        (s.clone(), t.clone())
    };
    let mut negated = None;
    if s.is_negative() {
        if !t.is_positive() {
            negated = Some(zpoly::mirror(f));
            (s, t) = (-t, -s);
        } else {
            return Err(PolyError::Value(format!(
                "Cannot refine a real root in ({s}, {t})"
            )));
        }
    }
    let flipped = r.disjoint.map(|x| -x);
    let mut r2 = r;
    if negated.is_some() {
        r2.disjoint = match (r.disjoint, &flipped) {
            (Some(x), Some(fx)) if x.is_negative() => Some(fx),
            _ => None,
        };
    }
    let g = negated.as_deref().unwrap_or(f);
    let (s, t) = outer_refine(g, &s, &t, r2)?;
    if negated.is_some() {
        Ok((-t, -s))
    } else {
        Ok((s, t))
    }
}

/// `f` over `ZZ`: `dup_clear_denoms(f, QQ, convert=True)` for `QQ`.
pub(crate) fn to_zz(f: &[Coef], k: &Dom, what: &str) -> PResult<ZPoly> {
    match k {
        Dom::ZZ => Ok(zpoly::from_coefs(f)),
        Dom::QQ => {
            let (_, g) = bela_polys::densetools::dup_clear_denoms(f, k, None, true);
            Ok(zpoly::from_coefs(&g))
        }
        _ => Err(PolyError::Domain(format!(
            "{what} not supported over {k:?}"
        ))),
    }
}

/// `dup_refine_real_root(f, s, t, K, eps, steps, disjoint, fast)`: refine
/// the isolating interval `(s, t)` of a real root of `f` (over `ZZ` or
/// `QQ`).
#[allow(clippy::too_many_arguments)]
pub fn dup_refine_real_root(
    f: &[Coef],
    s: &BigRational,
    t: &BigRational,
    k: &Dom,
    eps: Option<&BigRational>,
    steps: Option<usize>,
    disjoint: Option<&BigRational>,
    fast: bool,
) -> PResult<(BigRational, BigRational)> {
    let f = to_zz(f, k, "real root refinement")?;
    let r = Refinement {
        eps,
        steps,
        disjoint,
        fast,
    };
    refine_real_root_zz(&f, s, t, r)
}
