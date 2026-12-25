//! The Appell function `ctx.appellf1(a, b1, b2, c, x, y)`
//! (`mpmath/functions/hypergeometric.py`), summed by `ctx.hyper2d` as a
//! series in `x` of `2F1` series in `y`.

use super::ctx::{Er, Kw, PrecGuard, R, add_prec, prec, value_err};
use super::hyper::hyper;
use super::value::V;
use super::wrapped;

/// `ctx.hyper2d({'m+n': [a], 'm': [b1], 'n': [b2]}, {'m+n': [c]}, x, y)`.
fn hyper2d_f1(a: &V, b1: &V, b2: &V, c: &V, x: &V, y: &V) -> R<V> {
    let (x, y) = (x.cv(), y.cv());
    let (a, b1, b2, c) = (a.cv(), b1.cv(), b2.cv(), c.cv());
    let mut s = V::int(0);
    let mut outer = V::one();
    let mut m = V::zero();
    let mut ok_count = 0;
    let maxterms = 20 * prec();
    let _g = PrecGuard::new();
    add_prec(10);
    let tol = V::eps().pos();
    loop {
        let am = &a + &m;
        let cm = &c + &m;
        let inner_a = vec![b2.clone(), am.clone()];
        let inner_b = vec![cm.clone()];
        let outer_a = [&b1 + &m, am];
        let outer_b = [cm];
        let kw = Kw {
            zeroprec: Some(prec()),
            ..Kw::default()
        };
        let inner = hyper(&inner_a, &inner_b, &(1 * &y), &kw)?;
        let t = &outer * &inner * 1;
        if t.abs().lt(&tol) {
            ok_count += 1;
        } else {
            ok_count = 0;
        }
        if ok_count >= 3 || outer.is_zero() {
            break;
        }
        s = &s + &t;
        for v in &outer_a {
            outer = &outer * v;
        }
        for v in &outer_b {
            outer = outer.div(v)?;
        }
        m = &m + 1;
        outer = (&outer * &x).div(&m)?;
        if m.gti(maxterms) {
            return Err(Er::NoConv("maxterms exceeded in hyper2d"));
        }
    }
    drop(_g);
    Ok(s.pos())
}

/// Sum by total degree in the open bidisk. If h_n is the coefficient of
/// t^n in (1-x*t)^(-b1)*(1-y*t)^(-b2), then
/// n*h_n = ((n-1)*(x+y)+b1*x+b2*y)*h_(n-1)
///         - (n-2+b1+b2)*x*y*h_(n-2).
/// This avoids evaluating a fresh 2F1 at every outer-series term.
fn disk_f1(a: &V, b1: &V, b2: &V, c: &V, x: &V, y: &V) -> R<V> {
    let maxterms = 20 * prec();
    let g = PrecGuard::new();
    add_prec(30);
    let tol = V::eps().pos();
    let xy = x * y;
    let sumxy = x + y;
    let linear = b1 * x + b2 * y;
    let bs = b1 + b2;
    let mut previous = V::one();
    let mut older = V::zero();
    let mut factor = V::one();
    let mut sum = V::one();
    let mut small = 0;
    for n in 1..=maxterms {
        let hn = ((&sumxy * (n - 1) + &linear) * &previous - (&bs + (n - 2)) * &xy * &older)
            .div(&V::int(n))?;
        factor = (&factor * (a + (n - 1))).div(&(c + (n - 1)))?;
        let term = &factor * &hn;
        sum = &sum + &term;
        small = if term.abs().lt(&tol) { small + 1 } else { 0 };
        if small >= 3 {
            drop(g);
            return Ok(sum.pos());
        }
        older = previous;
        previous = hn;
    }
    Err(Er::NoConv("maxterms exceeded in Appell bidisk"))
}

/// `ctx.appellf1(a, b1, b2, c, x, y)`.
pub(crate) fn appellf1(a: &V, b1: &V, b2: &V, c: &V, x: &V, y: &V) -> R<V> {
    let (a, mut b1, mut b2, c, mut x, mut y) = (a.cv(), b1.cv(), b2.cv(), c.cv(), x.cv(), y.cv());
    wrapped(|| {
        if !c.isnpint() && x.abs().lt(&V::f(0.75)) && y.abs().lt(&V::f(0.75)) {
            return disk_f1(&a, &b1, &b2, &c, &x, &y);
        }
        if x.abs().gt(&y.abs()) {
            std::mem::swap(&mut x, &mut y);
            std::mem::swap(&mut b1, &mut b2);
        }
        let ok = |x: &V| x.abs().lt(&V::f(0.99));
        if a.isnpint() || b1.isnpint() {
        } else if b2.isnpint() {
            std::mem::swap(&mut x, &mut y);
            std::mem::swap(&mut b1, &mut b2);
        } else if !ok(&x) {
            let u1 = (&x - &y).div(&(&x - 1))?;
            if !ok(&u1) {
                return value_err("Analytic continuation not implemented");
            }
            let f = (1 - &x).pow(&-&b1)? * (1 - &y).pow(&(&c - &a - &b2))?;
            return Ok(f * appellf1(&(&c - &a), &b1, &(&c - &b1 - &b2), &c, &u1, &y)?);
        }
        hyper2d_f1(&a, &b1, &b2, &c, &x, &y)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Close to 1 every term is a series of many terms itself.
    #[test]
    fn a_work_limit_ends_the_double_series() {
        let half = V::q(1, 2);
        let value = || {
            appellf1(
                &half,
                &half,
                &half,
                &V::q(7, 3),
                &V::q(24, 25),
                &V::q(19, 20),
            )
        };
        let (stopped, used) = bela_par::work::limited(100, value);
        assert!(stopped.is_err() && used.is_none());
        let (finished, used) = bela_par::work::limited(100_000_000, value);
        assert!(finished.is_ok() && used.is_some_and(|used| used > 100));
    }
}
