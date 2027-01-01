//! The `_eval_evalf` of the number sequences and of `harmonic`, through
//! ports of the mpmath functions they call (`bernoulli`, `bernpoly`,
//! `eulernum`, `eulerpoly`, `zeta(s, a)`, `dirichlet`, `harmonic`,
//! `fibonacci`). The generic evaluator and MP conversion bridge remain kernel-owned.
#[allow(unused_imports)]
use crate::prelude::*;

mod cx;
mod zeta;

use bela_mp::mpf::{self as mp, MpResult, Mpf, Rnd};
use num_traits::{Signed, ToPrimitive};

use super::MpNum;
use crate::assume::is_number;
use crate::expr::{Expr, Func};
use crate::number::Number;
use bela_ntheory::combinatorial::seq;
use cx::C;

const RND: Rnd = Rnd::Nearest;

fn to_c(x: &MpNum, wp: i64) -> C {
    match x {
        MpNum::R(m) => C::real(m.clone(), wp),
        MpNum::C(z) => C::new(z.clone(), wp),
    }
}

/// The value at `prec` (`+x`), real when the imaginary part is zero.
fn from_c(c: &C, prec: i64) -> MpNum {
    let re = mp::mpf_pos(&c.z.0, prec, RND);
    if c.z.1.is_zero() {
        MpNum::R(re)
    } else {
        MpNum::C((re, mp::mpf_pos(&c.z.1, prec, RND)))
    }
}

/// `mp.isint(x) and x >= 0`: the value.
fn nonneg_int(x: &C) -> Option<u64> {
    let v = x.as_int()?;
    if v.is_negative() { None } else { v.to_u64() }
}

/// `mpmath.dirichlet(s, chi)` at the precision of `s` plus ten bits.
fn dirichlet(s: &C, chi: &[C]) -> MpResult<C> {
    let wp0 = s.wp;
    let mut wp = wp0 + 10;
    let mut s = s.at(wp);
    if s.as_int().is_some_and(|v| v == 1.into()) {
        // A pole unless the characters cancel it: move off s = 1.
        let pole = chi
            .iter()
            .all(|x| x.is_zero() || x.as_int().is_some_and(|v| v == 1.into()));
        if pole {
            return Ok(C::real(Mpf::inf(), wp0));
        }
        let eps = C::real(mp::mpf_shift(&Mpf::one(), -wp), wp);
        wp *= 2;
        s = s.at(wp).add(&eps.at(wp));
    }
    let q = chi.len() as i64;
    let mut z = C::int(0, wp);
    for p in 1..=q {
        let c = &chi[(p % q) as usize];
        if !c.is_zero() {
            z = z.add(&c.at(wp).mul(&zeta::zeta_q(&s, p, q)?));
        }
    }
    let qs = C::int(q, wp).pow(&s)?;
    Ok(z.div(&qs)?.at(wp0))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait NumericPayloadsNumbersContextInternal {
    /// `euler.eval`'s numeric branch: `mp.eulerpoly(n, x)` when `x` is a
    /// (complex) number with float parts, at the least float precision.
    fn eulerpoly_float(&self, n: u64, x: &Expr) -> Option<Expr>;
    /// `_eval_evalf(prec)` of `f(*args)` for the number sequences and
    /// `harmonic`; None leaves the expression as it is.
    fn numbers_eval_evalf(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr>;
    fn arg_c(&self, e: &Expr, prec: i64) -> Option<C>;
    /// `bernoulli._eval_evalf`.
    fn bernoulli_mp(&self, args: &[Expr], prec: i64) -> Option<MpResult<C>>;
    /// `euler._eval_evalf`.
    fn euler_mp(&self, args: &[Expr], prec: i64) -> Option<MpResult<C>>;
    fn digamma_c(&self, z: &C) -> MpResult<C>;
    /// `harmonic._eval_evalf`.
    fn harmonic_mp(&self, args: &[Expr], prec: i64) -> Option<Expr>;
    /// `andre._eval_evalf`: `2*mp.dirichlet(-s, (-sp, cp, sp, -cp))` at
    /// twelve extra bits.
    fn andre_mp(&self, s: &Expr, prec: i64) -> Option<MpResult<C>>;
    /// `mpmath.fibonacci(z)` for a non-integer `z`:
    /// `(phi**z - cospi(z)*phi**(-z))/sqrt(5)`.
    fn fibonacci_mp(&self, z: &Expr, prec: i64) -> Option<MpResult<C>>;
}

impl NumericPayloadsNumbersContextInternal for crate::Context {
    fn eulerpoly_float(&self, n: u64, x: &Expr) -> Option<Expr> {
        let (re, im) = match x.as_number() {
            Some(_) => (
                crate::build::num::Coeff::of(x)?,
                crate::build::num::Coeff::int(0),
            ),
            None => self.pure_complex(x)?,
        };
        let parts = [re, im];
        if !parts.iter().all(|p| p.is_float() || p.is_integer()) {
            return None;
        }
        let prec = parts
            .iter()
            .filter_map(|p| match p.as_number() {
                Some(Number::Float(f)) => Some(f.prec()),
                _ => None,
            })
            .min()?;
        let z = self.to_mpmath(x, prec, true)?;
        let v = zeta::eulerpoly(n, &to_c(&z, prec)).ok()?;
        Some(self.mpmath_expr(from_c(&v, prec), prec))
    }
    fn numbers_eval_evalf(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        if !args.iter().all(is_number) {
            return None;
        }
        let r = match f {
            Func::Bernoulli => self.bernoulli_mp(args, prec),
            Func::Euler => self.euler_mp(args, prec),
            Func::Harmonic => return self.harmonic_mp(args, prec),
            Func::Genocchi => {
                let rw = self.genocchi_as_bernoulli(&args[0], args.get(1));
                return self.eval_evalf(&rw, prec);
            }
            Func::Andre => self.andre_mp(&args[0], prec),
            Func::Fibonacci if args.len() == 1 => self.fibonacci_mp(&args[0], prec),
            _ => return None,
        };
        let v = r?.ok()?;
        Some(self.mpmath_expr(from_c(&v, prec), prec))
    }
    fn arg_c(&self, e: &Expr, prec: i64) -> Option<C> {
        Some(to_c(&self.to_mpmath(e, prec, true)?, prec))
    }
    fn bernoulli_mp(&self, args: &[Expr], prec: i64) -> Option<MpResult<C>> {
        let n = self.arg_c(&args[0], prec)?;
        let x = match args.get(1) {
            Some(x) => self.arg_c(x, prec)?,
            None => C::int(1, prec),
        };
        Some((|| {
            if n.is_zero() {
                return Ok(C::int(1, prec));
            }
            if n.as_int().is_some_and(|v| v == 1.into()) {
                return Ok(x.sub(&C::real(Mpf::half(), prec)));
            }
            if let Some(k) = nonneg_int(&n) {
                if x.as_int().is_some_and(|v| v == 1.into()) {
                    let b = bela_mp::gammazeta::mpf_bernoulli(k as i64, prec, None)?;
                    return Ok(C::real(b, prec));
                }
                return zeta::bernpoly(k, &x);
            }
            // -n * zeta(1 - n, x)
            let z = zeta::zeta(&C::int(1, prec).sub(&n), &x)?;
            Ok(n.neg().mul(&z))
        })())
    }
    fn euler_mp(&self, args: &[Expr], prec: i64) -> Option<MpResult<C>> {
        let m = self.arg_c(&args[0], prec)?;
        let x = match args.get(1) {
            Some(x) => Some(self.arg_c(x, prec)?),
            None => None,
        };
        Some((|| {
            if let Some(k) = nonneg_int(&m) {
                return match &x {
                    None => {
                        let e = seq::euler_number(k)
                            .ok_or(mp::MpError::NoConvergence("work limit reached"))?;
                        Ok(C::real(mp::from_int(e, prec, RND), prec))
                    }
                    Some(x) => zeta::eulerpoly(k, x),
                };
            }
            let mut res = if m.as_int().is_some_and(|v| v == (-1).into()) {
                match &x {
                    None => C::real(bela_mp::elefun::mpf_pi(prec, RND), prec),
                    Some(x) => {
                        let a = x.add(&C::int(1, prec)).shift(-1);
                        let b = x.shift(-1);
                        self.digamma_c(&a)?.sub(&self.digamma_c(&b)?)
                    }
                }
            } else {
                // 2 * (zeta(-m, y) - 2**(m+1) * zeta(-m, (y+1)/2))
                let y = x.clone().unwrap_or_else(|| C::real(Mpf::half(), prec));
                let negm = m.neg();
                let z1 = zeta::zeta(&negm, &y)?;
                let z2 = zeta::zeta(&negm, &y.add(&C::int(1, prec)).shift(-1))?;
                let p = C::int(2, prec).pow(&m.add(&C::int(1, prec)))?;
                z1.sub(&p.mul(&z2)).mul_int(2)
            };
            if x.is_none() {
                res = res.mul(&C::int(2, prec).pow(&m)?);
            }
            Ok(res)
        })())
    }
    fn digamma_c(&self, z: &C) -> MpResult<C> {
        let v = bela_mp::gammazeta::mpc_psi0(&z.z, z.wp, RND)?;
        Ok(C::new(v, z.wp))
    }
    fn harmonic_mp(&self, args: &[Expr], prec: i64) -> Option<Expr> {
        // Harmonic overrides Function._eval_evalf: its direct _to_mpmath
        // calls are outside Function's argument-conversion ValueError catch.
        let arg = |x: &Expr| {
            self.to_mpmath_checked(x, prec, true)
                .map(|v| to_c(&v, prec))
        };
        let n = arg(&args[0])?;
        let m = match args.get(1) {
            Some(m) => arg(m)?,
            None => C::int(1, prec),
        };
        if n.as_int().is_some_and(|v| v.is_negative()) {
            return Some(self.nan());
        }
        let r = if m.as_int().is_some_and(|v| v == 1.into()) {
            bela_mp::gammazeta::mpc_harmonic(&n.z, prec, RND).map(|v| C::new(v, prec))
        } else {
            // zeta(m) - zeta(m, n + 1). Use the shared context-level
            // Hurwitz implementation, including its nonfinite dispatch and
            // convergence checks, rather than the polynomial helper's subset.
            use bela_mp::special::{Num, zeta};
            let num = |c: &C| {
                if c.z.1.is_zero() {
                    Num::R(c.z.0.clone())
                } else {
                    Num::C(c.z.clone())
                }
            };
            let call = |a: &C| {
                zeta(&num(&m), &num(a), prec).map(|v| match v {
                    Num::R(v) => C::real(v, prec),
                    Num::C(v) => C::new(v, prec),
                })
            };
            call(&C::int(1, prec)).and_then(|a| Ok(a.sub(&call(&n.add(&C::int(1, prec)))?)))
        };
        let v = match r {
            Ok(value) => value,
            Err(error) => {
                use bela_mp::mpf::MpError;
                let error = match error {
                    MpError::Value(message) => crate::Error::InvalidArgument(message.into()),
                    MpError::Type(message) => crate::Error::Type(message.into()),
                    MpError::UnboundLocal(message) => crate::Error::UnboundLocal(message.into()),
                    MpError::Memory => crate::Error::Memory,
                    MpError::Overflow => {
                        crate::Error::Overflow("too many digits in integer".into())
                    }
                    MpError::OverflowMessage(message) => crate::Error::Overflow(message.into()),
                    MpError::ShiftOverflow => crate::Error::ShiftOverflow,
                    MpError::ZeroDivision => crate::Error::ZeroDivision(String::new()),
                    MpError::ZeroDivisionMessage(message) => {
                        crate::Error::ZeroDivision(message.into())
                    }
                    MpError::NoConvergence(message) => crate::Error::NoConvergence(message.into()),
                    MpError::ComplexResult => return None,
                };
                crate::build::defer_error(error);
                return None;
            }
        };
        Some(self.mpmath_expr(from_c(&v, prec), prec))
    }
    fn andre_mp(&self, s: &Expr, prec: i64) -> Option<MpResult<C>> {
        let wp = prec + 12;
        let s = self.arg_c(s, wp)?;
        Some((|| {
            let h = s.shift(-1);
            let (sp, cp) = (h.sin_pi(), h.cos_pi());
            let chi = [sp.neg(), cp.clone(), sp.clone(), cp.neg()];
            Ok(dirichlet(&s.neg(), &chi)?.mul_int(2))
        })())
    }
    fn fibonacci_mp(&self, z: &Expr, prec: i64) -> Option<MpResult<C>> {
        let arg = self.arg_c(z, prec + 5)?;
        if arg.z.1.is_zero() {
            return Some(
                bela_mp::elefun::mpf_fibonacci(&arg.z.0, prec, RND)
                    .map(|value| C::real(value, prec))
                    .inspect_err(|error| {
                        crate::build::defer_error(error.clone().into());
                    }),
            );
        }
        let wp = prec + 10;
        let z = self.arg_c(z, wp)?;
        Some((|| {
            if let Some(k) = z.as_int() {
                let k = k.to_i64().ok_or(mp::MpError::Value("fibonacci"))?;
                let v = seq::fibonacci(k.unsigned_abs());
                let v = if k < 0 && k % 2 == 0 { -v } else { v };
                return Ok(C::real(mp::from_int(v, wp, RND), wp));
            }
            let phi = C::real(bela_mp::elefun::mpf_phi(wp, RND), wp);
            let a = phi.pow(&z)?;
            let b = z.cos_pi().mul(&phi.pow(&z.neg())?);
            let s5 = C::real(mp::mpf_sqrt(&mp::from_int(5, wp, RND), wp, RND)?, wp);
            a.sub(&b).div(&s5)
        })())
    }
}
