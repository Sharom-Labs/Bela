//! mpmath context functions on Python-level numbers: the
//! `_wrap_libmp_function` wrappers (`ctx.exp.clone()`, `ctx.gamma`, ...), which
//! evaluate at `ctx.prec` with `round_nearest` and fall back from `mpf` to
//! `mpc` on `ComplexResult`, plus `fsum`, `fprod`, `power`, `sign` and the
//! other small helpers of `ctx_mp.py` and `ctx_base.py`.

use num_traits::Zero;

use super::ctx::{R, RND, go_on, prec};
use super::value::V;
use crate::elefun::*;
use crate::gammazeta::*;
use crate::mpc::*;
use crate::mpf::*;

type MpfF = fn(&Mpf, i64, Rnd) -> MpResult<Mpf>;
type MpcF = fn(&Mpc, i64, Rnd) -> MpResult<Mpc>;

/// `_wrap_libmp_function(mpf_f, mpc_f)(x)`.
pub(crate) fn wrap(x: &V, f: MpfF, g: MpcF) -> R<V> {
    let p = prec();
    go_on()?;
    match x.cv() {
        V::R(a) => match f(&a, p, RND) {
            Ok(v) => Ok(V::R(v)),
            Err(MpError::ComplexResult) => Ok(V::C(g(&(a, Mpf::zero()), p, RND)?)),
            Err(e) => Err(e.into()),
        },
        V::C(z) => Ok(V::C(g(&z, p, RND)?)),
        _ => unreachable!(),
    }
}

fn ok_f(f: fn(&Mpf, i64, Rnd) -> Mpf) -> impl Fn(&Mpf, i64, Rnd) -> MpResult<Mpf> {
    move |x, p, r| Ok(f(x, p, r))
}

macro_rules! wrapped {
    ($name:ident, $f:expr, $g:expr) => {
        pub(crate) fn $name(x: &V) -> R<V> {
            fn f(x: &Mpf, p: i64, r: Rnd) -> MpResult<Mpf> {
                #[allow(clippy::redundant_closure_call)]
                ($f)(x, p, r)
            }
            fn g(z: &Mpc, p: i64, r: Rnd) -> MpResult<Mpc> {
                #[allow(clippy::redundant_closure_call)]
                ($g)(z, p, r)
            }
            wrap(x, f, g)
        }
    };
}

wrapped!(exp, |x, p, r| ok_f(mpf_exp)(x, p, r), |z, p, r| Ok(
    mpc_exp(z, p, r)
));
wrapped!(ln, mpf_log, mpc_log);
wrapped!(sqrt, mpf_sqrt, mpc_sqrt);
wrapped!(sin, |x, p, r| ok_f(mpf_sin)(x, p, r), |z, p, r| Ok(
    mpc_sin(z, p, r)
));
wrapped!(sinpi, |x, p, r| ok_f(mpf_sin_pi)(x, p, r), |z, p, r| Ok(
    mpc_sin_pi(z, p, r)
));
wrapped!(cospi, |x, p, r| ok_f(mpf_cos_pi)(x, p, r), |z, p, r| Ok(
    mpc_cos_pi(z, p, r)
));
wrapped!(expj, |_, _, _| Err(MpError::ComplexResult), |z, p, r| Ok(
    mpc_expj(z, p, r)
));
wrapped!(expjpi, |_, _, _| Err(MpError::ComplexResult), |z, p, r| Ok(
    mpc_expjpi(z, p, r)
));
wrapped!(atan, |x, p, r| ok_f(mpf_atan)(x, p, r), mpc_atan);
wrapped!(gamma, mpf_gamma, mpc_gamma);
wrapped!(rgamma, mpf_rgamma, mpc_rgamma);
wrapped!(digamma, mpf_psi0, mpc_psi0);
wrapped!(fac, mpf_factorial, mpc_factorial);
wrapped!(harmonic, mpf_harmonic, mpc_harmonic);

/// `mpc_expjpi(z, prec, rnd)` (libmpc).
pub(crate) fn mpc_expjpi(z: &Mpc, prec: i64, rnd: Rnd) -> Mpc {
    let (re, im) = z;
    if im.is_zero() {
        return mpf_cos_sin_pi(re, prec, rnd);
    }
    let mut wp = prec + 10;
    if !im.man.is_zero() {
        wp += match crate::mpf::precision(
            &(im.exp.clone() + im.bc).max(crate::exponent::Exponent::ZERO),
        ) {
            Ok(p) => p,
            Err(e) => {
                let v = crate::mpf::finish(Err(e));
                return (v.clone(), v);
            }
        };
    }
    let im = mpf_neg(
        &mpf_mul(&mpf_pi(wp, ROUND_FAST), im, wp, ROUND_FAST),
        0,
        ROUND_FAST,
    );
    if re.is_zero() {
        return (mpf_exp(&im, prec, rnd), Mpf::zero());
    }
    let ey = mpf_exp(&im, prec + 10, ROUND_FAST);
    let (c, s) = mpf_cos_sin_pi(re, prec + 10, ROUND_FAST);
    (mpf_mul(&ey, &c, prec, rnd), mpf_mul(&ey, &s, prec, rnd))
}

/// `ctx.power(x, y)`: `convert(x) ** convert(y)`.
pub(crate) fn power(x: &V, y: &V) -> R<V> {
    x.cv().pow(&y.cv())
}

/// `ctx.fsum(terms)`.
pub(crate) fn fsum(terms: &[V]) -> V {
    let mut re = Vec::new();
    let mut im = Vec::new();
    let mut cplx = false;
    for t in terms {
        match t.cv() {
            V::R(x) => re.push(x),
            V::C((a, b)) => {
                re.push(a);
                im.push(b);
                cplx = true;
            }
            _ => unreachable!(),
        }
    }
    let s = mpf_sum(&re, prec(), RND, false);
    if cplx {
        V::C((s, mpf_sum(&im, prec(), RND, false)))
    } else {
        V::R(s)
    }
}

/// `ctx.fprod(factors)`.
pub(crate) fn fprod(factors: &[V]) -> V {
    let mut v = V::one();
    for f in factors {
        v = &v * f;
    }
    v.pos()
}

/// `ctx.sign(x)`.
pub(crate) fn sign(x: &V) -> R<V> {
    let x = x.cv();
    if x.is_zero() || x.isnan() {
        return Ok(x);
    }
    if x.is_real_type() {
        return Ok(if x.gti(0) { V::one() } else { -V::one() });
    }
    x.div(&x.abs())
}

/// `ctx.ldexp(x, n)`.
pub(crate) fn ldexp(x: &V, n: i64) -> V {
    V::R(mpf_shift(&x.mpf().expect("real"), n))
}

/// `ctx.fmul(x, y, prec=p)`; `p == 0` is `exact=True`.
pub(crate) fn fmul(x: &V, y: &V, p: i64) -> V {
    let rnd = if p == 0 { Rnd::Floor } else { RND };
    match (x.cv(), y.cv()) {
        (V::R(a), V::R(b)) => V::R(mpf_mul(&a, &b, p, rnd)),
        (V::R(a), V::C(b)) | (V::C(b), V::R(a)) => V::C(mpc_mul_mpf(&b, &a, p, rnd)),
        (V::C(a), V::C(b)) => V::C(mpc_mul(&a, &b, p, rnd)),
        _ => unreachable!(),
    }
}

/// `ctx.fadd(x, y, prec=p)`.
pub(crate) fn fadd(x: &V, y: &V, p: i64) -> V {
    match (x.cv(), y.cv()) {
        (V::R(a), V::R(b)) => V::R(mpf_add(&a, &b, p, RND)),
        (V::R(a), V::C(b)) | (V::C(b), V::R(a)) => V::C(mpc_add_mpf(&b, &a, p, RND)),
        (V::C(a), V::C(b)) => V::C(mpc_add(&a, &b, p, RND)),
        _ => unreachable!(),
    }
}

/// `ctx.fdiv(x, y, prec=p)`.
pub(crate) fn fdiv(x: &V, y: &V, p: i64) -> R<V> {
    Ok(match (x.cv(), y.cv()) {
        (V::R(a), V::R(b)) => V::R(mpf_div(&a, &b, p, RND)?),
        (V::R(a), V::C(b)) => V::C(mpc_div(&(a, Mpf::zero()), &b, p, RND)?),
        (V::C(a), V::R(b)) => V::C(mpc_div_mpf(&a, &b, p, RND)?),
        (V::C(a), V::C(b)) => V::C(mpc_div(&a, &b, p, RND)?),
        _ => unreachable!(),
    })
}

/// `ctx.fneg(x, exact=True)`.
pub(crate) fn fneg_exact(x: &V) -> V {
    match x.cv() {
        V::R(a) => V::R(mpf_neg(&a, 0, RND)),
        V::C(z) => V::C(mpc_neg(&z, 0, RND)),
        _ => unreachable!(),
    }
}

/// `ctx.square_exp_arg(z, mult, reciprocal)`.
pub(crate) fn square_exp_arg(z: &V, mult: i64, reciprocal: bool) -> R<V> {
    let p = prec() * 4 + 20;
    let mut z2 = fmul(z, z, p);
    if reciprocal {
        z2 = fdiv(&V::one(), &z2, p)?;
    }
    if mult != 1 {
        z2 = fmul(&z2, &V::int(mult), 0);
    }
    Ok(z2)
}

/// `ctx.nthroot`-free `ctx.bernoulli(n)`.
pub(crate) fn bernoulli(n: i64) -> R<V> {
    Ok(V::R(mpf_bernoulli(n, prec(), Some(RND))?))
}
