//! `ctx.gammaprod` and `ctx.beta`
//! (`mpmath/functions/factorials.py`).

use super::ctx::{PrecGuard, R, prec, set_prec};
use super::elem::{fadd, gamma, sign};
use super::value::V;

/// `ctx.gammaprod(a, b, _infsign)`: `prod(gamma(a)) / prod(gamma(b))`
/// with poles cancelled in pairs.
pub(crate) fn gammaprod(a: &[V], b: &[V], infsign: bool) -> R<V> {
    let a: Vec<V> = a.iter().map(V::cv).collect();
    let b: Vec<V> = b.iter().map(V::cv).collect();
    let (mut poles_num, mut regular_num) = (Vec::new(), Vec::new());
    let (mut poles_den, mut regular_den) = (Vec::new(), Vec::new());
    for x in a {
        if x.isnpint() {
            &mut poles_num
        } else {
            &mut regular_num
        }
        .push(x);
    }
    for x in b {
        if x.isnpint() {
            &mut poles_den
        } else {
            &mut regular_den
        }
        .push(x);
    }
    if poles_num.len() < poles_den.len() {
        return Ok(V::zero());
    }
    if poles_num.len() > poles_den.len() {
        if infsign {
            let bump = |x: &V| {
                if x.truthy() {
                    x * (1 + V::eps())
                } else {
                    x + V::eps()
                }
            };
            let mut a2: Vec<V> = poles_num.iter().map(bump).collect();
            let mut b2: Vec<V> = poles_den.iter().map(bump).collect();
            a2.extend(regular_num);
            b2.extend(regular_den);
            return Ok(sign(&gammaprod(&a2, &b2, false)?)? * V::inf());
        }
        return Ok(V::inf());
    }
    let mut p = V::one();
    let g = PrecGuard::new();
    set_prec(g.orig() + 15);
    while let Some(i) = poles_num.pop() {
        let j = poles_den.pop().unwrap();
        let s = V::int(-1).pow(&(&i + &j))?;
        p = &p * (s * gamma(&(1 - &j))?).div(&gamma(&(1 - &i))?)?;
    }
    for x in &regular_num {
        p = &p * gamma(x)?;
    }
    for x in &regular_den {
        p = p.div(&gamma(x)?)?;
    }
    drop(g);
    Ok(p.pos())
}

/// `ctx.beta(x, y)`.
pub(crate) fn beta(x: &V, y: &V) -> R<V> {
    let (mut x, mut y) = (x.cv(), y.cv());
    if y.isinf() {
        std::mem::swap(&mut x, &mut y);
    }
    if x.isinf() {
        if x.eq(&V::inf()) && y.im_().is_zero() {
            if y.eq(&V::ninf()) {
                return Ok(V::nan());
            }
            if y.gti(0) {
                return Ok(V::zero());
            }
            if y.isint() {
                return Ok(V::nan());
            }
            if y.lti(0) {
                return Ok(sign(&gamma(&y)?)? * V::inf());
            }
        }
        return Ok(V::nan());
    }
    let xy = fadd(&x, &y, 2 * prec());
    gammaprod(&[x, y], &[xy], false)
}
