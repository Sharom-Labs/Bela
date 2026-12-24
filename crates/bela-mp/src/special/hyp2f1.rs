//! `ctx._hyp2f1` and `_hyp2f1_gosper`
//! (`mpmath/functions/hypergeometric.py`): the Gauss function by direct
//! summation, the `1/z`, `1-z` and `z/(z-1)` transformations, and
//! Gosper's recurrence on the rest of the unit circle.

use super::ctx::{Er, Kw, PrecGuard, R, add_prec, prec, set_prec};
use super::gammaprod::gammaprod;
use super::hyper::{hyper, hypsum_params};
use super::hypercomb::{hypercomb, term};
use super::hypsum::Param;
use super::value::V;

/// `ctx._hyp2f1(a_s, b_s, z)`.
pub(crate) fn hyp2f1(a_s: &[Param], b_s: &[Param], z: &V, kw: &Kw) -> R<V> {
    let (a, b) = (&a_s[0].0, &a_s[1].0);
    let c = &b_s[0].0;
    let npint_le = |x: &V, c: &V| x.isint() && c.le(x) && x.lei(0);
    if z.eqi(1) {
        let convergent = (c - a - b).re().gti(0);
        let finite = (a.isint() && a.lei(0)) || (b.isint() && b.lei(0));
        let zerodiv = c.isint() && c.lei(0) && !(npint_le(a, c) || npint_le(b, c));
        if (convergent || finite) && !zerodiv {
            return gammaprod(&[c.clone(), c - a - b], &[c - a, c - b], true);
        }
        // For real parameters the leading term, which has the factor
        // gamma(c)*gamma(a + b - c)/(gamma(a)*gamma(b)), or a logarithm for
        // `a + b = c`, gives the sign. (Close to 1 the function itself takes
        // a high precision.)
        let real = |x: &V| x.im().is_zero();
        if real(a) && real(b) && real(c) && !zerodiv {
            let leading = gammaprod(std::slice::from_ref(c), &[a.clone(), b.clone()], true)?;
            if leading.truthy() && !leading.isinf() {
                return Ok(leading * V::inf());
            }
        }
        let z1 = 1 - V::eps() * 2;
        return Ok(hyper(
            &[a.clone(), b.clone()],
            std::slice::from_ref(c),
            &z1,
            &Kw::default(),
        )? * V::inf());
    }
    if z.is_zero() {
        if c.truthy() || a.eqi(0) || b.eqi(0) {
            return Ok(1 + z);
        }
        return Ok(V::nan());
    }
    if c.isint() && c.lei(0) && !(npint_le(a, c) || npint_le(b, c)) {
        return Ok(V::inf());
    }
    let absz = z.abs();
    let poly = |x: &V| x.isint() && x.lei(0) && x.gei(-1000);
    if absz.le(&V::f(0.8)) || poly(a) || poly(b) {
        return hypsum_params(a_s, b_s, z, kw);
    }
    let g = PrecGuard::new();
    add_prec(10);
    let v = if absz.ge(&V::f(1.3)) {
        let h = |p: &[V]| -> R<Vec<_>> {
            let (a, b) = (&p[0], &p[1]);
            let t = V::q(1, 1) - c;
            let ab = a - b;
            let rz = V::int(1).div(z)?;
            Ok(vec![
                term(
                    vec![-z],
                    vec![-a],
                    vec![c.clone(), -&ab],
                    vec![b.clone(), c - a],
                    vec![a.clone(), &t + a],
                    vec![V::q(1, 1) + &ab],
                    rz.clone(),
                ),
                term(
                    vec![-z],
                    vec![-b],
                    vec![c.clone(), ab.clone()],
                    vec![a.clone(), c - b],
                    vec![b.clone(), &t + b],
                    vec![V::q(1, 1) - &ab],
                    rz,
                ),
            ])
        };
        hypercomb(h, &[a.clone(), b.clone()], kw)?
    } else if (1 - z).abs().le(&V::f(0.75)) {
        let h = |p: &[V]| -> R<Vec<_>> {
            let (a, b) = (&p[0], &p[1]);
            let t = c - a - b;
            let ca = c - a;
            let cb = c - b;
            let rz = 1 - z;
            Ok(vec![
                term(
                    vec![],
                    vec![],
                    vec![c.clone(), t.clone()],
                    vec![ca.clone(), cb.clone()],
                    vec![a.clone(), b.clone()],
                    vec![1 - &t],
                    rz.clone(),
                ),
                term(
                    vec![rz.clone()],
                    vec![t.clone()],
                    vec![c.clone(), a + b - c],
                    vec![a.clone(), b.clone()],
                    vec![ca, cb],
                    vec![1 + &t],
                    rz,
                ),
            ])
        };
        hypercomb(h, &[a.clone(), b.clone()], kw)?
    } else if z.div(&(z - 1))?.abs().le(&V::f(0.75)) {
        let zz = z.div(&(z - 1))?;
        let num = hyper(
            &[a.clone(), c - b],
            std::slice::from_ref(c),
            &zz,
            &Kw::default(),
        )?;
        num.div(&(1 - z).pow(a)?)?
    } else {
        gosper(a, b, c, z, kw)?
    };
    drop(g);
    Ok(v.pos())
}

/// `_hyp2f1_gosper(ctx, a, b, c, z)`.
fn gosper(a: &V, b: &V, c: &V, z0: &V, kw: &Kw) -> R<V> {
    let _g = PrecGuard::new();
    let orig = prec();
    let maxprec = kw.maxprec.unwrap_or(100 * orig);
    let mut extra: i64 = 10;
    loop {
        set_prec(orig + extra);
        let z = z0.cv();
        let mut d = V::zero();
        let mut e = V::one();
        let mut f = V::zero();
        let mut k: i64 = 0;
        let abz = a * b * &z;
        let ch = c * V::q(1, 2);
        let c1h = (c + 1) * V::q(1, 2);
        let nz = 1 - &z;
        let g = z.div(&nz)?;
        let abg = a * b * &g;
        let cba = c - b - a;
        let z2 = &z - 2;
        let tol = -(prec() as f64) - 10.0;
        let mut maxmag = f64::NEG_INFINITY;
        let f1 = loop {
            let kch = k + &ch;
            let num = (k + a) * (k + b) * &z;
            let den = 4 * V::int(k + 1) * &kch * (k + &c1h);
            let kakbz = num.div(&den)?;
            let d1 = &kakbz * (&e - (k + &cba) * &d * &g);
            let e1 = &kakbz * (&d * &abg + (k + c) * &e);
            let ft = (&d * (k * (&cba * &z + k * &z2 - c) - &abz)).div(&(2 * &kch * &nz))?;
            let f1 = &f + &e - ft;
            let m1 = f1.magf();
            if m1 > maxmag {
                maxmag = m1;
            }
            if (&f1 - &f).magf() < tol {
                break f1;
            }
            d = d1;
            e = e1;
            f = f1;
            k += 1;
        };
        let cancellation = maxmag - f1.magf();
        if cancellation < extra as f64 {
            return Ok(f1);
        }
        extra += cancellation as i64;
        if extra > maxprec {
            return Err(Er::NoConv(""));
        }
    }
}
