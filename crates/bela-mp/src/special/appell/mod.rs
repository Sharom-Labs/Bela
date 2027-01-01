//! The Appell function `ctx.appellf1(a, b1, b2, c, x, y)`: its power series
//! where that converges fast, also after a transformation of the arguments,
//! and the continuation of [`path`] elsewhere. Only where it is a polynomial,
//! or `c` a nonpositive integer, `ctx.hyper2d`
//! (`mpmath/functions/hypergeometric.py`) sums it as a series in `x` of `2F1`
//! series in `y`.

mod fixed;
mod path;

use self::path::{Arguments, continued};
use super::ctx::{Er, Kw, PrecGuard, R, add_prec, go_on, prec, set_prec};
use super::gammaprod::gammaprod;
use super::hyper::hyper;
use super::value::V;
use super::wrapped;
use crate::mpf::MpError;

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

/// `prefix*F1` at other arguments that is the same function.
struct Form {
    prefix: Vec<(V, V)>,
    f: Arguments,
}

fn largest(f: &Arguments) -> V {
    let (x, y) = (f.x.abs(), f.y.abs());
    if x.lt(&y) { y } else { x }
}

/// Whether the argument is on the cut from 1 to infinity.
fn on_cut(x: &V) -> bool {
    x.im().is_zero() && x.re().gti(1)
}

/// The five other forms of `F1` with a single term. They hold off the cuts.
fn forms(f: &Arguments) -> R<Vec<Form>> {
    let Arguments { a, b1, b2, c, x, y } = f;
    let (u, v) = (1 - x, 1 - y);
    let (ca, cb) = (c - a, c - b1 - b2);
    let (xu, yv) = ((-x).div(&u)?, (-y).div(&v)?);
    let (dx, dy) = ((y - x).div(&u)?, (x - y).div(&v)?);
    let form = |prefix: Vec<(V, V)>, [a, b1, b2, x, y]: [&V; 5]| Form {
        prefix,
        f: Arguments {
            a: a.clone(),
            b1: b1.clone(),
            b2: b2.clone(),
            c: c.clone(),
            x: x.clone(),
            y: y.clone(),
        },
    };
    Ok(vec![
        form(
            vec![(u.clone(), -b1), (v.clone(), -b2)],
            [&ca, b1, b2, &xu, &yv],
        ),
        form(vec![(u.clone(), -a)], [a, &cb, b2, &xu, &dx]),
        form(vec![(v.clone(), -a)], [a, b1, &cb, &dy, &yv]),
        form(
            vec![(u.clone(), &ca - b1), (v.clone(), -b2)],
            [&ca, &cb, b2, x, &dy],
        ),
        form(vec![(u, -b1), (v, &ca - b2)], [&ca, b1, &cb, &dx, y]),
    ])
}

/// One evaluation at the current precision.
fn once(f: &Arguments) -> R<V> {
    if !largest(f).le(&V::f(0.6)) && !on_cut(&f.x) && !on_cut(&f.y) {
        let mut best: Option<Form> = None;
        for form in forms(f)? {
            let bound = best.as_ref().map_or(V::f(0.75), |best| largest(&best.f));
            if largest(&form.f).lt(&bound) {
                best = Some(form);
            }
        }
        // The powers cost some terms of the series too.
        if let Some(Form { prefix, f: other }) = best
            && largest(&other).lt(&(largest(f) * V::f(0.9)))
        {
            let mut value = continued(&other)?;
            for (base, exponent) in prefix {
                value = value * base.pow(&exponent)?;
            }
            return Ok(value);
        }
    }
    continued(f)
}

/// The bits in which two values agree, relative to the second.
fn agreement(x: &V, y: &V) -> f64 {
    let difference = x - y;
    if difference.is_zero() {
        return f64::INFINITY;
    }
    y.magf_difference(&difference)
}

/// [`once`] with enough bits. A short evaluation shows how many are lost: its
/// error against the long one is the loss of both.
fn checked(f: &Arguments) -> R<V> {
    const SHORT: i64 = 34;
    let target = prec();
    let near = |x: &V| (-(1 - x).magf()).clamp(0.0, 2000.0) as i64;
    let close = near(&f.x).max(near(&f.y));
    let _g = PrecGuard::new();
    // `None` where the bits do not even tell the points on the way apart.
    let value = |bits: i64| -> R<Option<V>> {
        set_prec(bits);
        match once(f) {
            Ok(v) if v.isnan() || v.isinf() => Ok(None),
            Err(Er::NoConv(_) | Er::Mp(MpError::ZeroDivision)) => go_on().map(|()| None),
            value => value.map(Some),
        }
    };
    let mut short_bits = SHORT + close;
    let mut short = value(short_bits)?;
    let mut guard = 24 + close;
    for _ in 0..6 {
        let bits = target + guard;
        let long = value(bits)?;
        let lost = match (&short, &long) {
            (Some(short), Some(long)) => short_bits as f64 - agreement(short, long),
            _ => f64::INFINITY,
        };
        if lost + 6.0 <= guard as f64
            && let Some(long) = long
        {
            // An imaginary part below the error of the whole has no digit. On
            // the cuts the value is real where the residues cancel.
            let correct = bits as f64 - lost.max(0.0) - 6.0;
            let real = [&f.a, &f.b1, &f.b2, &f.c, &f.x, &f.y]
                .iter()
                .all(|v| v.im().is_zero());
            if real && long.im_().magf() < long.magf() - correct {
                return Ok(long.re_());
            }
            return Ok(long);
        }
        guard = if lost < short_bits as f64 - 8.0 {
            lost as i64 + 16
        } else {
            2 * guard + 64
        };
        (short, short_bits) = (long, bits);
    }
    Err(Er::NoConv("too much cancellation in the Appell function"))
}

/// `ctx.appellf1(a, b1, b2, c, x, y)`.
pub(crate) fn appellf1(a: &V, b1: &V, b2: &V, c: &V, x: &V, y: &V) -> R<V> {
    let (a, mut b1, mut b2, c, mut x, mut y) = (a.cv(), b1.cv(), b2.cv(), c.cv(), x.cv(), y.cv());
    let finite = [&a, &b1, &b2, &c, &x, &y]
        .iter()
        .all(|v| !v.isnan() && !v.isinf());
    wrapped(|| {
        if x.abs().gt(&y.abs()) {
            std::mem::swap(&mut x, &mut y);
            std::mem::swap(&mut b1, &mut b2);
        }
        let polynomial = a.isnpint() || b1.isnpint();
        if !polynomial && b2.isnpint() {
            std::mem::swap(&mut x, &mut y);
            std::mem::swap(&mut b1, &mut b2);
        } else if !polynomial && !c.isnpint() && finite {
            // At 1 the integral of the other factors, where it converges.
            if x.eq(&y) && (x.eqi(1) || x.is_zero()) {
                return hyper(&[a, &b1 + &b2], &[c], &x, &Kw::default());
            }
            for (x, y, b1, b2) in [(&x, &y, &b1, &b2), (&y, &x, &b2, &b1)] {
                if x.eqi(1) {
                    let left = &c - b1;
                    if !(&left - &a).re().gti(0) {
                        return Err(Er::NoConv("Appell function at a singular point"));
                    }
                    let ratio =
                        gammaprod(&[c.clone(), &left - &a], &[&c - &a, left.clone()], true)?;
                    let rest = hyper(&[a.clone(), b2.clone()], &[left], y, &Kw::default())?;
                    return Ok(ratio * rest);
                }
            }
            return checked(&Arguments { a, b1, b2, c, x, y });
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
        let mut stopped = None;
        let found = bela_par::work::limited(100, || stopped = Some(value()));
        assert!(found.is_none() && stopped.is_some_and(|value| value.is_err()));
        let finished = bela_par::work::limited(100_000_000, value);
        assert!(finished.is_some_and(|(value, used)| value.is_ok() && used > 100));
    }
}
