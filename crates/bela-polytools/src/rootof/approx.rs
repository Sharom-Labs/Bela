//! `CRootOf.eval_approx(n)`: the root to `n` digits by mpmath's
//! `findroot` (the secant method from two points of the isolating
//! interval), the interval refined until the root found is in it.
//!
//! The arithmetic is mpmath's, operation for operation: the polynomial is
//! evaluated as its lambdified expression is (the terms by decreasing
//! degree, `c*x**k`), with real numbers kept real until a complex one
//! meets them, as `mpf` and `mpc` do.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Zero};
use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use super::evalf::Interval;
use crate::error::{Error, Result};
use crate::expr::Expr;

const N: Rnd = Rnd::Nearest;

/// An mpmath number: `mpf` or `mpc`.
#[derive(Clone, Debug)]
enum V {
    R(Mpf),
    C(Mpc),
}

fn zero() -> Mpf {
    Mpf::zero()
}

fn int_mpf(n: &BigInt) -> Mpf {
    mp::from_int(n.clone(), 0, N)
}

fn mperr(e: bela_mp::MpError) -> Error {
    Error::InvalidArgument(format!("mpmath: {e:?}"))
}

impl V {
    fn add(&self, o: &V, prec: i64) -> V {
        match (self, o) {
            (V::R(a), V::R(b)) => V::R(mp::mpf_add(a, b, prec, N)),
            (V::C(a), V::R(b)) => V::C(mc::mpc_add_mpf(a, b, prec, N)),
            (V::R(a), V::C(b)) => V::C(mc::mpc_add_mpf(b, a, prec, N)),
            (V::C(a), V::C(b)) => V::C(mc::mpc_add(a, b, prec, N)),
        }
    }

    fn sub(&self, o: &V, prec: i64) -> V {
        match (self, o) {
            (V::R(a), V::R(b)) => V::R(mp::mpf_sub(a, b, prec, N)),
            (V::C(a), V::R(b)) => V::C(mc::mpc_sub_mpf(a, b, prec, N)),
            (V::R(a), V::C(b)) => V::C(mc::mpc_sub(&(a.clone(), zero()), b, prec, N)),
            (V::C(a), V::C(b)) => V::C(mc::mpc_sub(a, b, prec, N)),
        }
    }

    fn mul(&self, o: &V, prec: i64) -> V {
        match (self, o) {
            (V::R(a), V::R(b)) => V::R(mp::mpf_mul(a, b, prec, N)),
            (V::C(a), V::R(b)) => V::C(mc::mpc_mul_mpf(a, b, prec, N)),
            (V::R(a), V::C(b)) => V::C(mc::mpc_mul_mpf(b, a, prec, N)),
            (V::C(a), V::C(b)) => V::C(mc::mpc_mul(a, b, prec, N)),
        }
    }

    fn div(&self, o: &V, prec: i64) -> Result<V> {
        Ok(match (self, o) {
            (V::R(a), V::R(b)) => V::R(mp::mpf_div(a, b, prec, N).map_err(mperr)?),
            (V::C(a), V::R(b)) => V::C(mc::mpc_div_mpf(a, b, prec, N).map_err(mperr)?),
            (V::R(a), V::C(b)) => V::C(mc::mpc_mpf_div(a, b, prec, N).map_err(mperr)?),
            (V::C(a), V::C(b)) => V::C(mc::mpc_div(a, b, prec, N).map_err(mperr)?),
        })
    }

    /// `c * self` for a Python int `c`.
    fn mul_int(&self, c: &BigInt, prec: i64) -> V {
        match self {
            V::R(a) => V::R(mp::mpf_mul_int(a, c, prec, N)),
            V::C(a) => V::C(mc::mpc_mul_int(a, c, prec, N)),
        }
    }

    /// `self + c` for a Python int `c`.
    fn add_int(&self, c: &BigInt, prec: i64) -> V {
        self.add(&V::R(int_mpf(c)), prec)
    }

    fn neg(&self, prec: i64) -> V {
        match self {
            V::R(a) => V::R(mp::mpf_neg(a, prec, N)),
            V::C(a) => V::C(mc::mpc_neg(a, prec, N)),
        }
    }

    fn pow_int(&self, n: usize, prec: i64) -> Result<V> {
        let n = BigInt::from(n);
        Ok(match self {
            V::R(a) => V::R(mp::mpf_pow_int(a, &n, prec, N).map_err(mperr)?),
            V::C(a) => V::C(mc::mpc_pow_int(a, &n, prec, N).map_err(mperr)?),
        })
    }

    /// `abs(self)`.
    fn abs(&self, prec: i64) -> Result<Mpf> {
        match self {
            V::R(a) => Ok(mp::mpf_abs(a, prec, N)),
            V::C(a) => mc::mpc_abs(a, prec, N).map_err(mperr),
        }
    }

    fn is_zero(&self) -> bool {
        match self {
            V::R(a) => a.is_zero(),
            V::C((a, b)) => a.is_zero() && b.is_zero(),
        }
    }

    fn re(&self) -> Mpf {
        match self {
            V::R(a) => a.clone(),
            V::C(a) => a.0.clone(),
        }
    }

    fn im(&self) -> Mpf {
        match self {
            V::R(_) => zero(),
            V::C(a) => a.1.clone(),
        }
    }
}

/// The polynomial as its lambdified expression evaluates it: the terms
/// `c_k*x**k` by decreasing degree, `c_k` a Gaussian integer `(re, im)`
/// (an imaginary one for a root on the imaginary axis, `p(I*t)`).
struct Lambda {
    terms: Vec<(usize, BigInt, BigInt)>,
}

impl Lambda {
    fn eval(&self, x: &V, prec: i64) -> Result<V> {
        let mut acc: Option<V> = None;
        for (k, re, im) in &self.terms {
            // `x**k`, `x` or `1`
            let xk = match k {
                0 => None,
                1 => Some(x.clone()),
                _ => Some(x.pow_int(*k, prec)?),
            };
            let t = match (xk, im.is_zero()) {
                (None, true) => {
                    acc = Some(match acc {
                        None => V::R(int_mpf(re)),
                        Some(a) => a.add_int(re, prec),
                    });
                    continue;
                }
                (Some(xk), true) => {
                    if re.is_one() {
                        xk
                    } else if (-re).is_one() {
                        xk.neg(prec)
                    } else {
                        xk.mul_int(re, prec)
                    }
                }
                // `1j*x**k` (a Python complex times an `mpf`/`mpc`).
                (xk, false) => {
                    let c = V::C((int_mpf(re), int_mpf(im)));
                    match xk {
                        Some(xk) => c.mul(&xk, prec),
                        None => c,
                    }
                }
            };
            acc = Some(match acc {
                None => t,
                Some(a) => a.add(&t, prec),
            });
        }
        Ok(acc.unwrap_or_else(|| V::R(zero())))
    }
}

/// mpmath's `findroot(f, (x0, x1))` with the secant method, at the
/// working precision `prec` (findroot adds 20 bits): `None` when it finds
/// no root (SymPy catches the `ValueError` or `UnboundLocalError`).
fn findroot(f: &Lambda, x0: V, x1: V, prec: i64) -> Result<Option<V>> {
    let prec = prec + 20;
    // `tol = ctx.eps * 2**10`
    let tol = mp::from_man_exp(BigInt::one(), 1 - prec + 10, prec, N);
    let fx = f.eval(&x0, prec)?;
    if fx.abs(prec)?.is_zero() {
        return Ok(Some(x0));
    }
    let (mut a, mut b) = (x0, x1);
    let mut fa = fx;
    let mut i = 0;
    let mut last: Option<V> = None;
    loop {
        let fb = f.eval(&b, prec)?;
        let l = b.sub(&a, prec);
        if l.is_zero() {
            break;
        }
        let s = fb.sub(&fa, prec).div(&l, prec)?;
        if s.is_zero() {
            break;
        }
        let next = b.sub(&fb.div(&s, prec)?, prec);
        a = b;
        b = next.clone();
        fa = fb;
        let error = l.abs(prec)?;
        i += 1;
        last = Some(next.clone());
        // `error < tol * max(1, norm(x))`
        let nx = next.abs(prec)?;
        let one = int_mpf(&BigInt::one());
        let scale = if mp::mpf_lt(&one, &nx) { nx } else { one };
        if mp::mpf_lt(&error, &mp::mpf_mul(&tol, &scale, prec, N)) || i >= 30 {
            break;
        }
    }
    let Some(x) = last else { return Ok(None) };
    // `verify`: `norm(f(x))**2 > tol` is a failure.
    let r = f.eval(&x, prec)?.abs(prec)?;
    let r2 = mp::mpf_pow_int(&r, &BigInt::from(2), prec, N).map_err(mperr)?;
    if mp::mpf_gt(&r2, &tol) {
        return Ok(None);
    }
    Ok(Some(x))
}

/// `mpf(str(q))` at precision `prec`.
fn mpf_of(q: &BigRational, prec: i64) -> Result<Mpf> {
    mp::from_rational(q.numer(), q.denom(), prec, N).map_err(mperr)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RootofApproxContext {
    /// `CRootOf.eval_approx(n, return_mpmath=True)`: retain findroot's guard
    /// bits, with the requested display precision and refined root interval.
    fn crootof_eval_approx_mpf(&self, e: &Expr, n: i64) -> Result<(Mpf, Mpf, i64)>;
    /// `CRootOf.eval_approx(n)`: `Float(re, prec) + I*Float(im, prec)`.
    fn crootof_eval_approx(&self, e: &Expr, n: i64) -> Result<Expr>;
}

impl RootofApproxContext for crate::Context {
    fn crootof_eval_approx_mpf(&self, e: &Expr, n: i64) -> Result<(Mpf, Mpf, i64)> {
        let prec = mp::dps_to_prec(n);
        let (p, _) = self.rootof_parts(e)?;
        let real = self.crootof_is_real(e)?;
        let imaginary = !real && self.crootof_is_imaginary(e)?;
        // The coefficients by decreasing degree (`p(I*t)`'s for an
        // imaginary root).
        let mut terms: Vec<(usize, BigInt, BigInt)> =
            bela_polys::densebasic::dmp_to_dict(&p.rep, 0)
                .into_iter()
                .map(|(m, c)| {
                    let k = m[0];
                    let c = c.as_int().clone();
                    if !imaginary {
                        return (k, c, BigInt::zero());
                    }
                    // `c*(I*t)**k`: `I**k` is 1, I, -1, -I.
                    match k % 4 {
                        0 => (k, c, BigInt::zero()),
                        1 => (k, BigInt::zero(), c),
                        2 => (k, -c, BigInt::zero()),
                        _ => (k, BigInt::zero(), -c),
                    }
                })
                .collect();
        terms.sort_by_key(|t| std::cmp::Reverse(t.0));
        let f = Lambda { terms };
        let mut interval = self.crootof_interval(e)?;
        let root = loop {
            let found = match &interval {
                Interval::Real(r) if real => {
                    let (a, b) = (mpf_of(&r.a(), prec)?, mpf_of(&r.b(), prec)?);
                    if a == b {
                        break V::R(a);
                    }
                    let x0 = mpf_of(&r.center(), prec)?;
                    let q =
                        mp::mpf_div(&mpf_of(&r.dx(), prec)?, &int_mpf(&BigInt::from(4)), prec, N)
                            .map_err(mperr)?;
                    let x1 = mp::mpf_add(&x0, &q, prec, N);
                    findroot(&f, V::R(x0), V::R(x1), prec)?.filter(|root| {
                        root.im().is_zero()
                            && mp::mpf_le(&a, &root.re())
                            && mp::mpf_le(&root.re(), &b)
                    })
                }
                Interval::Complex(z) if imaginary => {
                    let (a, b) = (mpf_of(&z.ay(), prec)?, mpf_of(&z.by(), prec)?);
                    if a == b {
                        break V::C((zero(), a));
                    }
                    let x0 = mpf_of(&z.center().1, prec)?;
                    let q =
                        mp::mpf_div(&mpf_of(&z.dy(), prec)?, &int_mpf(&BigInt::from(4)), prec, N)
                            .map_err(mperr)?;
                    let x1 = mp::mpf_add(&x0, &q, prec, N);
                    // `bool(root.imag) != is_real and a <= root <= b`: a
                    // real root is refused, a complex one can't be
                    // compared (SymPy's TypeError).
                    match findroot(&f, V::R(x0), V::R(x1), prec)? {
                        Some(r) if !r.im().is_zero() => {
                            return Err(Error::Type(
                                "no ordering relation is defined for complex numbers".into(),
                            ));
                        }
                        _ => None,
                    }
                }
                Interval::Complex(z) => {
                    let (ax, bx) = (mpf_of(&z.ax(), prec)?, mpf_of(&z.bx(), prec)?);
                    let (ay, by) = (mpf_of(&z.ay(), prec)?, mpf_of(&z.by(), prec)?);
                    if ax == bx && ay == by {
                        break V::C((ax, ay));
                    }
                    let c = z.center();
                    let x0: Mpc = (mpf_of(&c.0, prec)?, mpf_of(&c.1, prec)?);
                    let d: Mpc = (mpf_of(&z.dx(), prec)?, mpf_of(&z.dy(), prec)?);
                    let d4 =
                        mc::mpc_div_mpf(&d, &int_mpf(&BigInt::from(4)), prec, N).map_err(mperr)?;
                    let x1 = mc::mpc_add(&x0, &d4, prec, N);
                    findroot(&f, V::C(x0), V::C(x1), prec)?.filter(|root| {
                        let (re, im) = (root.re(), root.im());
                        mp::mpf_le(&ax, &re)
                            && mp::mpf_le(&re, &bx)
                            && mp::mpf_le(&ay, &im)
                            && mp::mpf_le(&im, &by)
                    })
                }
                Interval::Real(_) => None,
            };
            if let Some(r) = found {
                break r;
            }
            interval = match interval {
                Interval::Real(r) => Interval::Real(r.refine()),
                Interval::Complex(z) => {
                    Interval::Complex(z.refine().map_err(crate::poly::poly_err)?)
                }
            };
        };
        self.crootof_set_interval(e, interval)?;
        Ok((root.re(), root.im(), prec))
    }
    fn crootof_eval_approx(&self, e: &Expr, n: i64) -> Result<Expr> {
        let (re, im, prec) = self.crootof_eval_approx_mpf(e, n)?;
        // SymPy Float results round to the requested precision; the raw
        // mpmath result above deliberately keeps the solver's guard bits.
        let norm = |x: Mpf| -> Mpf {
            if x.is_zero() {
                x
            } else {
                mp::normalize(x.sign, x.man, x.exp, x.bc, prec, N)
            }
        };
        let (re, im) = (norm(re), norm(im));
        let x = if re.is_zero() {
            self.zero()
        } else {
            self.float_mpf(re, prec, false)
        };
        let y = if im.is_zero() {
            self.zero()
        } else {
            self.float_mpf(im, prec, false)
        };
        let iy = self.mul_(vec![self.special(crate::Special::ImaginaryUnit), y]);
        Ok(self.add_(vec![x, iy]))
    }
}
