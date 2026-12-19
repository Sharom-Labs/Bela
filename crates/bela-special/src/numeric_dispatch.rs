//! Class-specific numeric overrides, preserving binary precision and tri-state handling.
use crate::assume::is_number;
use crate::expr::{Context, Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;
use bela_mp::context::MpNum;

/// None: generic Function conversion; Some(None): this class handled the
/// request but has no numeric value. Do not retry such a request generically.
pub fn payload_evalf(c: &Context, f: Func, args: &[Expr], prec: i64) -> Option<Option<Expr>> {
    if f == Func::Zeta && args.len() == 2 && !args[1].is_one() {
        return Some(c.hurwitz_mpmath(args, prec));
    }
    if f.is_comb_number() || f == Func::Harmonic {
        return Some(c.numbers_eval_evalf(f, args, prec));
    }
    if f.is_special_fn()
        && !matches!(
            f,
            Func::ExpPolar
                | Func::PolarLift
                | Func::PeriodicArgument
                | Func::PrincipalBranch
                | Func::Sinc
                | Func::Rem
        )
    {
        return Some(c.special_eval_evalf_run(f, args, prec));
    }
    if f == Func::Catalan {
        // catalan._eval_evalf: self.rewrite(gamma)._eval_evalf(prec)
        return Some((|| {
            if !is_number(&args[0]) {
                return None;
            }
            let rw = c.catalan_as_gamma(&args[0]);
            c.eval_evalf(&rw, prec)
        })());
    }
    if f == Func::Polygamma {
        // polygamma._eval_evalf: twelve extra bits, outside Function's
        // argument-conversion ValueError catch, including noninteger orders.
        return Some((|| {
            if !args.iter().all(is_number) {
                return None;
            }
            let s = c.to_mpmath_checked(&args[0], prec + 12, true)?;
            let z = c.to_mpmath_checked(&args[1], prec + 12, true)?;
            match super::numeric_payloads::gamma_numeric::polygamma_mpmath(&s, &z, prec)? {
                None => Some(c.zoo()),
                Some(v) => Some(c.mpmath_expr(v, prec)),
            }
        })());
    }
    if f.is_orthopoly() {
        return Some((|| {
            if f == Func::Laguerre && c.function_mpmath_args(args, prec + 5).is_some() {
                crate::build::defer_error(crate::Error::Type(
                    "laguerre() missing 1 required positional argument: 'z'".into(),
                ));
                return None;
            }
            c.orthopoly_evalf(f, args, prec)
        })());
    }
    None
}

pub fn payload_mpmath(f: Func, args: &[MpNum], prec: i64) -> Option<MpNum> {
    super::numeric_payloads::gamma_numeric::gamma_mpmath_call(f, args, prec)
}
