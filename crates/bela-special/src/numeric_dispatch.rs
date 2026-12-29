//! Class-specific numeric overrides, preserving binary precision and tri-state handling.
use crate::assume::is_number;
use crate::expr::{Context, Expr, Func};
#[allow(unused_imports)]
use crate::prelude::*;
use bela_mp::context::MpNum;

/// None: generic Function conversion; Some(None): this class handled the
/// request but has no numeric value. Do not retry such a request generically.
///
/// The numeric kernels are written for finite arguments. At others they may
/// fail (an undefined magnitude), sum a series that never converges, or use
/// the finite part alone. None of that is the caller's error: where there is
/// no number, the value is NaN.
pub fn payload_evalf(c: &Context, f: Func, args: &[Expr], prec: i64) -> Option<Option<Expr>> {
    let nowhere = args.iter().any(|a| match place(a) {
        Place::Undefined => true,
        // Its kernel takes the limit in that direction.
        Place::ComplexDirection => f != Func::LambertW,
        Place::RealEnd => f == Func::Polylog,
        // Ever larger values, or poles all the way out.
        Place::NegativeEnd => matches!(f, Func::Polylog | Func::Polygamma),
        Place::Elsewhere => false,
    });
    if nowhere && has_class_evalf(f, args) && args.iter().all(is_number_or_list) {
        return Some(Some(c.nan()));
    }
    let failed_before = crate::build::deferred_error_pending();
    let value = class_evalf(c, f, args, prec);
    if failed_before || !crate::build::deferred_error_pending() || !args.iter().any(is_nonfinite) {
        return value;
    }
    match crate::build::take_deferred_error() {
        Some(
            crate::Error::Type(_)
            | crate::Error::InvalidArgument(_)
            | crate::Error::UnboundLocal(_)
            | crate::Error::NoConvergence(_)
            | crate::Error::ZeroDivision(_)
            | crate::Error::Unsupported(_),
        ) => Some(Some(c.nan())),
        Some(error) => {
            crate::build::defer_error(error);
            value
        }
        None => value,
    }
}

/// Whether [`class_evalf`] handles `f`.
fn has_class_evalf(f: Func, args: &[Expr]) -> bool {
    f == Func::Zeta && args.len() == 2 && !args[1].is_one()
        || f.is_comb_number()
        || matches!(f, Func::Harmonic | Func::Catalan | Func::Polygamma)
        || is_special(f)
        || f.is_orthopoly()
}

fn is_special(f: Func) -> bool {
    f.is_special_fn()
        && !matches!(
            f,
            Func::ExpPolar
                | Func::PolarLift
                | Func::PeriodicArgument
                | Func::PrincipalBranch
                | Func::Sinc
                | Func::Rem
        )
}

/// A number, or the parameters of a hypergeometric function.
fn is_number_or_list(e: &Expr) -> bool {
    use crate::expr::{Compound, Node};
    match e.node() {
        Node::Compound(Compound::Tuple, items) => items.iter().all(is_number_or_list),
        _ => is_number(e),
    }
}

/// Where an argument written with an infinity or NaN lies.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Undefined,
    /// `I*oo`, or a finite number plus that.
    ComplexDirection,
    RealEnd,
    NegativeEnd,
    Elsewhere,
}

/// The place of `e` as far as its own terms and factors show, whatever the
/// size of `e`.
fn place(e: &Expr) -> Place {
    use crate::expr::{Node, Special};
    let special =
        |e: &Expr, wanted: &[Special]| matches!(e.node(), Node::Special(s) if wanted.contains(s));
    let ends = [Special::Infinity, Special::NegativeInfinity];
    match e.node() {
        Node::Special(Special::NaN) => Place::Undefined,
        Node::Special(Special::Infinity) => Place::RealEnd,
        Node::Special(Special::NegativeInfinity) => Place::NegativeEnd,
        Node::Mul(_) => {
            let factors = e.args();
            if factors.iter().any(|a| special(a, &ends))
                && factors
                    .iter()
                    .any(|a| special(a, &[Special::ImaginaryUnit]))
            {
                Place::ComplexDirection
            } else {
                Place::Elsewhere
            }
        }
        Node::Add(_)
            if e.args().iter().any(|a| {
                matches!(a.node(), Node::Mul(_)) && place(a) == Place::ComplexDirection
            }) =>
        {
            Place::ComplexDirection
        }
        _ => Place::Elsewhere,
    }
}

/// Whether an infinity or NaN occurs in `e`.
fn is_nonfinite(e: &Expr) -> bool {
    use crate::expr::{Node, Special};
    match e.node() {
        Node::Special(s) => matches!(
            s,
            Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity | Special::NaN
        ),
        _ => e.args().iter().any(is_nonfinite),
    }
}

fn class_evalf(c: &Context, f: Func, args: &[Expr], prec: i64) -> Option<Option<Expr>> {
    if f == Func::Zeta && args.len() == 2 && !args[1].is_one() {
        return Some(c.hurwitz_mpmath(args, prec));
    }
    if f.is_comb_number() || f == Func::Harmonic {
        return Some(c.numbers_eval_evalf(f, args, prec));
    }
    if is_special(f) {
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
