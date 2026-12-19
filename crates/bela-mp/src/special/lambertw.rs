//! The Lambert W function `ctx.lambertw(z, k)`
//! (`mpmath/functions/functions.py`): a rough starting value from a
//! series or an asymptotic expansion, refined by Halley iteration on
//! `w*exp(w) = z`.

mod approx;
#[cfg(test)]
mod tests;

use super::ctx::{Er, PrecGuard, R, RND, add_prec, prec};
use super::elem::{exp, fsum, ln, sqrt};
use super::value::V;
use super::zeta::sum_accurately;
use crate::elefun::mpf_e;
use crate::mpf::MpError;
use num_traits::Zero;

/// `ctx.isnormal(z)`.
fn isnormal(z: &V) -> bool {
    match z {
        V::R(x) => !x.man.is_zero(),
        V::C((re, im)) => {
            if re.is_zero() {
                !im.man.is_zero()
            } else if im.is_zero() {
                !re.man.is_zero()
            } else {
                !re.man.is_zero() && !im.man.is_zero()
            }
        }
        _ => z.truthy(),
    }
}

/// `2*k*ctx.pi*ctx.j` with `2*k` an `int`.
fn pij(n: i64) -> V {
    V::int(2) * V::int(n) * V::pi() * V::j()
}

/// `_lambertw_special(ctx, z, k)`: zero, infinities and nan.
fn special(z: &V, k: i64) -> R<V> {
    if z.is_zero() {
        return Ok(if k == 0 { z.clone() } else { V::ninf() + z });
    }
    if z.eq(&V::inf()) {
        return Ok(if k == 0 { z.clone() } else { z + pij(k) });
    }
    if z.eq(&V::ninf()) {
        return Ok(-z + (V::int(2) * V::int(k) + 1) * V::pi() * V::j());
    }
    ln(z)
}

/// `ctx.mag(x) < -tol`.
fn below(x: &V, tol: i64) -> bool {
    x.magf() < -(tol as f64)
}

/// The series of Corless et al. in `p = sqrt(2*(e*z+1))` near the branch
/// point `-1/e`; `None` when `z` is not near it on this branch.
fn branch_series(z: &V, k: i64, tol: i64) -> R<Option<(V, bool)>> {
    let im = z.im_();
    if !(k == 0 || (k == -1 && im.gei(0)) || (k == 1 && im.lti(0))) {
        return Ok(None);
    }
    let delta = sum_accurately(|| Ok(vec![z.clone(), exp(&V::int(-1))?]))?;
    let cancellation =
        crate::mpf::precision(&-delta.mag().ok_or(Er::Mp(MpError::Value("OverflowError")))?)?;
    add_prec(cancellation);
    let e = V::R(mpf_e(prec(), RND));
    let mut p = sqrt(&(V::int(2) * (e * z + 1)))?;
    add_prec(-cancellation);
    let mut u = vec![V::int(-1).cv(), V::int(1).cv()];
    let mut a = vec![V::int(2).cv(), V::int(-1).cv()];
    if k != 0 {
        p = -p;
    }
    let mut s = V::zero();
    for l in 0..cancellation.max(2) as usize {
        if l >= u.len() {
            let prods: Vec<V> = (2..l).map(|j| &u[j] * &u[l + 1 - j]).collect();
            a.push(fsum(&prods));
            let n = |i: usize| V::int(i as i64);
            let t = (n(l - 1) * (u[l - 2].div(&n(2))? + a[l - 2].div(&n(4))?)).div(&n(l + 1))?;
            let ul = t - a[l].div(&n(2))? - u[l - 1].div(&n(l + 1))?;
            u.push(ul);
        }
        let term = &u[l] * p.pow(&V::int(l as i64))?;
        s = &s + &term;
        if below(&term, tol) {
            return Ok(Some((s, true)));
        }
    }
    add_prec(cancellation.div_euclid(2));
    Ok(Some((s, false)))
}

/// `_lambertw_series(ctx, z, k, tol)`: a rough approximation of
/// `W_k(z)` and whether it is already accurate. May raise `ctx.prec`
/// (near the branch point), as mpmath does.
fn series(z: &V, k: i64, tol: i64) -> R<(V, bool)> {
    let magz = z.mag().expect("normal");
    if -10 < magz && magz < 900 && -1000 < k && k < 1000 {
        if magz < 1
            && (z + V::f(0.36787944117144)).abs().lt(&V::f(0.05))
            && let Some(r) = branch_series(z, k, tol)?
        {
            return Ok(r);
        }
        if k == 0 || k == -1 {
            return Ok((approx::approx_hybrid(z, k)?, false));
        }
    }
    let (l1, l2);
    if k == 0 {
        if magz < -1 {
            return Ok((z * (1 - z), false));
        }
        l1 = ln(z)?;
        l2 = ln(&l1)?;
    } else if k == -1 && z.im_().is_zero() && V::f(-0.36787944117144).lt(&z.re_()) && z.re_().lti(0)
    {
        let l1 = ln(&-z)?;
        return Ok((&l1 - ln(&-&l1)?, false));
    } else {
        l1 = ln(z)? + V::cf(0.0, 2.0) * V::pi() * V::int(k);
        l2 = ln(&l1)?;
    }
    let a = &l1 - &l2 + l2.div(&l1)?;
    let b = (&l2 * (&l2 - 2)).div(&(V::int(2) * l1.pow(&V::int(2))?))?;
    Ok((a + b, false))
}

/// `ctx.lambertw(z, k)`.
pub(crate) fn lambertw(z: &V, k: i64) -> R<V> {
    let z = z.cv();
    if !isnormal(&z) {
        return special(&z, k);
    }
    let g = PrecGuard::new();
    let kmag = if k == 0 {
        1
    } else {
        64 - k.unsigned_abs().leading_zeros() as i64
    };
    add_prec(20 + kmag);
    let tol = prec() - 5;
    let (mut w, done) = series(&z, k, tol)?;
    if !done {
        // Halley iteration on w*exp(w) = z.
        let two = V::int(2).cv();
        for _ in 0..100 {
            let ew = exp(&w)?;
            let wew = &w * &ew;
            let wewz = &wew - &z;
            let corr = (&w + &two) * &wewz;
            let den = &wew + &ew - corr.div(&(&two * &w + &two))?;
            let wn = &w - wewz.div(&den)?;
            let done = (&wn - &w).magf() <= wn.magf() - tol as f64;
            w = wn;
            if done {
                break;
            }
        }
    }
    drop(g);
    Ok(w.pos())
}
