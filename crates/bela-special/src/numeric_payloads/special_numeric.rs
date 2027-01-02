//! `_eval_evalf` of the special functions: mpmath's functions (ported in
//! `bela_mp::special`), and the overrides of SymPy's classes (`Ei` on
//! the negative real axis, `Li`, `dirichlet_eta`, the incomplete gamma
//! functions, `meijerg`'s branch, the polar helpers).
//!
//! The class payload uses the kernel's generic numeric conversion bridge.
#[allow(unused_imports)]
use crate::prelude::*;

use super::*;
use crate::build::evalf::numeric_bridge::{from_num, to_num};
use crate::build::evalf::strip_end::Amplitude;
use crate::build::hyper_node::{hyper_parts, meijerg_parts};
use crate::number::Integer;
use bela_mp::mpc::{mpc_abs, mpc_add, mpc_cos, mpc_mul, mpc_sin};
use bela_mp::special::{self as sp, Num};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumericPayloadsSpecialNumericContext {
    /// `meijerg(args)` at the polar argument `znum*exp_polar(I*branch)`,
    /// `znum` a number on the principal branch and `branch` real: the tail
    /// of `meijerg._eval_evalf`. The integral branch check (bela) calls it
    /// with `znum` and `branch` read off an argument whose substitution
    /// distributed the polar factor over a sum.
    fn meijerg_branch_value(
        &self,
        args: &[Expr],
        znum: &Expr,
        branch: &Expr,
        prec: i64,
    ) -> Option<Expr>;
    /// `hyper(args)` at the number `z` in place of its argument, as
    /// `Function._eval_evalf` evaluates it (the integral branch check).
    fn hyper_value_at(&self, args: &[Expr], z: &Expr, prec: i64) -> Option<Expr>;
    /// `jn_zeros(n, k, dps=dps)`: the first `k` zeros of `jn(n, z)`,
    /// `besseljzero(n + 0.5, l)` at mpmath's default precision.
    fn jn_zeros(&self, n: f64, k: &Integer, dps: i64) -> crate::Result<Vec<Expr>>;
}

impl NumericPayloadsSpecialNumericContext for crate::Context {
    fn meijerg_branch_value(
        &self,
        args: &[Expr],
        znum: &Expr,
        branch: &Expr,
        prec: i64,
    ) -> Option<Expr> {
        let pi = self.special(Special::Pi);
        let q = self.func_(Func::Abs, vec![self.div_(branch, &pi)]);
        let n = self.add_(vec![self.func_(Func::Ceiling, vec![q]), self.one()]);
        let ib = self.div_(&self.mul_(vec![self.imaginary_unit(), branch.clone()]), &n);
        let znum = self.mul_(vec![
            self.pow_(znum, &self.div_(&self.one(), &n)),
            self.func_(Func::Exp, vec![ib]),
        ]);
        let zv = self.sp_arg(&znum, prec)?;
        let r = self.sp_arg(&self.div_(&self.one(), &n), prec)?;
        let [an, ao, bm, bo] = meijerg_parts(args);
        let (an, ao) = (self.sp_args(an, prec)?, self.sp_args(ao, prec)?);
        let (bm, bo) = (self.sp_args(bm, prec)?, self.sp_args(bo, prec)?);
        self.sp_value(sp::meijerg(&an, &ao, &bm, &bo, &zv, &r, prec), prec)
    }
    fn hyper_value_at(&self, args: &[Expr], z: &Expr, prec: i64) -> Option<Expr> {
        let mut args = args.to_vec();
        *args.last_mut()? = z.clone();
        self.sp_mpmath(Func::Hyper, &args, prec)
    }
    fn jn_zeros(&self, n: f64, k: &Integer, dps: i64) -> crate::Result<Vec<Expr>> {
        let prec = mp::dps_to_prec(dps);
        // range(1, k + 1) is empty for every negative integer, including
        // counts outside machine range. Do not narrow before this decision.
        if k.is_negative() {
            return Ok(vec![]);
        }
        let k = k.to_i64().ok_or_else(|| {
            crate::Error::Overflow("Python int too large to convert to C long".into())
        })? as u64;
        let v = Num::R(mp::from_float(n + 0.5, 53, RND));
        (1..=k)
            .map(|l| {
                let r = sp::besseljzero(&v, l, 53)
                    .map_err(|e| crate::Error::InvalidArgument(format!("{e:?}")))?;
                Ok(self.mpmath_expr(from_num(r), prec))
            })
            .collect()
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumericPayloadsSpecialNumericContextInternal {
    /// `Function._eval_evalf` of a special function: mpmath's function of
    /// the arguments at five extra bits, at `prec`.
    fn sp_mpmath(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr>;
    /// `Function._eval_evalf` of an orthogonal polynomial of any degree:
    /// mpmath's `legendre`, `legenp`, `hermite`, `chebyt`, `chebyu`,
    /// `gegenbauer` or `jacobi` of the arguments at five extra bits.
    fn orthopoly_evalf(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr>;
    /// `Function._eval_evalf` of `zeta(s, a)`: `mpmath.zeta(s, a)` of the
    /// arguments at five extra bits, including numeric poles and exceptions.
    fn hurwitz_mpmath(&self, args: &[Expr], prec: i64) -> Option<Expr>;
    /// `f(*args)._eval_evalf(prec)` of a special function.
    fn special_eval_evalf_run(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr>;
    /// The Appell function of numbers, or `None` (the function stays) where
    /// it is infinite or its digits cannot be reached.
    fn appellf1_value(&self, args: &[Expr], prec: i64) -> Option<Expr>;
    /// `meijerg._eval_evalf`: the branch of the argument goes into `r`.
    fn hyper_evalf(&self, args: &[Expr], prec: i64) -> Option<Expr>;
    fn meijerg_evalf(&self, args: &[Expr], prec: i64) -> Option<Expr>;
}

/// Whether a rounded amplitude can be on either side of the end of a strip,
/// where the real part is an odd multiple of `pi/2`.
fn at_the_end_of_a_strip(z: &Num, prec: i64) -> bool {
    let Num::C(z) = z else {
        return false;
    };
    let (re, im) = mpc_cos(z, prec, RND);
    let bound = mp::mpf_shift(&mp::mpf_abs(&im, 0, RND), 4 - prec);
    !mp::mpf_gt(&mp::mpf_abs(&re, 0, RND), &bound)
}

/// Near a zero of the Carlson radicand, the endpoint term depends on its
/// square root. An input error of order 2^-p can then cost half the bits,
/// even when cancellation inside the Carlson algorithms is fully guarded.
fn near_elliptic_turn(z: &Num, m: &Num, prec: i64) -> bool {
    let complex = |v: &Num| match v {
        Num::R(x) => (x.clone(), Mpf::zero()),
        Num::C(z) => z.clone(),
    };
    let s = mpc_sin(&complex(z), prec, RND);
    let (re, im) = mpc_mul(&complex(m), &mpc_mul(&s, &s, prec, RND), prec, RND);
    let re = mp::mpf_sub(&Mpf::one(), &re, prec, RND);
    let bound = mp::mpf_shift(&Mpf::one(), -8);
    [re, im]
        .iter()
        .all(|x| mp::mpf_le(&mp::mpf_abs(x, 0, RND), &bound))
}

/// The rounded amplitude `z` of an elliptic integral, on the right side of a
/// cut that it is exactly on: where `1 - p*sin(z)**2`, for the first of the
/// `parameters` that makes it negative, has a positive imaginary part. `z` has
/// some more bits than `prec`, at which it is moved.
fn on_right_side(z: &Num, place: Amplitude, parameters: &[&Num], prec: i64) -> Num {
    let Num::C(z) = z else {
        return z.clone();
    };
    let (which, turned) = match place {
        Amplitude::Cut(which) => (which, false),
        Amplitude::Turned(which) => (which, true),
        Amplitude::Imaginary => return Num::C((Mpf::zero(), z.1.clone())),
    };
    let work = prec + 10;
    let sine = mpc_sin(z, work, RND);
    let double = mpc_sin(&mpc_add(z, z, work, RND), work, RND);
    for (p, _) in parameters.iter().zip(which).filter(|(_, real)| *real) {
        let p = match p {
            Num::R(re) => (re.clone(), Mpf::zero()),
            Num::C(p) => p.clone(),
        };
        let product = mpc_mul(&p, &mpc_mul(&sine, &sine, work, RND), work, RND);
        let small = mp::mpf_shift(&mp::mpf_abs(&product.0, 0, RND), -prec / 2);
        if !mp::mpf_gt(&product.0, &Mpf::one())
            || mp::mpf_gt(&mp::mpf_abs(&product.1, 0, RND), &small)
        {
            continue;
        }
        // The derivative of the product: a step along `-I*conjugate(slope)`
        // moves `1 - p*sin(z)**2` straight up.
        let (re, im) = mpc_mul(&p, &double, work, RND);
        let Ok(size) = mpc_abs(&(re.clone(), im.clone()), work, RND) else {
            continue;
        };
        if size.is_zero() {
            continue;
        }
        let length = mp::mpf_shift(&mp::mpf_abs(&z.0, 0, RND), 1 - prec);
        let length = mp::mpf_add(
            &length,
            &mp::mpf_shift(&mp::mpf_abs(&z.1, 0, RND), 1 - prec),
            work,
            RND,
        );
        let step = |x: &Mpf| {
            let along = mp::mpf_mul(x, &length, work, RND);
            Some(mp::mpf_neg(
                &mp::mpf_div(&along, &size, work, RND).ok()?,
                0,
                RND,
            ))
        };
        if let (Some(a), Some(b)) = (step(&im), step(&re)) {
            return Num::C(mpc_add(z, &(a, b), work, RND));
        }
    }
    if turned {
        // There is no cut, but the strips on both sides must not be mixed.
        let inward = mp::mpf_shift(&z.0, 3 - prec);
        return Num::C((mp::mpf_sub(&z.0, &inward, work, RND), z.1.clone()));
    }
    Num::C(z.clone())
}

impl NumericPayloadsSpecialNumericContextInternal for crate::Context {
    fn sp_mpmath(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        use Func as F;
        if f == F::Hyper {
            let (ap, bq, z) = hyper_parts(args);
            let (ap, bq) = (self.sp_args(ap, prec + 5)?, self.sp_args(bq, prec + 5)?);
            let z = self.sp_arg(z, prec + 5)?;
            return self.sp_value(sp::hyper(&ap, &bq, &z, prec), prec);
        }
        if matches!(
            f,
            F::JacobiSn | F::JacobiCn | F::JacobiDn | F::JacobiAmplitude
        ) {
            return crate::jacobi_elliptic::evalf(self, f, args, prec);
        }
        if f == F::Appellf1 {
            return self.appellf1_value(args, prec);
        }
        if let (F::EllipticPi, [n, z, _]) = (f, args) {
            // At the pole itself the integral is infinite.
            let square = self.pow_(&self.func_(F::Sin, vec![z.clone()]), &self.int(2));
            let past = self.add_(vec![self.mul_(vec![n.clone(), square]), self.int(-1)]);
            if facts(&past).zero() == Some(true) {
                return None;
            }
        }
        let mut a = self.sp_function_args(args, prec + 5)?;
        let amplitude = match (f, args) {
            (F::EllipticF | F::EllipticE, [z, m]) => self.elliptic_amplitude(z, &[m]),
            (F::EllipticPi, [n, z, m]) => self.elliptic_amplitude(z, &[m, n]),
            _ => None,
        };
        let incomplete = match f {
            F::EllipticF | F::EllipticE => args.len() == 2,
            F::EllipticPi => args.len() == 3,
            _ => false,
        };
        let amplitude = amplitude.or_else(|| {
            let end = incomplete && at_the_end_of_a_strip(&a[a.len() - 2], prec);
            end.then_some(Amplitude::Turned([false; 2]))
        });
        let work = if incomplete && near_elliptic_turn(&a[a.len() - 2], a.last()?, prec + 5) {
            // Reevaluate the original expressions, not their rounded values.
            // Doubling the working precision covers the square-root loss even
            // at the exact turning point, on either side of the cut.
            prec.checked_mul(2)?.checked_add(24)?
        } else {
            prec
        };
        if let Some(place) = amplitude {
            a = self.sp_function_args(args, work + 12)?;
            let at = a.len() - 2;
            let parameters: Vec<&Num> = [a.get(at + 1), a.first().filter(|_| at > 0)]
                .into_iter()
                .flatten()
                .collect();
            a[at] = on_right_side(&a[at], place, &parameters, work + 8);
        } else if work != prec {
            a = self.sp_function_args(args, work + 5)?;
        }
        let v = match f {
            F::Erf => sp::erf(&a[0], prec),
            F::Erfc => sp::erfc(&a[0], prec),
            F::Erfi => sp::erfi(&a[0], prec),
            F::Erfinv => sp::erfinv(&a[0], prec),
            F::Ei => sp::ei(&a[0], prec),
            F::Expint => sp::expint(&a[0], &a[1], prec),
            F::LogIntegral => sp::li(&a[0], false, prec),
            F::Si => sp::si(&a[0], prec),
            F::Ci => sp::ci(&a[0], prec),
            F::Shi => sp::shi(&a[0], prec),
            F::Chi => sp::chi(&a[0], prec),
            F::Fresnels => sp::fresnels(&a[0], prec),
            F::Fresnelc => sp::fresnelc(&a[0], prec),
            F::Polylog => sp::polylog(&a[0], &a[1], prec),
            F::Lerchphi => sp::lerchphi(&a[0], &a[1], &a[2], prec),
            F::Stieltjes => {
                let one = Num::R(Mpf::one());
                sp::stieltjes(&a[0], a.get(1).unwrap_or(&one), prec)
            }
            // betainc_mpmath_fix
            F::Betainc | F::BetaincRegularized => {
                if a[2] == a[3] {
                    Ok(Num::R(Mpf::zero()))
                } else {
                    let reg = f == F::BetaincRegularized;
                    sp::betainc(&a[0], &a[1], &a[2], &a[3], reg, prec)
                }
            }
            F::OwensT => sp::owens_t(&a[0], &a[1], prec),
            F::Besselj => sp::besselj(&a[0], &a[1], prec),
            F::Bessely => sp::bessely(&a[0], &a[1], prec),
            F::Besseli => sp::besseli(&a[0], &a[1], prec),
            F::Besselk => sp::besselk(&a[0], &a[1], prec),
            F::Hankel1 => sp::hankel1(&a[0], &a[1], prec),
            F::Hankel2 => sp::hankel2(&a[0], &a[1], prec),
            F::Airyai => sp::airyai(&a[0], 0, prec),
            F::Airybi => sp::airybi(&a[0], 0, prec),
            F::EllipticK => sp::ellipk(&a[0], prec),
            F::EllipticF => sp::ellipf(&a[0], &a[1], work),
            F::EllipticE => match a.len() {
                1 => sp::ellipe(None, &a[0], prec),
                _ => sp::ellipe(Some(&a[0]), &a[1], work),
            },
            F::EllipticPi => match a.len() {
                2 => sp::ellippi(&a[0], None, &a[1], prec),
                _ => sp::ellippi(&a[0], Some(&a[1]), &a[2], work),
            },
            F::LambertW => {
                let k = match args.get(1).map(Expr::node) {
                    None => 0,
                    Some(Node::Number(crate::number::Number::Integer(k))) => k.to_i64()?,
                    Some(_) => return None,
                };
                sp::lambertw(&a[0], k, prec)
            }
            _ => return None,
        };
        self.sp_value(v, prec)
    }
    fn appellf1_value(&self, args: &[Expr], prec: i64) -> Option<Expr> {
        // Close to 1 the function changes with the distance from it, so that
        // needs the bits.
        for extra in [30, 130, 1030] {
            let a = self.sp_function_args(args, prec + extra)?;
            let [_, _, _, _, x, y] = &a[..] else {
                return None;
            };
            let bound = mp::mpf_shift(&Mpf::one(), 20 - extra);
            let close = |z: &Num, exact: &Expr| {
                let (re, im) = match z {
                    Num::R(re) => (re.clone(), Mpf::zero()),
                    Num::C(z) => z.clone(),
                };
                let near = |x: &Mpf| mp::mpf_le(&mp::mpf_abs(x, 0, RND), &bound);
                near(&mp::mpf_sub(&re, &Mpf::one(), prec, RND)) && near(&im) && !exact.is_one()
            };
            if close(x, &args[4]) || close(y, &args[5]) {
                continue;
            }
            return match sp::appellf1(&a[0], &a[1], &a[2], &a[3], x, y, prec) {
                Err(mp::MpError::Memory) => self.sp_value(Err(mp::MpError::Memory), prec),
                Err(_) => None,
                value => self.sp_value(value, prec),
            };
        }
        None
    }
    fn orthopoly_evalf(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        use Func as F;
        if let (F::Laguerre, [n, z]) = (f, args) {
            if !args.iter().all(|a| facts(a).finite() == Some(true)) {
                return None;
            }
            // The ordinary Laguerre function is the associated one at
            // alpha=0, so its normalized series is exactly 1F1(-n; 1; z).
            let a = self.sp_arg(&self.neg_(n), prec + 5)?;
            let b = Num::R(Mpf::one());
            let z = self.sp_arg(z, prec + 5)?;
            return match sp::hyper(&[a], &[b], &z, prec) {
                Err(sp::MEMORY_ERROR) => self.sp_value(Err(sp::MEMORY_ERROR), prec),
                Err(_) => None,
                value => self.sp_value(value, prec),
            };
        }
        if !matches!(
            f,
            F::Legendre
                | F::AssocLegendre
                | F::Hermite
                | F::ChebyshevT
                | F::ChebyshevU
                | F::Gegenbauer
                | F::Jacobi
        ) {
            return None;
        }
        let a = self.sp_function_args(args, prec + 5)?;
        let v = match f {
            F::Legendre => sp::legendre(&a[0], &a[1], prec),
            F::AssocLegendre => sp::legenp(&a[0], &a[1], &a[2], prec),
            F::Hermite => sp::hermite(&a[0], &a[1], prec),
            F::ChebyshevT => sp::chebyt(&a[0], &a[1], prec),
            F::ChebyshevU => sp::chebyu(&a[0], &a[1], prec),
            F::Gegenbauer => sp::gegenbauer(&a[0], &a[1], &a[2], prec),
            _ => sp::jacobi(&a[0], &a[1], &a[2], &a[3], prec),
        };
        self.sp_value(v, prec)
    }
    fn hurwitz_mpmath(&self, args: &[Expr], prec: i64) -> Option<Expr> {
        let a = self.sp_function_args(args, prec + 5)?;
        let v = match sp::zeta(&a[0], &a[1], prec) {
            Ok(value) => value,
            Err(error) => {
                let error = if error == sp::NO_CONVERGENCE {
                    crate::Error::NoConvergence("zeta: too much cancellation".into())
                } else if error == bela_mp::mpf::MpError::ZeroDivision {
                    crate::Error::ZeroDivision(String::new())
                } else {
                    return self.sp_value(Err(error), prec);
                };
                crate::build::defer_error(error);
                return None;
            }
        };
        let (re, im) = match &v {
            Num::R(m) => (m.clone(), Mpf::zero()),
            Num::C(z) => z.clone(),
        };
        if re.is_nan() && (im.is_nan() || im.is_zero()) {
            return Some(self.nan());
        }
        if re.is_nan() {
            return None;
        }
        self.sp_value(Ok(v), prec)
    }
    fn special_eval_evalf_run(&self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        use Func as F;
        match f {
            // digamma/trigamma._eval_evalf: polygamma(k, z).evalf()
            F::Digamma | F::Trigamma => {
                let k = self.int(if f == F::Digamma { 0 } else { 1 });
                let p = self.func_(F::Polygamma, vec![k, args[0].clone()]);
                self.eval_evalf(&p, prec)
            }
            // Li._eval_evalf: self.rewrite(li).evalf(prec)
            F::OffsetLogIntegral => {
                let r = self.sub_(
                    &self.func_(F::LogIntegral, vec![args[0].clone()]),
                    &self.func_(F::LogIntegral, vec![self.int(2)]),
                );
                self.eval_evalf(&r, prec)
            }
            // dirichlet_eta._eval_evalf: self.rewrite(zeta)._eval_evalf(prec)
            F::DirichletEta => {
                if !args.iter().all(is_number) {
                    return None;
                }
                // This is the existing function's numeric override. Running
                // its constructor here re-enters automatic Float evaluation.
                let e = self.intern(Node::Func(f, args.to_vec().into()));
                let r = self.rewrite(&e, bela_core::rewrite::Target::Zeta).ok()?;
                self.eval_evalf(&r, prec)
            }
            // Ei._eval_evalf: on the branch through polar_lift(-1), add I*pi
            F::Ei => {
                // `self.args[0]/polar_lift(-1)` first, by Python's operator
                // (an AccumBounds argument raises ValueError there).
                let pl = self.func_(F::PolarLift, vec![self.int(-1)]);
                let q = match self.py_div(&args[0], &pl) {
                    Ok(q) => q,
                    Err(e) => {
                        crate::build::defer_error(e);
                        return None;
                    }
                };
                let positive = facts(&q).positive() == Some(true);
                let v = self.sp_mpmath(f, args, prec)?;
                if positive {
                    let ipi = self.mul_(vec![self.imaginary_unit(), self.special(Special::Pi)]);
                    let ipi = self.eval_evalf(&ipi, prec)?;
                    return Some(self.add_(vec![v, ipi]));
                }
                Some(v)
            }
            // gammainc(a, z, inf) and gammainc(a, 0, z), at `prec`
            F::Uppergamma | F::Lowergamma => {
                if !args.iter().all(is_number) {
                    return None;
                }
                if f == F::Lowergamma
                    && facts(&args[0]).integer() == Some(true)
                    && facts(&args[0]).positive() == Some(false)
                    && facts(&args[1]).positive() == Some(false)
                {
                    // Infinite, in a direction that depends on the path.
                    return None;
                }
                // Unlike Function._eval_evalf's argument-conversion try block,
                // incomplete gamma's override lets conversion ValueErrors out.
                let arg = |x: &Expr| self.to_mpmath_checked(x, prec, true).map(to_num);
                let a = arg(&args[0])?;
                let z = arg(&args[1])?;
                let v = if f == F::Uppergamma {
                    sp::gammainc(&a, Some(&z), Some(&Num::R(Mpf::inf())), false, prec)
                } else {
                    sp::gammainc(&a, Some(&Num::R(Mpf::zero())), Some(&z), false, prec)
                };
                self.sp_value(v, prec)
            }
            F::Meijerg => self.meijerg_evalf(args, prec),
            // airyaiprime._eval_evalf: mp.airyai(z, derivative=1) at `prec`
            F::Airyaiprime | F::Airybiprime => {
                let z = self.sp_arg(&args[0], prec)?;
                let v = if f == F::Airyaiprime {
                    sp::airyai(&z, 1, prec)
                } else {
                    sp::airybi(&z, 1, prec)
                };
                self.sp_value(v, prec)
            }
            // jn._eval_evalf: self.rewrite(besselj)._eval_evalf(prec)
            F::Jn | F::Yn | F::Hn1 | F::Hn2 => {
                // The Jn-to-J identity is valid at noninteger orders too;
                // in particular an integer I order rewrites to half-integer jn.
                if f != F::Jn && !crate::build::func_util::is_integer_lit(&args[0]) {
                    return None;
                }
                let g = if f == F::Yn { F::Bessely } else { F::Besselj };
                let e = self.intern(Node::Func(f, args.to_vec().into()));
                let r = self.rewrite(&e, bela_core::rewrite::Target::Fn(g)).ok()?;
                self.eval_evalf(&r, prec)
            }
            F::Marcumq | F::BesseliTractable | F::BesselkTractable => None,
            F::Erf2 | F::Erfcinv | F::Erf2inv | F::Erfs | F::Eis | F::RiemannXi => None,
            F::Hyper => self.hyper_evalf(args, prec),
            _ => self.sp_mpmath(f, args, prec),
        }
    }
    /// `hyper` of a polar number. The series has one value around zero, so the
    /// function takes that of the ordinary number, also past the unit circle,
    /// where it is continued along the ray. A series that converges nowhere is
    /// no such function.
    fn hyper_evalf(&self, args: &[Expr], prec: i64) -> Option<Expr> {
        let [above, below, z] = args else {
            return self.sp_mpmath(Func::Hyper, args, prec);
        };
        let polar = crate::traverse::post_order(std::slice::from_ref(z))
            .iter()
            .any(|n| matches!(n.node(), Node::Func(Func::ExpPolar, _)));
        if !polar || above.args().len() > below.args().len() + 1 {
            return self.sp_mpmath(Func::Hyper, args, prec);
        }
        self.hyper_value_at(args, &self.unpolarify_(z), prec)
    }
    fn meijerg_evalf(&self, args: &[Expr], prec: i64) -> Option<Expr> {
        let z = &args[2];
        let znum = self.eval_evalf(z, prec).unwrap_or_else(|| z.clone());
        let mut branch = self.zero();
        let mut znum = znum;
        let factors = self.make_mul_args(&znum);
        let polar: Vec<&Expr> = factors
            .iter()
            .filter(|x| matches!(x.node(), Node::Func(Func::ExpPolar, _)))
            .collect();
        if !polar.is_empty() {
            if polar.len() != 1 {
                return None;
            }
            branch = self.div_(&polar[0].args()[0], &self.imaginary_unit());
            let rest: Vec<Expr> = factors
                .iter()
                .filter(|x| !matches!(x.node(), Node::Func(Func::ExpPolar, _)))
                .cloned()
                .collect();
            znum = self.mul_(rest);
        }
        self.meijerg_branch_value(args, &znum, &branch, prec)
    }
}

#[cfg(test)]
mod count_tests {
    use super::*;
    use crate::expr::Context;

    #[test]
    fn jn_zeros_nonpositive_counts_are_empty_before_narrowing() {
        crate::install();
        let c = Context::new();
        for count in [
            Integer::from(-1),
            Integer::from(-2),
            Integer::from_big("-1000000000000000000000000000000".parse().unwrap()),
            Integer::ZERO,
        ] {
            assert!(c.jn_zeros(0.0, &count, 15).unwrap().is_empty());
        }
    }
}
