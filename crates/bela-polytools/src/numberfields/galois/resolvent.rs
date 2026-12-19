//! `Resolvent` (`sympy.polys.numberfields.galois_resolvents`): the
//! polynomial whose roots are the conjugates `sigma F` of a form `F` in
//! the roots of a polynomial `T`, its coefficients found numerically from
//! approximations of the roots precise enough to round to the integers
//! they are.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_traits::{One, Zero};
use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};
use bela_polys::domain::{Coef, Dom};

use super::{Dup, Perm, gerr};
use crate::error::Result;
use crate::expr::Context;
use crate::poly::Poly;

const N: Rnd = Rnd::Nearest;

/// A form `F` in `X_0, ..., X_{n-1}` (homogeneous, unit coefficients) and
/// the coset representatives `s` whose conjugates `sigma F` are the
/// resolvent's roots.
#[derive(Clone, Debug)]
pub struct Resolvent {
    /// The terms of `F`: coefficient and exponents.
    pub f: Vec<(i64, Vec<usize>)>,
    pub s: Vec<Perm>,
    /// The number of conjugates, the degree of `F`, its number of terms.
    m: usize,
    t: usize,
    r: usize,
}

fn mperr(e: bela_mp::MpError) -> crate::error::Error {
    gerr(format!("mpmath: {e:?}"))
}

/// `round_mpf(a)`: the nearest integer.
fn round_mpf(a: &Mpf) -> Result<BigInt> {
    let r = mp::mpf_nint(a, 0, N);
    mp::to_int(&r, None).map_err(mperr)
}

fn mpc_of_int(n: &BigInt) -> Mpc {
    (mp::from_int(n.clone(), 0, N), Mpf::zero())
}

impl Resolvent {
    /// `Resolvent(F, X, s)`.
    pub fn new(f: Vec<(i64, Vec<usize>)>, s: Vec<Perm>) -> Result<Resolvent> {
        let m = s.len();
        let mut t = None;
        let mut r = 0;
        for (c, monom) in &f {
            if c.abs() != 1 {
                return Err(gerr(
                    "ResolventException: Resolvent class expects forms with unit coeffs",
                ));
            }
            let d: usize = monom.iter().sum();
            if t.is_some_and(|t| t != d) {
                return Err(gerr(
                    "ResolventException: Resolvent class expects homogeneous forms",
                ));
            }
            t = Some(d);
            r += 1;
        }
        let t = t.unwrap_or(0);
        if (m as f64) >= (r as f64) * 2f64.powi(t as i32) {
            return Err(gerr(
                "ResolventException: Resolvent class expects m < r*2^t",
            ));
        }
        Ok(Resolvent { f, s, m, t, r })
    }

    /// `get_prec(M, target)`: the bits of precision that bound the errors
    /// in the coefficients (or the roots) of the resolvent.
    fn get_prec(&self, m_bound: f64, coeffs: bool) -> i64 {
        let mm = m_bound.max(2.0);
        let (r, t, m) = (self.r as f64, self.t as i32, self.m as i32);
        // `2*f(M)`, rounded to one bit, as `evalf(2*f(M), 1)`.
        let v = if coeffs {
            2.0 * r.powi(m) * ((m * t + 1) as f64) * mm.powi(m * t - 1)
        } else {
            2.0 * r * ((t + 1) as f64) * mm.powi(t - 1)
        };
        let (frac, e) = frexp(v);
        // `frac` in `[0.5, 1)`: 1 bit rounds to `2**(e-1)` or `2**e`.
        let e = if frac < 0.75 { e - 1 } else { e };
        // `fastlog` of `2**e`, plus one.
        e + 1 + 1
    }

    /// `approximate_roots_of_poly(T, target)`: the roots of `T` to the
    /// precision the target needs, and that precision.
    fn approximate_roots(&self, ctx: &Context, t: &Poly, coeffs: bool) -> Result<(Vec<Mpc>, i64)> {
        let (coeff, tp) = ctx.preprocess_roots_pub(t)?;
        let coeff = ctx
            .as_mpf_val(&coeff, 53)
            .ok_or_else(|| gerr("the roots' coefficient is not a number"))?;
        let roots = ctx.rootof_all_roots(&tp, false)?;
        // A rough bound on the roots' size.
        let mut bound = 0.0f64;
        for r in &roots {
            let (re, im, _) = ctx.crootof_eval_approx_mpf(r, 3)?;
            let (re, im) = (mp::to_float(&re, N), mp::to_float(&im, N));
            let c = mp::to_float(&coeff, N);
            bound = bound.max((c * re).hypot(c * im));
        }
        let mbound = bound + 1.0;
        let m = self.get_prec(mbound, coeffs);
        let (_, e) = frexp(mbound);
        let n = e + 1;
        let p = m + n + 1;
        let d = mp::prec_to_dps(p);
        let mut out = vec![];
        for r in &roots {
            let (re, im, _) = ctx.crootof_eval_approx_mpf(r, d)?;
            // `ctx.mpc(r)` at `p` bits, times the coefficient.
            let z: Mpc = (mp::mpf_pos(&re, p, N), mp::mpf_pos(&im, p, N));
            out.push(mc::mpc_mul_mpf(&z, &coeff, p, N));
        }
        Ok((out, p))
    }

    /// The conjugates `sigma_j F` at the roots: `F(r[s_j[0]], ...)`.
    fn root_values(&self, roots: &[Mpc], prec: i64) -> Result<Vec<Mpc>> {
        let mut out = vec![];
        for s in &self.s {
            let args: Vec<&Mpc> = s.iter().map(|&k| &roots[k]).collect();
            let mut acc: Mpc = (Mpf::zero(), Mpf::zero());
            for (c, monom) in &self.f {
                let mut term = mpc_of_int(&BigInt::from(*c));
                for (x, &e) in args.iter().zip(monom) {
                    if e > 0 {
                        let xe = mc::mpc_pow_int(x, &BigInt::from(e), prec, N).map_err(mperr)?;
                        term = mc::mpc_mul(&term, &xe, prec, N);
                    }
                }
                acc = mc::mpc_add(&acc, &term, prec, N);
            }
            out.push(acc);
        }
        Ok(out)
    }

    /// The coefficients of `prod (Y - v)`, the leading one first.
    fn esf(values: &[Mpc], prec: i64) -> Vec<Mpc> {
        let mut c: Vec<Mpc> = vec![mpc_of_int(&BigInt::one())];
        for v in values {
            let mut next = c.clone();
            next.push((Mpf::zero(), Mpf::zero()));
            for i in 0..c.len() {
                let prod = mc::mpc_mul(&c[i], v, prec, N);
                next[i + 1] = mc::mpc_sub(&next[i + 1], &prod, prec, N);
            }
            c = next;
        }
        c
    }

    /// `R.eval_for_poly(T, find_integer_root)`: the resolvent's integer
    /// coefficients, and an integer root with the index of its conjugate.
    pub fn eval_for_poly(
        &self,
        ctx: &Context,
        t: &Poly,
        find_integer_root: bool,
    ) -> Result<(Dup, Option<BigInt>, Option<usize>)> {
        let (roots, prec) = self.approximate_roots(ctx, t, true)?;
        let values = self.root_values(&roots, prec)?;
        let coeffs = Resolvent::esf(&values, prec);
        let mut r = vec![];
        for c in &coeffs {
            if !round_mpf(&c.1)?.is_zero() {
                return Err(gerr(
                    "ResolventException: Got non-integer coeff for resolvent",
                ));
            }
            r.push(round_mpf(&c.0)?);
        }
        let (mut a0, mut i0) = (None, None);
        if find_integer_root {
            for (i, v) in values.iter().enumerate() {
                if !round_mpf(&v.1)?.is_zero() {
                    continue;
                }
                let a = round_mpf(&v.0)?;
                if dup_eval(&r, &a).is_zero() {
                    a0 = Some(a);
                    i0 = Some(i);
                    break;
                }
            }
        }
        Ok((r, a0, i0))
    }

    /// `R.round_roots_to_integers_for_poly(T)`: the conjugates that are
    /// (numerically) real, rounded, by index.
    pub fn round_roots_to_integers_for_poly(
        &self,
        ctx: &Context,
        t: &Poly,
    ) -> Result<Vec<(usize, BigInt)>> {
        let (roots, prec) = self.approximate_roots(ctx, t, false)?;
        let values = self.root_values(&roots, prec)?;
        let mut out = vec![];
        for (i, v) in values.iter().enumerate() {
            if round_mpf(&v.1)?.is_zero() {
                out.push((i, round_mpf(&v.0)?));
            }
        }
        Ok(out)
    }
}

/// `dup_eval(f, a, ZZ)`.
pub fn dup_eval(f: &[BigInt], a: &BigInt) -> BigInt {
    let mut r = BigInt::zero();
    for c in f {
        r = r * a + c;
    }
    r
}

/// `frexp(x)`: `(frac, e)` with `x = frac * 2**e`, `frac` in `[0.5, 1)`.
fn frexp(x: f64) -> (f64, i64) {
    if x == 0.0 || !x.is_finite() {
        return (x, 0);
    }
    let e = x.abs().log2().floor() as i64 + 1;
    let mut frac = x / 2f64.powi(e as i32);
    let mut e = e;
    if frac.abs() >= 1.0 {
        frac /= 2.0;
        e += 1;
    } else if frac.abs() < 0.5 {
        frac *= 2.0;
        e -= 1;
    }
    (frac, e)
}

/// The dense integer coefficients of a `Poly` over `ZZ`.
pub fn dup_of(p: &Poly) -> Dup {
    p.rep
        .leaf()
        .iter()
        .map(|c| match c {
            Coef::Int(n) => n.clone(),
            _ => BigInt::zero(),
        })
        .collect()
}

/// The `Poly` over `ZZ` of dense integer coefficients.
pub fn poly_of(f: &[BigInt], gens: &[crate::Expr]) -> Poly {
    Poly {
        rep: bela_polys::densebasic::Dmp::L(f.iter().map(|c| Coef::Int(c.clone())).collect()),
        gens: gens.to_vec(),
        dom: Dom::ZZ,
    }
}
