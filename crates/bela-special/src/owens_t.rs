//! Owen's T function `owens_t(h, a)`, `integral(exp(-h**2*(1 + t**2)/2)/(1 +
//! t**2), (t, 0, a))/(2*pi)`. It is even in `h` and odd in `a`. Its cuts are those
//! of `atan(a)`, from `I` to `I*oo` and from `-I` to `-I*oo`, and it takes the same
//! side there as `atan`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_core::assume::{Fact, ask};
use bela_core::build::func_util::{is_int_one, is_nan, is_oo, is_sp};
use bela_core::{Context, Expr, Func, Special};

fn is(x: &Expr, fact: Fact) -> bool {
    ask(x, fact) == Some(true)
}

/// `h/sqrt(2)`.
fn reduced(c: &Context, h: &Expr) -> Expr {
    c.div_(h, &c.sqrt1(&c.int(2)))
}

pub(crate) fn value(c: &Context, h: &Expr, a: &Expr) -> Option<Expr> {
    if [h, a]
        .iter()
        .any(|x| is_nan(x) || is_sp(x, Special::ComplexInfinity))
    {
        return Some(c.nan());
    }
    if a.is_zero() {
        return Some(c.zero());
    }
    if c.could_extract_minus_sign(a) {
        return Some(c.neg_(&c.sf2(Func::OwensT, h, &c.neg_(a))));
    }
    if c.could_extract_minus_sign(h) {
        return Some(c.sf2(Func::OwensT, &c.neg_(h), a));
    }
    if h.is_zero() {
        return Some(c.div_(&c.sf1(Func::Atan, a), &c.m2(&c.int(2), &c.pi_())));
    }
    if is_oo(h) {
        return is(a, Fact::ExtendedReal).then(|| c.zero());
    }
    let tail = |h: &Expr| c.sf1(Func::Erfc, &reduced(c, h));
    if is_int_one(a) {
        let tail = tail(h);
        let other = c.sub_(&c.int(2), &tail);
        return Some(c.div_(&c.m2(&tail, &other), &c.int(8)));
    }
    if is_oo(a) {
        let real = is(h, Fact::ExtendedReal);
        return real.then(|| c.div_(&tail(&c.sf1(Func::Abs, h)), &c.int(4)));
    }
    // Up a cut, where it converges for a negative `h**2`.
    if is_oo(&c.neg_(&c.m2(&c.i_unit(), a))) && is(h, Fact::Imaginary) {
        let turned = c.sf1(Func::Erfi, &reduced(c, &c.sf1(Func::Abs, h)));
        return Some(c.div_(&c.a2(&c.one(), &c.m2(&c.i_unit(), &turned)), &c.int(4)));
    }
    if *a == c.i_unit() && is(h, Fact::Finite) {
        return Some(c.m2(a, &c.oo()));
    }
    None
}

pub(crate) fn fdiff(c: &Context, h: &Expr, a: &Expr, i: usize) -> Option<Expr> {
    let twice_pi = c.m2(&c.int(2), &c.pi_());
    let normal = |square: &Expr| c.exp1(&c.div_(square, &c.int(-2)));
    Some(if i == 0 {
        // -exp(-h**2/2)*erf(a*h/sqrt(2))/(2*sqrt(2*pi))
        let erf = c.sf1(Func::Erf, &reduced(c, &c.m2(a, h)));
        let below = c.m2(&c.int(-2), &c.sqrt1(&twice_pi));
        c.div_(&c.m2(&normal(&c.sqr(h)), &erf), &below)
    } else {
        // exp(-h**2*(1 + a**2)/2)/(2*pi*(1 + a**2))
        let sum = c.a2(&c.one(), &c.sqr(a));
        c.div_(&normal(&c.m2(&c.sqr(h), &sum)), &c.m2(&twice_pi, &sum))
    })
}

/// The two sides of a cut are conjugate to each other, and the function takes the
/// right one of `I*b` and the left one of `-I*b`.
pub(crate) fn conjugate(c: &Context, h: &Expr, a: &Expr) -> Option<Expr> {
    let off_the_cuts = is(a, Fact::ExtendedReal) || ask(a, Fact::Imaginary) == Some(false);
    off_the_cuts.then(|| c.sf2(Func::OwensT, &c.conjugate_(h), &c.conjugate_(a)))
}

pub(crate) fn fact(h: &Expr, a: &Expr, fact: Fact) -> Option<Option<bool>> {
    use Fact::*;
    let real = is(a, ExtendedReal) && is(h, ExtendedReal) || is(a, Real) && is(h, Imaginary);
    Some(match fact {
        Real | ExtendedReal | Finite | Complex => real.then_some(true),
        Zero if is(a, Zero) => Some(true),
        // The sign of `a`, except for an infinite `h`.
        Zero if real && is(h, Finite) => ask(a, Zero),
        Positive | ExtendedPositive if real && is(h, Finite) => ask(a, ExtendedPositive),
        Negative | ExtendedNegative if real && is(h, Finite) => ask(a, ExtendedNegative),
        _ => return None,
    })
}
