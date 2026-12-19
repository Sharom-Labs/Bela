//! mpmath's context-level gamma functions (`mpmath.gamma`, `loggamma`,
//! `factorial`, `psi`, `zeta` for integers, and `gammaprod` with its users
//! `binomial`, `rf` and `ff` from mpmath/functions/factorials.py), on top
//! of bela-mp's `libmp` ports. Arithmetic follows mpmath's `mpf`/`mpc`
//! operators at the context precision, rounding to nearest.

use crate::gammazeta as gz;
use crate::mpc::{self as mc, Mpc};
use crate::mpf::{self as mp, MpError, MpResult, Mpf};

use super::{MpNum, wrapped};

const RND: crate::mpf::Rnd = crate::mpf::Rnd::Nearest;

fn czero(m: &Mpf) -> Mpc {
    (m.clone(), Mpf::zero())
}

/// `x * y` (mpmath's `__mul__`).
fn mul(x: &MpNum, y: &MpNum, prec: i64) -> MpNum {
    match (x, y) {
        (MpNum::R(a), MpNum::R(b)) => MpNum::R(mp::mpf_mul(a, b, prec, RND)),
        (MpNum::R(a), MpNum::C(z)) | (MpNum::C(z), MpNum::R(a)) => {
            MpNum::C(mc::mpc_mul_mpf(z, a, prec, RND))
        }
        (MpNum::C(z), MpNum::C(w)) => MpNum::C(mc::mpc_mul(z, w, prec, RND)),
    }
}

/// `x / y` (mpmath's `__div__`).
fn div(x: &MpNum, y: &MpNum, prec: i64) -> MpResult<MpNum> {
    Ok(match (x, y) {
        (MpNum::R(a), MpNum::R(b)) => MpNum::R(mp::mpf_div(a, b, prec, RND)?),
        (MpNum::R(a), MpNum::C(w)) => MpNum::C(mc::mpc_mpf_div(a, w, prec, RND)?),
        (MpNum::C(z), MpNum::R(b)) => MpNum::C(mc::mpc_div_mpf(z, b, prec, RND)?),
        (MpNum::C(z), MpNum::C(w)) => MpNum::C(mc::mpc_div(z, w, prec, RND)?),
    })
}

/// `x + y` and `x - y` (also `fadd`/`fsub` at an explicit precision).
fn add(x: &MpNum, y: &MpNum, prec: i64, sub: bool) -> MpNum {
    match (x, y) {
        (MpNum::R(a), MpNum::R(b)) => MpNum::R(if sub {
            mp::mpf_sub(a, b, prec, RND)
        } else {
            mp::mpf_add(a, b, prec, RND)
        }),
        (MpNum::R(a), MpNum::C(w)) => MpNum::C(if sub {
            mc::mpc_sub(&czero(a), w, prec, RND)
        } else {
            mc::mpc_add_mpf(w, a, prec, RND)
        }),
        (MpNum::C(z), MpNum::R(b)) => MpNum::C(if sub {
            mc::mpc_sub_mpf(z, b, prec, RND)
        } else {
            mc::mpc_add_mpf(z, b, prec, RND)
        }),
        (MpNum::C(z), MpNum::C(w)) => MpNum::C(if sub {
            mc::mpc_sub(z, w, prec, RND)
        } else {
            mc::mpc_add(z, w, prec, RND)
        }),
    }
}

fn one() -> MpNum {
    MpNum::R(Mpf::one())
}

/// `ctx.isnpint(x)`: a nonpositive integer.
fn isnpint(x: &MpNum) -> bool {
    let re = match x {
        MpNum::R(m) => m,
        MpNum::C((re, im)) => {
            if !im.is_zero() {
                return false;
            }
            re
        }
    };
    re.is_zero() || (re.sign == 1 && re.exp.clone() >= 0 && !re.man.is_zero_int())
}

/// `ctx.isint(x)`: integer-valued.
fn isint(x: &MpNum) -> bool {
    let re = match x {
        MpNum::R(m) => m,
        MpNum::C((re, im)) => {
            if !im.is_zero() {
                return false;
            }
            re
        }
    };
    re.is_zero() || (!re.man.is_zero_int() && re.exp.clone() >= 0)
}

trait ZeroInt {
    fn is_zero_int(&self) -> bool;
}

impl ZeroInt for crate::int::Int {
    fn is_zero_int(&self) -> bool {
        num_traits::Zero::is_zero(self)
    }
}

/// `ctx.gamma(x)` at precision `prec`.
pub fn gamma(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    wrapped(x, prec, gz::mpf_gamma, gz::mpc_gamma)
}

/// `(-1)**x` for an integer-valued `x`.
fn neg_one_pow(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    match x {
        MpNum::R(m) => match crate::elefun::mpf_pow(&Mpf::none(), m, prec, RND) {
            Ok(v) => Ok(MpNum::R(v)),
            Err(mp::MpError::ComplexResult) => Ok(MpNum::C(mc::mpc_pow(
                &czero(&Mpf::none()),
                &czero(m),
                prec,
                RND,
            )?)),
            Err(e) => Err(e),
        },
        MpNum::C(z) => Ok(MpNum::C(mc::mpc_pow(&czero(&Mpf::none()), z, prec, RND)?)),
    }
}

/// `gammaprod(a, b)`: `prod(gamma(a)) / prod(gamma(b))`, with poles
/// cancelled in pairs.
pub fn gammaprod(a: Vec<MpNum>, b: Vec<MpNum>, prec: i64) -> MpResult<MpNum> {
    let (mut poles_num, regular_num): (Vec<MpNum>, Vec<MpNum>) = a.into_iter().partition(isnpint);
    let (mut poles_den, regular_den): (Vec<MpNum>, Vec<MpNum>) = b.into_iter().partition(isnpint);
    if poles_num.len() < poles_den.len() {
        return Ok(MpNum::R(Mpf::zero()));
    }
    if poles_num.len() > poles_den.len() {
        return Ok(MpNum::R(Mpf::inf()));
    }
    let wp = prec + 15;
    let mut p = one();
    while let (Some(i), Some(j)) = (poles_num.pop(), poles_den.pop()) {
        // p *= (-1)**(i+j) * gamma(1-j) / gamma(1-i)
        let s = neg_one_pow(&add(&i, &j, wp, false), wp)?;
        let g1 = gamma(&add(&one(), &j, wp, true), wp)?;
        let g2 = gamma(&add(&one(), &i, wp, true), wp)?;
        let t = div(&mul(&s, &g1, wp), &g2, wp)?;
        p = mul(&p, &t, wp);
    }
    for x in &regular_num {
        p = mul(&p, &gamma(x, wp)?, wp);
    }
    for x in &regular_den {
        p = div(&p, &gamma(x, wp)?, wp)?;
    }
    Ok(p.pos(prec))
}

fn is_infinite(x: &MpNum) -> bool {
    match x {
        MpNum::R(m) => m.is_inf() || m.is_ninf(),
        MpNum::C(z) => mc::mpc_is_inf(z),
    }
}

/// `mpmath.beta(x, y)`.
pub fn beta(x: &MpNum, y: &MpNum, prec: i64) -> MpResult<MpNum> {
    let (x, y) = if is_infinite(y) { (y, x) } else { (x, y) };
    if is_infinite(x) {
        let nan = Ok(MpNum::R(Mpf::nan()));
        let (MpNum::R(xm), MpNum::R(ym)) = (x, y) else {
            return nan;
        };
        if !xm.is_inf() {
            return nan;
        }
        if ym.is_ninf() {
            return nan;
        }
        if mp::mpf_gt(ym, &Mpf::zero()) {
            return Ok(MpNum::R(Mpf::zero()));
        }
        if isint(y) {
            return nan;
        }
        if mp::mpf_lt(ym, &Mpf::zero()) {
            // sign(gamma(y)) * inf
            let MpNum::R(g) = gamma(y, prec)? else {
                return nan;
            };
            return Ok(MpNum::R(match mp::mpf_sign(&g) {
                1 => Mpf::inf(),
                -1 => Mpf::ninf(),
                _ => Mpf::nan(),
            }));
        }
        return nan;
    }
    let xy = add(x, y, 2 * prec, false);
    gammaprod(vec![x.clone(), y.clone()], vec![xy], prec)
}

/// `ctx.loggamma(x)` at precision `prec`.
pub fn loggamma(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    wrapped(x, prec, gz::mpf_loggamma, gz::mpc_loggamma)
}

/// `ctx.factorial(x)` at precision `prec`.
pub fn factorial(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    wrapped(x, prec, gz::mpf_factorial, gz::mpc_factorial)
}

/// `binomial(n, k) = gammaprod([n+1], [k+1, n-k+1])`.
pub fn binomial(n: &MpNum, k: &MpNum, prec: i64) -> MpResult<MpNum> {
    let p2 = 2 * prec;
    let n1 = add(n, &one(), p2, false);
    let k1 = add(k, &one(), p2, false);
    let nk1 = add(&n1, k, p2, true);
    gammaprod(vec![n1], vec![k1, nk1], prec)
}

/// `rf(x, n) = gammaprod([x+n], [x])`.
pub fn rf(x: &MpNum, n: &MpNum, prec: i64) -> MpResult<MpNum> {
    let xn = add(x, n, 2 * prec, false);
    gammaprod(vec![xn], vec![x.clone()], prec)
}

/// `ff(x, n) = gammaprod([x+1], [x-n+1])`.
pub fn ff(x: &MpNum, n: &MpNum, prec: i64) -> MpResult<MpNum> {
    let p2 = 2 * prec;
    let x1 = add(x, &one(), p2, false);
    let xn1 = add(&add(x, n, p2, true), &one(), p2, false);
    gammaprod(vec![x1], vec![xn1], prec)
}

/// Riemann zeta, preserving a complex input's complex result representation.
/// The caller handles the optional Hurwitz argument before selecting this.
pub fn zeta(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    match x {
        MpNum::R(s) => gz::mpf_zeta(s, prec, RND, false).map(MpNum::R),
        MpNum::C((re, im)) if im.is_zero() => {
            gz::mpf_zeta(re, prec, RND, false).map(|v| MpNum::C((v, Mpf::zero())))
        }
        MpNum::C(z) => {
            use crate::special::{Num, zeta};
            match zeta(&Num::C(z.clone()), &Num::R(Mpf::one()), prec)? {
                Num::C(v) => Ok(MpNum::C(v)),
                Num::R(v) => Ok(MpNum::R(v)),
            }
        }
    }
}

/// Polygamma's numeric part, with the original two optional outcomes:
/// `Ok(Some(None))` is a pole; `Ok(None)` is an unavailable compact-order
/// conversion. Errors remain MpError for the expression boundary to translate.
pub fn polygamma(s: &MpNum, z: &MpNum, prec: i64) -> MpResult<Option<Option<MpNum>>> {
    // if mp.isint(z) and z <= 0: the caller constructs ComplexInfinity.
    if isint(z) {
        let re = match z {
            MpNum::R(m) | MpNum::C((m, _)) => m,
        };
        if mp::mpf_le(re, &Mpf::zero()) {
            return Ok(Some(None));
        }
    }
    let wp = prec + 12;
    // mp.isint(s) and s >= 0, else through the Hurwitz zeta function.
    let general = || {
        use crate::special::{Num, polygamma_general};
        let num = |x: &MpNum| match x {
            MpNum::R(m) => Num::R(m.clone()),
            MpNum::C(c) => Num::C(c.clone()),
        };
        let value = match polygamma_general(&num(s), &num(z), wp)? {
            Num::R(v) => MpNum::R(v),
            Num::C(v) => MpNum::C(v),
        };
        Ok(Some(Some(value)))
    };
    let MpNum::R(sm) = s else { return general() };
    if !isint(s) || sm.sign == 1 && !sm.is_zero() {
        return general();
    }
    // mpc_psi forms 0.4*wp + 4*m. Preserve the compact overflow check
    // before materializing a potentially enormous integer order.
    let finite = |x: &Mpf| !x.is_inf() && !x.is_ninf() && !x.is_nan();
    let finite_z = match z {
        MpNum::R(x) => finite(x),
        MpNum::C((re, im)) => finite(re) && finite(im),
    };
    if finite_z && !sm.is_zero() && sm.exp.clone() + sm.bc > 1022 {
        return Err(MpError::OverflowMessage(
            "int too large to convert to float",
        ));
    }
    // This conversion was an optional result, not an error-channel write.
    let Ok(m) = mp::to_int(sm, None) else {
        return Ok(None);
    };
    let m = match num_traits::ToPrimitive::to_i64(&m) {
        Some(m) => m,
        // Non-finite arguments are settled by psi's own special checks.
        None if !finite_z => 1,
        None => return Ok(None),
    };
    let r = match z {
        MpNum::R(x) => gz::mpf_psi(m, x, wp, RND).map(MpNum::R),
        MpNum::C(w) => gz::mpc_psi(m, w, wp, RND).map(MpNum::C),
    };
    Ok(Some(Some(r?)))
}

#[cfg(test)]
#[path = "gamma/tests.rs"]
mod tests;
