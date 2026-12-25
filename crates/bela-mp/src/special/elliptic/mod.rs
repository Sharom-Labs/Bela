//! The Legendre elliptic integrals of `mpmath/functions/elliptic.py`:
//! `ellipk(m)` and `ellipe(m)` by the AGM ([`agm`]), and `ellipf(phi, m)`,
//! `ellipe(phi, m)` and `ellippi(n, [phi,] m)` through Carlson's forms
//! ([`carlson`]), reduced to `|re(phi)| <= pi/2` by quasi-periodicity.

mod agm;
mod carlson;
mod rough;

use super::ctx::{R, add_prec, value_err};
use super::elem::{sign, sqrt, wrap};
use super::elem_extra::{cos_sin, isnormal, nint};
use super::value::V;
use super::wrapped;
use super::zeta::sum_accurately;
use carlson::{elliprd, elliprf, elliprj};

/// `ctx.ellipk(m)`.
pub(crate) fn ellipk(m: &V) -> R<V> {
    wrap(m, agm::mpf_ellipk, agm::mpc_ellipk)
}

/// `ctx._ellipe(m)`.
fn ellipe1(m: &V) -> R<V> {
    wrap(m, agm::mpf_ellipe, agm::mpc_ellipe)
}

/// The reduction of `phi` to the strip `|re(phi)| <= pi/2` of the
/// incomplete integrals: `ctx.prec += max(0, mag(x))`, and `Some(d)`
/// (`nint(x/pi)`) with the reduced `phi` when `|x| > pi/2`.
fn reduce(z: &V) -> R<(V, Option<V>)> {
    let x = z.re();
    add_prec(crate::mpf::precision(
        &x.mag()
            .unwrap_or_default()
            .max(crate::exponent::Exponent::ZERO),
    )?);
    let pi = V::pi().pos();
    if x.abs().gt(&pi.div(&V::int(2))?) {
        let d = nint(&x.div(&pi)?)?;
        Ok((z - &pi * &d, Some(d)))
    } else {
        Ok((z.clone(), None))
    }
}

/// The body of `ctx.ellipf(phi, m)`.
fn ellipf_(z: &V, m: &V) -> R<V> {
    if !(isnormal(z) && isnormal(m)) {
        if m.eqi(0) {
            return Ok(z + m);
        }
        if z.eqi(0) {
            return Ok(z * m);
        }
        if m.eq(&V::inf()) || m.eq(&V::ninf()) {
            return z.div(m);
        }
        return value_err("ellipf");
    }
    let x = z.re();
    add_prec(crate::mpf::precision(
        &x.mag()
            .unwrap_or_default()
            .max(crate::exponent::Exponent::ZERO),
    )?);
    let pi = V::pi().pos();
    let away = x.abs().gt(&pi.div(&V::int(2))?);
    if m.eqi(1) && away {
        return Ok(V::inf());
    }
    let (z, p) = if away {
        let d = nint(&x.div(&pi)?)?;
        (z - &pi * &d, 2 * d * ellipk(m)?)
    } else {
        (z.clone(), V::int(0))
    };
    let (c, s) = cos_sin(&z)?;
    let c2 = c.pow(&V::int(2))?;
    let y = one_minus(m, &c2, &s.pow(&V::int(2))?);
    let rf = elliprf(&c2, &y, &V::int(1))?;
    Ok(s * rf + p)
}

/// `1 - m*sin(z)**2` for `c2 = cos(z)**2` and `s2 = sin(z)**2`. Beside a
/// zero, as for `m = 1` near `pi/2`, the difference cancels, which the sum
/// of `c2` and `(1 - m)*s2` doesn't.
fn one_minus(m: &V, c2: &V, s2: &V) -> V {
    let y = 1 - m * s2;
    match y.mag() {
        Some(size) if size >= -4 => y,
        _ => c2 + (1 - m) * s2,
    }
}

/// The body of `ctx.ellipe(phi, m)`.
fn ellipe2_(z: &V, m: &V) -> R<V> {
    if !(isnormal(z) && isnormal(m)) {
        if m.eqi(0) {
            return Ok(z + m);
        }
        if z.eqi(0) {
            return Ok(z * m);
        }
        if m.eq(&V::inf()) || m.eq(&V::ninf()) {
            return Ok(V::inf());
        }
        return value_err("ellipe");
    }
    let (z, d) = reduce(z)?;
    let p = match d {
        Some(d) => 2 * d * ellipe(None, m)?,
        None => V::int(0),
    };
    let terms = || {
        let (c, s) = cos_sin(&z)?;
        let x = c.pow(&V::int(2))?;
        let y = one_minus(m, &x, &s.pow(&V::int(2))?);
        let rf = elliprf(&x, &y, &V::int(1))?;
        let rd = elliprd(&x, &y, &V::int(1))?;
        let t2 = (-m * s.pow(&V::int(3))? * rd).div(&V::int(3))?;
        Ok(vec![&s * rf, t2])
    };
    Ok(sum_accurately(terms)? + p)
}

/// `ctx.ellipf(phi, m)`.
pub(crate) fn ellipf(phi: &V, m: &V) -> R<V> {
    let (phi, m) = (phi.cv(), m.cv());
    wrapped(|| ellipf_(&phi, &m))
}

/// `ctx.ellipe(m)` or `ctx.ellipe(phi, m)`.
pub(crate) fn ellipe(phi: Option<&V>, m: &V) -> R<V> {
    let m = m.cv();
    match phi {
        None => wrapped(|| ellipe1(&m)),
        Some(phi) => {
            let phi = phi.cv();
            wrapped(|| ellipe2_(&phi, &m))
        }
    }
}

/// The special values of `ellippi` at nonnormal arguments; `None` to go
/// on with the general case.
fn ellippi_special(n: &V, z: &V, m: &V, complete: bool) -> R<Option<V>> {
    if n.isnan() || z.isnan() || m.isnan() {
        return value_err("ellippi");
    }
    if complete {
        if m.eqi(0) {
            if n.eqi(1) {
                return Ok(Some(V::inf()));
            }
            return Ok(Some(V::pi().div(&(2 * sqrt(&(1 - n))?))?));
        }
        if n.eqi(0) {
            return Ok(Some(ellipk(m)?));
        }
        if n.isinf() || m.isinf() {
            return Ok(Some(V::zero()));
        }
    } else {
        if z.eqi(0) {
            return Ok(Some(z.clone()));
        }
        if n.isinf() || m.isinf() {
            return Ok(Some(V::zero()));
        }
    }
    if n.isinf() || z.isinf() || m.isinf() {
        return value_err("ellippi");
    }
    Ok(None)
}

/// The body of `ctx.ellippi(n, [phi,] m)`.
fn ellippi_(n: &V, phi: Option<&V>, m: &V) -> R<V> {
    let complete = phi.is_none();
    let z = match phi {
        Some(phi) => phi.clone(),
        None => V::pi().div(&V::int(2))?,
    };
    if !(isnormal(n) && isnormal(&z) && isnormal(m))
        && let Some(v) = ellippi_special(n, &z, m, complete)?
    {
        return Ok(v);
    }
    let (z, p) = if complete {
        if m.eqi(1) {
            if n.eqi(1) {
                return Ok(V::inf());
            }
            return (-V::inf()).div(&sign(&(n - 1))?);
        }
        (z, V::int(0))
    } else {
        let (z, d) = reduce(&z)?;
        match d {
            Some(d) => {
                let p = 2 * d * ellippi(n, None, m)?;
                if p.isinf() {
                    return Ok(V::inf());
                }
                (z, p)
            }
            None => (z, V::int(0)),
        }
    };
    let terms = || {
        let (c, s) = if complete {
            (V::zero(), V::one())
        } else {
            cos_sin(&z)?
        };
        let x = c.pow(&V::int(2))?;
        let s2 = s.pow(&V::int(2))?;
        let y = one_minus(m, &x, &s2);
        let rf = elliprf(&x, &y, &V::int(1))?;
        let rj = elliprj(&x, &y, &V::int(1), &(1 - n * &s2))?;
        let t2 = (n * s.pow(&V::int(3))? * rj).div(&V::int(3))?;
        Ok(vec![&s * rf, t2])
    };
    Ok(sum_accurately(terms)? + p)
}

/// `ctx.ellippi(n, m)` (`phi = None`) or `ctx.ellippi(n, phi, m)`.
pub(crate) fn ellippi(n: &V, phi: Option<&V>, m: &V) -> R<V> {
    let (n, m) = (n.cv(), m.cv());
    let phi = phi.map(V::cv);
    wrapped(|| ellippi_(&n, phi.as_ref(), &m))
}
