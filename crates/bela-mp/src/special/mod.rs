//! mpmath's special functions, as SymPy evaluates them: error functions,
//! exponential/trigonometric integrals, incomplete gamma and beta,
//! Fresnel integrals, generalized hypergeometric and Meijer G functions,
//! Appell F1, and polylogarithm-type zeta functions.
//!
//! A port of `mpmath/functions/{expintegrals,hypergeometric,zeta}.py` and
//! `mpmath/libmp/libhyper.py` (Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause), following mpmath 1.3.0 with its
//! pure-Python backend: every function takes the working precision
//! `prec` (mpmath's `mp.prec` at call time) and returns what mpmath
//! returns, bit for bit, including whether the value is an `mpf` or an
//! `mpc`.
//!
//! Errors: mpmath's `ValueError`, `ZeroDivisionError` and
//! `ComplexResult` map to [`MpError`]; `NoConvergence` is
//! [`NO_CONVERGENCE`] and `NotImplementedError` (cases mpmath handles
//! with numerical summation or quadrature that are not ported) is
//! [`NOT_IMPLEMENTED`].
//!
//! Not ported (they give [`NOT_IMPLEMENTED`] or [`NO_CONVERGENCE`]):
//! `nsum`/Euler-Maclaurin summation of `q+1Fq` for `1 <= |z| < 1.1`
//! (including `3F2` near `z = 1`), the Borel-sum quadrature for divergent
//! `pFq` with `p > q+1`, the Riemann-Siegel zeta for `|Im s| > 500*prec`,
//! and derivatives. mpmath's unbounded recursion in `gammainc` with a
//! negative lower bound ends in `ValueError("RecursionError")`.

mod appell;
mod arith;
mod bessel;
mod beta;
mod ctx;
pub use ctx::{replace_thread_prec, thread_prec};
mod eigen;
mod elem;
mod elem_extra;
mod elliptic;
mod erf;
mod expint;
mod expint_lib;
mod fresnel;
mod gammainc;
mod gammaprod;
mod hyp2f1;
mod hyp_euler;
mod hypasym;
mod hyper;
mod hypercomb;
mod hypq1fq;
mod hypsum;
mod hypsum_fixed;
pub mod jacobi_elliptic;
mod lambertw;
mod meijerg;
mod orthogonal;
mod owens_t;
mod polylog;
mod positive_series;
pub use positive_series::{ConditionedSeries, positive_2f1, positive_meijer_0f0};
mod trigint_lib;
mod value;
mod zeta;
mod zeta_lib;

use ctx::{Er, Kw, PrecGuard, R, add_prec, go_on, set_prec};
use value::V;

use crate::mpc::Mpc;
use crate::mpf::{MpError, MpResult, Mpf, ROUND_FAST, from_int, from_rational};

pub use erf::{mpf_erf, mpf_erfc};
pub use expint_lib::{mpc_e1, mpc_ei, mpf_e1, mpf_ei};
pub use trigint_lib::{mpf_ci, mpf_si};

/// An adaptive precision increase would require an astronomical allocation.
pub const MEMORY_ERROR: MpError = MpError::Value("MemoryError");

/// mpmath's `NoConvergence` raised without a message.
pub const NO_CONVERGENCE: MpError = MpError::NoConvergence("");
/// mpmath's `NotImplementedError`.
pub const NOT_IMPLEMENTED: MpError = MpError::Value("NotImplementedError");

/// An mpmath number: an `mpf` or an `mpc`, as mpmath returns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Num {
    R(Mpf),
    C(Mpc),
}

impl Num {
    fn v(&self) -> V {
        match self {
            Num::R(x) => V::R(x.clone()),
            Num::C(z) => V::C(z.clone()),
        }
    }
}

impl From<Mpf> for Num {
    fn from(x: Mpf) -> Num {
        Num::R(x)
    }
}

impl From<Mpc> for Num {
    fn from(z: Mpc) -> Num {
        Num::C(z)
    }
}

fn to_num(v: V, prec: i64) -> MpResult<Num> {
    Ok(match v {
        V::Z(n) => Num::R(from_int(n, 0, ROUND_FAST)),
        V::Q(p, q) => Num::R(from_rational(&p, &q, prec, ROUND_FAST)?),
        V::R(x) => Num::R(x),
        V::C(z) => Num::C(z),
    })
}

fn to_mp(e: Er) -> MpError {
    match e {
        Er::Mp(e) => e,
        Er::NoConv(message) => MpError::NoConvergence(message),
        Er::NotImpl => NOT_IMPLEMENTED,
    }
}

/// Runs `f` with `ctx.prec = prec` and converts the result.
fn at<F: FnOnce() -> R<V>>(prec: i64, f: F) -> MpResult<Num> {
    let _g = PrecGuard::new();
    set_prec(prec);
    to_num(f().map_err(to_mp)?, prec)
}

/// `defun_wrapped`: evaluate at `prec + 10`, then round with `+retval`.
fn wrapped<F: FnOnce() -> R<V>>(f: F) -> R<V> {
    go_on()?;
    let g = PrecGuard::new();
    add_prec(10);
    let v = f()?;
    drop(g);
    Ok(v.pos())
}

fn vs(xs: &[Num]) -> Vec<V> {
    xs.iter().map(Num::v).collect()
}

/// `mpmath.eig(A)` at `prec`: the eigenvalues and the matrix (rows of
/// entries) of right eigenvectors.
pub fn eig(a: &[Vec<Num>], prec: i64) -> MpResult<(Vec<Num>, Vec<Vec<Num>>)> {
    let _g = PrecGuard::new();
    set_prec(prec);
    let n = a.len();
    let mut m = eigen::Mat::zeros(n, n);
    for (i, row) in a.iter().enumerate() {
        for (j, x) in row.iter().enumerate() {
            m.set(i, j, x.v());
        }
    }
    let (e, er) = eigen::eig(&m).map_err(to_mp)?;
    let e = e
        .into_iter()
        .map(|v| to_num(v, prec))
        .collect::<MpResult<Vec<_>>>()?;
    let er = (0..er.rows)
        .map(|i| {
            (0..er.cols)
                .map(|j| to_num(er.get(i, j), prec))
                .collect::<MpResult<Vec<_>>>()
        })
        .collect::<MpResult<Vec<_>>>()?;
    Ok((e, er))
}

/// `mpmath.erf(z)`.
pub fn erf(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || erf::erf(&z.v()))
}

/// `mpmath.erfc(z)`.
pub fn erfc(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || erf::erfc(&z.v()))
}

/// Owen's T function `T(h, a)`, on a cut of `a` from the side that `atan(a)`
/// takes there.
pub fn owens_t(h: &Num, a: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || owens_t::owens_t(&h.v(), &a.v()))
}

/// [`owens_t`] with an error next to the size of the whole value, not of each part.
/// An error where too many digits cancel for that.
pub fn owens_t_quickly(h: &Num, a: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || owens_t::quickly(&h.v(), &a.v()))
}

/// `mpmath.erfi(z)`.
pub fn erfi(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || erf::erfi(&z.v()))
}

/// `mpmath.erfinv(x)`: real `-1 <= x <= 1` (a `ValueError` otherwise).
pub fn erfinv(x: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || erf::erfinv(&x.v()))
}

/// `mpmath.ei(z)`.
pub fn ei(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::ei(&z.v()))
}

/// `mpmath.e1(z)`.
pub fn e1(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::e1(&z.v()))
}

/// `mpmath.expint(n, z)`: `E_n(z)`.
pub fn expint(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::expint(&n.v(), &z.v()))
}

/// `mpmath.li(z, offset=offset)`.
pub fn li(z: &Num, offset: bool, prec: i64) -> MpResult<Num> {
    at(prec, || expint::li(&z.v(), offset))
}

/// `mpmath.ci(z)`.
pub fn ci(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::ci(&z.v()))
}

/// `mpmath.si(z)`.
pub fn si(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::si(&z.v()))
}

/// `mpmath.chi(z)`.
pub fn chi(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::chi(&z.v()))
}

/// `mpmath.shi(z)`.
pub fn shi(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || expint::shi(&z.v()))
}

/// `mpmath.fresnels(z)`.
pub fn fresnels(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || fresnel::fresnels(&z.v()))
}

/// `mpmath.fresnelc(z)`.
pub fn fresnelc(z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || fresnel::fresnelc(&z.v()))
}

/// `mpmath.gammainc(z, a, b, regularized)`: the integral of
/// `t**(z-1) exp(-t)` from `a` to `b`. `None` takes mpmath's defaults,
/// `a = 0` and `b = inf`; SymPy's `uppergamma(s, x)` is
/// `gammainc(s, Some(x), Some(inf))` and `lowergamma(s, x)` is
/// `gammainc(s, Some(0), Some(x))`.
pub fn gammainc(
    z: &Num,
    a: Option<&Num>,
    b: Option<&Num>,
    regularized: bool,
    prec: i64,
) -> MpResult<Num> {
    at(prec, || {
        let (a, b) = (a.map(Num::v), b.map(Num::v));
        gammainc::gammainc_v(&z.v(), a.as_ref(), b.as_ref(), regularized)
    })
}

/// `mpmath.hyper(a_s, b_s, z)`: the generalized hypergeometric function
/// `pFq`.
pub fn hyper(a_s: &[Num], b_s: &[Num], z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || {
        hyper::hyper(&vs(a_s), &vs(b_s), &z.v(), &Kw::default())
    })
}

/// `mpmath.meijerg([an, ap], [bm, bq], z, r)`: the Meijer G-function
/// (pass `r = 1` for the standard function).
pub fn meijerg(
    an: &[Num],
    ap: &[Num],
    bm: &[Num],
    bq: &[Num],
    z: &Num,
    r: &Num,
    prec: i64,
) -> MpResult<Num> {
    at(prec, || {
        meijerg::meijerg(&vs(an), &vs(ap), &vs(bm), &vs(bq), &z.v(), &r.v())
    })
}

/// `mpmath.appellf1(a, b1, b2, c, x, y)`.
pub fn appellf1(
    a: &Num,
    b1: &Num,
    b2: &Num,
    c: &Num,
    x: &Num,
    y: &Num,
    prec: i64,
) -> MpResult<Num> {
    at(prec, || {
        appell::appellf1(&a.v(), &b1.v(), &b2.v(), &c.v(), &x.v(), &y.v())
    })
}

/// `mpmath.betainc(a, b, x1, x2, regularized)`: the integral of
/// `t**(a-1) (1-t)**(b-1)` from `x1` to `x2`.
pub fn betainc(
    a: &Num,
    b: &Num,
    x1: &Num,
    x2: &Num,
    regularized: bool,
    prec: i64,
) -> MpResult<Num> {
    at(prec, || {
        beta::betainc(&a.v(), &b.v(), &x1.v(), &x2.v(), regularized)
    })
}

/// `mpmath.zeta(s, a)`: the Riemann (`a = 1`) or Hurwitz zeta function.
pub fn zeta(s: &Num, a: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || zeta::zeta(&s.v(), &a.v()))
}

/// `mpmath.zeta(s, a, derivative)`.
pub fn zeta_derivative(s: &Num, a: &Num, derivative: i64, prec: i64) -> MpResult<Num> {
    at(prec, || zeta::zeta_derivative(&s.v(), &a.v(), derivative))
}

/// SymPy's `polygamma._eval_evalf` for an order `s` that is not a
/// nonnegative integer, inside its `workprec(prec)`: `(zeta(s+1, z, 1) +
/// (euler + digamma(-s))*zeta(s+1, z))*rgamma(-s)`.
pub fn polygamma_general(s: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || {
        let (s, z) = (s.v(), z.v());
        let s1 = &s + 1;
        let zt = zeta::zeta_derivative(&s1, &z, 0)?;
        let dzt = zeta::zeta_derivative(&s1, &z, 1)?;
        let ms = elem::fneg_exact(&s);
        let c = V::euler() + elem::digamma(&ms)?;
        Ok((dzt + c * zt) * elem::rgamma(&ms)?)
    })
}

/// `mpmath.altzeta(s)`: the Dirichlet eta function (SymPy's
/// `dirichlet_eta`).
pub fn altzeta(s: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || zeta::altzeta(&s.v()))
}

/// `mpmath.polylog(s, z)`.
pub fn polylog(s: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || polylog::polylog(&s.v(), &z.v()))
}

/// `mpmath.lerchphi(z, s, a)`: the Lerch transcendent.
pub fn lerchphi(z: &Num, s: &Num, a: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || polylog::lerchphi(&z.v(), &s.v(), &a.v()))
}

/// `mpmath.stieltjes(n, a)`: the generalized Stieltjes constants. Like
/// mpmath, values for `a = 1` are cached process-wide and a value cached
/// at a higher precision is reused.
pub fn stieltjes(n: &Num, a: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || polylog::stieltjes(&n.v(), &a.v()))
}

/// `mpmath.lambertw(z, k)`.
pub fn lambertw(z: &Num, k: i64, prec: i64) -> MpResult<Num> {
    at(prec, || lambertw::lambertw(&z.v(), k))
}

/// `mpmath.legendre(n, x)`: the Legendre function of any degree.
pub fn legendre(n: &Num, x: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || wrapped(|| orthogonal::legendre(&n.v(), &x.v())))
}

/// `mpmath.legenp(n, m, z)` (type 2): the associated Legendre function of
/// the first kind.
pub fn legenp(n: &Num, m: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || orthogonal::legenp(&n.v(), &m.v(), &z.v()))
}

/// `mpmath.hermite(n, z)`: the Hermite function of any degree.
pub fn hermite(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || orthogonal::hermite(&n.v(), &z.v()))
}

/// `mpmath.chebyt(n, x)`: the Chebyshev function of the first kind.
pub fn chebyt(n: &Num, x: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || wrapped(|| orthogonal::chebyt(&n.v(), &x.v())))
}

/// `mpmath.chebyu(n, x)`: the Chebyshev function of the second kind.
pub fn chebyu(n: &Num, x: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || wrapped(|| orthogonal::chebyu(&n.v(), &x.v())))
}

/// `mpmath.gegenbauer(n, a, z)`.
pub fn gegenbauer(n: &Num, a: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || {
        wrapped(|| orthogonal::gegenbauer(&n.v(), &a.v(), &z.v()))
    })
}

/// `mpmath.jacobi(n, a, b, x)`.
pub fn jacobi(n: &Num, a: &Num, b: &Num, x: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || {
        wrapped(|| orthogonal::jacobi(&n.v(), &a.v(), &b.v(), &x.v()))
    })
}

/// `mpmath.besselj(n, z)`.
pub fn besselj(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::besselj(&n.v(), &z.v()))
}

/// `mpmath.bessely(n, z)`.
pub fn bessely(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::bessely(&n.v(), &z.v()))
}

/// `mpmath.besseli(n, z)`.
pub fn besseli(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::besseli(&n.v(), &z.v()))
}

/// `mpmath.besselk(n, z)`.
pub fn besselk(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::besselk(&n.v(), &z.v()))
}

/// `mpmath.hankel1(n, z)`.
pub fn hankel1(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::hankel(1, &n.v(), &z.v()))
}

/// `mpmath.hankel2(n, z)`.
pub fn hankel2(n: &Num, z: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::hankel(2, &n.v(), &z.v()))
}

/// `mpmath.airyai(z, derivative)` (`derivative` 0 or 1).
pub fn airyai(z: &Num, derivative: u32, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::airyai(&z.v(), derivative))
}

/// `mpmath.airybi(z, derivative)` (`derivative` 0 or 1).
pub fn airybi(z: &Num, derivative: u32, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::airybi(&z.v(), derivative))
}

/// `mpmath.besseljzero(v, m)`: the `m`-th positive zero of `J_v`.
pub fn besseljzero(v: &Num, m: u64, prec: i64) -> MpResult<Num> {
    at(prec, || bessel::besseljzero(&v.v(), m))
}

/// `mpmath.ellipk(m)`.
pub fn ellipk(m: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || elliptic::ellipk(&m.v()))
}

/// `mpmath.ellipf(phi, m)`.
pub fn ellipf(phi: &Num, m: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || elliptic::ellipf(&phi.v(), &m.v()))
}

/// `mpmath.ellipe(m)` (`phi = None`) or `mpmath.ellipe(phi, m)`.
pub fn ellipe(phi: Option<&Num>, m: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || elliptic::ellipe(phi.map(Num::v).as_ref(), &m.v()))
}

/// `mpmath.ellippi(n, m)` (`phi = None`) or `mpmath.ellippi(n, phi, m)`.
pub fn ellippi(n: &Num, phi: Option<&Num>, m: &Num, prec: i64) -> MpResult<Num> {
    at(prec, || {
        elliptic::ellippi(&n.v(), phi.map(Num::v).as_ref(), &m.v())
    })
}
