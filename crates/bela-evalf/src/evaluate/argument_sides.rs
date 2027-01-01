//! The side of a branch cut for an argument with a part that may be zero.
//!
//! A part that is zero, but is not written so, evaluates to rounding error, whose
//! sign says nothing. Where the part is proved to be zero, the function is given
//! the other part alone, and has the value of its cut. Otherwise no digit is
//! known of what depends on the side, also not in a function around it.

use super::function_accuracy::{ARGUMENT_BITS, COMMON_BITS, Measuring, Parts, measuring, parts_of};
use super::*;

/// A part with so few bits stands for one without any: functions return 1 bit
/// for it, and roots and logarithms of that seem to have a little more.
const NO_DIGITS: i64 = 2;

thread_local! {
    /// What stands for an argument in the measurement in progress, which
    /// evaluates the functions inside of each other at many precisions.
    static ON_AXES: std::cell::RefCell<std::collections::HashMap<Expr, Option<Expr>>> =
        std::cell::RefCell::default();
}

/// Forget the arguments of a measurement.
pub(super) fn clear() {
    ON_AXES.take();
}

/// `find(x)`, asked once in a measurement.
fn remembered(x: &Expr, find: impl FnOnce(&Expr) -> Option<Expr>) -> Option<Expr> {
    if !measuring() {
        return find(x);
    }
    if let Some(found) = ON_AXES.with_borrow(|known| known.get(x).cloned()) {
        return found;
    }
    let found = find(x);
    ON_AXES.with_borrow_mut(|known| known.insert(x.clone(), found.clone()));
    found
}

/// Functions evaluated as they are: exact, discrete, or with a rule of their
/// own for what they are given.
pub(super) fn unmeasured(f: Func) -> bool {
    f.is_nt_func()
        || f.is_comb_number()
        || matches!(
            f,
            Func::Abs
                | Func::Re
                | Func::Im
                | Func::Conjugate
                | Func::Transpose
                | Func::Adjoint
                | Func::Sign
                | Func::Arg
                | Func::Floor
                | Func::Ceiling
                | Func::Frac
                | Func::Min
                | Func::Max
                | Func::Piecewise
                | Func::Heaviside
                | Func::DiracDelta
                | Func::ExpPolar
                | Func::PolarLift
                | Func::PeriodicArgument
                | Func::PrincipalBranch
        )
}

/// Whether a function of one argument has no branch cut.
pub(super) fn is_single_valued(f: Func) -> bool {
    matches!(
        f,
        Func::Exp
            | Func::Sin
            | Func::Cos
            | Func::Tan
            | Func::Cot
            | Func::Sec
            | Func::Csc
            | Func::Sinh
            | Func::Cosh
            | Func::Tanh
            | Func::Coth
            | Func::Sech
            | Func::Csch
            | Func::Sinc
            | Func::Gamma
            | Func::Factorial
            | Func::Erf
            | Func::Erfc
            | Func::Erfi
            | Func::Si
            | Func::Shi
            | Func::Fresnels
            | Func::Fresnelc
            | Func::Airyai
            | Func::Airybi
            | Func::Airyaiprime
            | Func::Airybiprime
    )
}

impl Evaluator<'_> {
    /// The arguments with the real part, or `I` times the imaginary one, in
    /// place of a number for which the other part is proved to be zero, but
    /// evaluates to rounding error, and zero in place of one that is proved to
    /// be zero. `None` when there is none.
    pub(super) fn arguments_on_axes(self, args: &[Expr]) -> Option<Vec<Expr>> {
        let on_axis = |x: &Expr| -> Option<Expr> {
            if !self.is_unresolved(x) {
                return None;
            }
            let part = |f: Func| self.intern(Node::Func(f, vec![x.clone()].into()));
            let zero = |x: &Expr| kernel::ext::certified_sign::algebraic_zero(x) == Ok(Some(true));
            if self.has_zero_imaginary_part(x) {
                let re = part(Func::Re);
                let hidden_zero = self.is_unresolved(&re) && zero(x);
                return Some(if hidden_zero { self.zero() } else { re });
            }
            zero(&part(Func::Re)).then(|| self.mul_(vec![self.imaginary_unit(), part(Func::Im)]))
        };
        let found: Vec<_> = args.iter().map(|x| remembered(x, on_axis)).collect();
        found.iter().any(Option::is_some).then(|| {
            let kept = found.into_iter().zip(args);
            kept.map(|(new, old)| new.unwrap_or_else(|| old.clone()))
                .collect()
        })
    }

    /// The parts of a function that jump with the sign of a part of the
    /// argument of which no digit is known: it decides the side of a branch
    /// cut, or may be large itself. `None` when there are none.
    pub(super) fn jumps_at_unknown_side(
        self,
        f: Func,
        args: &[Expr],
        i: usize,
        prec: i64,
    ) -> Option<[bool; 2]> {
        let x = &args[i];
        let accuracy = self.least_accuracy(x)?;
        if accuracy > NO_DIGITS {
            return None;
        }
        let q =
            self.quietly(
                || match self.evalf_(x, prec + ARGUMENT_BITS, &mut Opts::default()) {
                    Ok(Res::Val(q)) => Some(q),
                    _ => None,
                },
            )?;
        let part = |part: Option<Mpf>, acc: i64| {
            let vague = part.is_some() && acc <= NO_DIGITS;
            (part.unwrap_or_else(Mpf::zero), vague)
        };
        let ((mut re, vague_re), (mut im, vague_im)) = (part(q.re, q.re_acc), part(q.im, q.im_acc));
        if is_inf_nan(&re) || is_inf_nan(&im) {
            return None;
        }
        let large = |x: &Mpf| !x.is_zero() && fastlog(Some(x)) > -COMMON_BITS;
        match (vague_re, vague_im) {
            (false, false) => return None,
            // A value on an unknown side, not the rounding error of a zero.
            (true, true) => return (large(&re) || large(&im)).then_some([true; 2]),
            _ => {}
        }
        let whole = large(if vague_re { &re } else { &im });
        if whole {
            // The part was rounded to the digits that it shows.
            let _measuring = Measuring::start();
            [re, im] = parts_of(self.measured_value(x, prec + ARGUMENT_BITS)?);
        }
        let mut moved = args.to_vec();
        let mut at = |sign: bool| -> Option<Parts> {
            let side = |x: &Mpf| {
                let size = mp::mpf_abs(x, 0, FAST);
                if sign {
                    mp::mpf_neg(&size, 0, FAST)
                } else {
                    size
                }
            };
            let z = if vague_re {
                (side(&re), im.clone())
            } else {
                (re.clone(), side(&im))
            };
            moved[i] = self.mpmath_expr(MpNum::C(z), prec);
            let v = self.quietly(|| self.function_eval_evalf_in_range(f, &moved, prec))?;
            self.numeric_parts(&v)
        };
        let (above, below) = (at(false)?, at(true)?);
        let noise = fastlog(Some(if vague_re { &re } else { &im }));
        let jumps = |i: usize| {
            let (a, b) = (&above[i], &below[i]);
            let difference = mp::mpf_sub(a, b, prec, FAST);
            // At a branch point a small change has a larger effect, about
            // its square root.
            let least = if whole {
                // The part itself is on an unknown side, and any change counts.
                fastlog(Some(a)).max(fastlog(Some(b))) - prec / 2
            } else {
                noise.clone().min(0.into()) / 4
            };
            !difference.is_zero() && fastlog(Some(&difference)) > least
        };
        let jumps = [jumps(0), jumps(1)];
        jumps.contains(&true).then_some(jumps)
    }

    /// Whether a number evaluates without an accurate bit in some part.
    pub(super) fn is_unresolved(self, x: &Expr) -> bool {
        self.least_accuracy(x).is_some_and(|accuracy| accuracy < 1)
    }

    /// The accurate bits of the less accurate part of a number that isn't an
    /// atom, evaluated to 15 digits.
    fn least_accuracy(self, x: &Expr) -> Option<i64> {
        if matches!(x.node(), Node::Number(_) | Node::Special(_)) || !is_number(x) {
            return None;
        }
        self.quietly(|| {
            let Ok(Res::Val(q)) = self.evalf_(x, 15, &mut Opts::default()) else {
                return None;
            };
            let accuracy = |part: &Option<Mpf>, acc: i64| part.as_ref().map(|_| acc);
            let parts = [accuracy(&q.re, q.re_acc), accuracy(&q.im, q.im_acc)];
            parts.into_iter().flatten().min()
        })
    }
}
