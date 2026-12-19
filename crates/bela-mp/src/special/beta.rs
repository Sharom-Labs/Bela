//! The generalized incomplete beta function `ctx.betainc(a, b, x1, x2,
//! regularized)` of `mpmath/functions/expintegrals.py`.

use super::ctx::{Kw, R, add_prec, prec, set_prec};
use super::gammaprod::beta;
use super::hyper::hyper;
use super::value::V;
use super::wrapped;

/// `x**a * 2F1(a, 1-b; a+1; x)`.
fn part(a: &V, b: &V, x: &V) -> R<V> {
    let h = hyper(&[a.clone(), 1 - b], &[a + 1], x, &Kw::default())?;
    Ok(x.pow(a)? * h)
}

/// `ctx.betainc(a, b, x1, x2, regularized)`.
pub(crate) fn betainc(a: &V, b: &V, x1: &V, x2: &V, regularized: bool) -> R<V> {
    let (mut a, b, x1, x2) = (a.cv(), b.cv(), x1.cv(), x2.cv());
    wrapped(|| {
        let mut v = if x1.eq(&x2) {
            V::int(0)
        } else if x1.is_zero() {
            if x1.eqi(0) && x2.eqi(1) {
                beta(&a, &b)?
            } else {
                part(&a, &b, &x2)?.div(&a)?
            }
        } else {
            let (m, d) = a.nint_distance()?;
            if m <= 0.into() {
                match d {
                    Some(d) if d < -prec() => {
                        let h = V::eps().pos();
                        set_prec(prec() * 2);
                        a = &a + &h;
                    }
                    Some(d) if d < -4 => add_prec(crate::mpf::precision(&-d)?),
                    _ => {}
                }
            }
            let s1 = part(&a, &b, &x2)?;
            let s2 = part(&a, &b, &x1)?;
            (s1 - s2).div(&a)?
        };
        if regularized {
            v = v.div(&beta(&a, &b)?)?;
        }
        Ok(v)
    })
}
