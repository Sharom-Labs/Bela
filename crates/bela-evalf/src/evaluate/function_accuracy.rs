//! The accuracy of a function evaluated at rounded arguments.
//!
//! An argument rounded to `prec + 5` bits moves the value by the function's
//! condition number times that rounding. Past 2**5 the last digits are
//! wrong, and for `besselj(0, 10**30/7)`, or beside a zero of `Ci`, all of
//! them and the sign. The condition number is measured: the function is
//! evaluated at two precisions, and the change of the value is compared with
//! the change of the arguments. A value that lost bits is computed again
//! with as many more, and one whose loss isn't made up carries the precision
//! it has (1 bit when that is none).

use super::function_slopes::{Slope, slope};
use super::*;
use bela_mp::exponent::Exponent;
use kernel::expr::Compound;

/// The values of numbers measured during one measurement, by precision.
type MeasuredValues = kernel::hash::ExprMap<Vec<(i64, Option<MpNum>)>>;

thread_local! {
    /// Set while a function's value is measured: the functions inside its
    /// arguments, or that it is rewritten to, are measured along with it.
    /// It holds the arguments' values at the precisions measured so far:
    /// measuring compares each argument at pairs of precisions, and the
    /// pairs share precisions (`LOW` against each step up, both parts of a
    /// complex argument, the change of all arguments after that of each).
    static MEASURING: std::cell::RefCell<Option<MeasuredValues>> =
        const { std::cell::RefCell::new(None) };
}

/// Most numbers whose values one measurement keeps.
const MEASURED_VALUES: usize = 1024;

/// The precision of the cheaper of the two evaluations.
const LOW: i64 = 30;
/// The least precision of the other.
const HIGH: i64 = 56;
/// Rounded arguments carry five bits beyond the precision of the value.
const ARGUMENT_BITS: i64 = 5;
/// Bits added on top of a measured loss, which is itself rounded.
const MARGIN: i64 = 12;
/// Two values with fewer bits in common may share them by chance.
const COMMON_BITS: i64 = 10;
/// How much a loss may grow between two measurements of a smooth function:
/// beside a singular point it grows as fast as the precision.
const STEADY: i64 = 4;
/// The most bits added to make up a loss, beyond twice the size of the
/// arguments.
const MAX_LOSS: i64 = 1 << 10;
/// The least step up in precision that tells a small value from rounding
/// error: past a limb, so the two values are computed apart.
const PROBE_BITS: i64 = 64;
/// Bits by which a measured change of an argument must exceed the rounding
/// of the higher of its two values to be taken as it is.
const SETTLED: i64 = 16;

/// The measurement in progress; the outermost one owns the values.
struct Measuring(bool);
impl Measuring {
    fn start() -> Self {
        Measuring(MEASURING.with_borrow_mut(|m| {
            let outermost = m.is_none();
            if outermost {
                *m = Some(MeasuredValues::default());
            }
            outermost
        }))
    }
}
impl Drop for Measuring {
    fn drop(&mut self) {
        if self.0 {
            MEASURING.with_borrow_mut(|m| *m = None);
            super::cut_side::clear();
        }
    }
}

fn measuring() -> bool {
    MEASURING.with_borrow(Option::is_some)
}

/// The value of `x` at `prec` that the measurement in progress computed,
/// if it did (`Some(None)`: it failed).
fn kept_value(x: &Expr, prec: i64) -> Option<Option<MpNum>> {
    MEASURING.with_borrow(|m| {
        let entries = m.as_ref()?.get(x)?;
        entries
            .iter()
            .find(|(p, _)| *p == prec)
            .map(|(_, v)| v.clone())
    })
}

/// `x._to_mpmath(prec)` as the measurement in progress found it without
/// error: the function evaluated at the measured precisions converts its
/// arguments at the same ones.
pub(super) fn measured_argument(x: &Expr, prec: i64) -> Option<MpNum> {
    kept_value(x, prec).flatten()
}

/// Whether a number's value at a precision is the same however often it is
/// computed: made of numbers, constants and the functions whose evaluation
/// keeps no precision history (the per-call arithmetic memo's rule).
fn same_each_time(x: &Expr) -> bool {
    !kernel::traverse::any_post_order(std::slice::from_ref(x), |n| {
        !matches!(n.node(), Node::Number(_) | Node::Special(_)) && !memoizable_arithmetic_node(n)
    })
}

/// The finite parts of a numeric value.
type Parts = [Mpf; 2];

/// Functions evaluated as they are: exact, discrete, or with a rule of their
/// own for what they are given.
fn unmeasured(f: Func) -> bool {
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

/// Whether a value is as small as the bound of a power too small to compute.
pub(super) fn vanishes(x: &Mpf) -> bool {
    fastlog(Some(x)) < super::arithmetic::VANISHING_EXPONENT >> 16
}

/// The real and imaginary part.
fn parts_of(x: MpNum) -> Parts {
    match x {
        MpNum::R(re) => [re, Mpf::zero()],
        MpNum::C((re, im)) => [re, im],
    }
}

/// Log2 of the larger part.
fn size_of(x: &Parts) -> Exponent {
    fastlog(Some(&x[0])).max(fastlog(Some(&x[1])))
}

/// What was measured of a value: its parts at the higher precision, and the
/// bits each loses.
struct Measured {
    parts: Parts,
    loss: [i64; 2],
}

impl Evaluator<'_> {
    /// `f(*args)._eval_evalf(prec)`, with the digits of the value right or
    /// left out.
    pub(super) fn measured_function_evalf(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        if matches!(f, Func::Sign | Func::Heaviside)
            && args.iter().take(1).any(|x| self.is_unresolved(x))
        {
            // The sign of rounding error.
            return None;
        }
        // Inside another function only for those of several arguments, so that
        // nested ones aren't evaluated again at each level.
        if !unmeasured(f)
            && (args.len() > 1 || !measuring())
            && let Some(args) = self.arguments_on_axes(args)
        {
            if args.iter().any(Expr::is_zero) {
                // A pole there has a value of its own, and none by rounding.
                let value = self.func_(f, args.clone());
                if value.is_zero() || matches!(value.node(), Node::Special(_)) {
                    return Some(value);
                }
            }
            // Only once: a part that is zero has no digits on its axis either.
            return self.measured_on_axes(f, &args, prec);
        }
        self.measured_on_axes(f, args, prec)
    }

    /// [`Self::measured_function_evalf`] for arguments whose axes were asked for.
    fn measured_on_axes(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        if measuring() {
            // The outermost function asks whether a side was unknown.
            let side = self.side_precision(f, args).flatten().unwrap_or(0);
            return self.conditioned_function_evalf(f, args, prec.max(side));
        }
        if unmeasured(f) {
            return self.conditioned_function_evalf(f, args, prec);
        }
        if matches!(f, Func::Hyper | Func::Meijerg)
            && let Some(value) = self.bounded_positive_series(f, args, prec)
        {
            return Some(value);
        }
        if !args.iter().all(is_numeric) {
            return self.conditioned_function_evalf(f, args, prec);
        }
        if let Some(jumps) =
            (0..args.len()).find_map(|i| self.jumps_at_unknown_side(f, args, i, prec))
        {
            let value = self.measured_at_rounded(f, args, prec)?;
            let parts = self.numeric_parts(&value)?;
            let known = self.part_accuracies(&value);
            let accuracy = [0, 1].map(|i| if jumps[i] { 1 } else { known[i].min(prec) });
            return Some(self.parts_expr(parts, accuracy));
        }
        self.measured_at_rounded(f, args, prec)
    }

    /// [`Self::measured_function_evalf`] for numeric arguments.
    fn measured_at_rounded(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        let mut inexact = Vec::new();
        for x in args {
            collect_inexact(x, &mut inexact);
        }
        let _measuring = Measuring::start();
        let side = self.side_precision(f, args).flatten().unwrap_or(0);
        let value = self.measured_in_scope(f, args, &inexact, prec.max(side))?;
        let unknown = super::cut_side::met_unknown();
        if side <= prec && !unknown {
            return Some(value);
        }
        let Some(parts) = self.numeric_parts(&value) else {
            return Some(value);
        };
        let accuracy = self
            .part_accuracies(&value)
            .map(|a| if unknown { 1 } else { a.min(prec) });
        Some(self.parts_expr(parts, accuracy))
    }

    /// [`Self::measured_at_rounded`] in a measurement that has begun.
    fn measured_in_scope(
        self,
        f: Func,
        args: &[Expr],
        inexact: &[&Expr],
        prec: i64,
    ) -> Option<Expr> {
        // The guard bits of `conditioned_function_evalf` are estimates of
        // what is measured here.
        let value = |prec: i64| self.function_eval_evalf_in_range(f, args, prec);
        if let Some((x, before)) = args.split_last()
            && before.iter().all(is_exact)
        {
            // An argument that isn't rounded loses bits as well, to rounding
            // inside the function.
            let at = match x.as_number() {
                Some(n) => Some(MpNum::R(n.to_mpf(LOW))),
                None => self.measured_value(x, LOW),
            };
            if let Some(MpNum::R(x)) = &at
                && !is_inf_nan(x)
                && !x.is_zero()
            {
                if vanishes(x) && !inexact.is_empty() && self.is_unresolved(args.last()?) {
                    return self.evaluate_at_vanishing(f, args, prec);
                }
                if f == Func::Exp
                    && x.sign == 1
                    && fastlog(Some(x)) > super::arithmetic::MAX_POWER_REDUCTION
                {
                    // Too small to compute: a value without any digits.
                    let tiny = mp::mpf_shift(&Mpf::one(), super::arithmetic::VANISHING_EXPONENT);
                    return Some(self.mpmath_expr(MpNum::R(tiny), 1));
                }
                if let Some(slope) = slope(f, before, x)
                    && let Some(v) = self.evaluate_with_slope(&slope, prec, &value)
                {
                    return v;
                }
            }
        }
        if inexact.is_empty() {
            return self.evaluate_at_exact(f, args, prec);
        }
        if args.len() > 1 && args.iter().any(|x| self.is_vanishing(x)) {
            return self.evaluate_at_vanishing(f, args, prec);
        }
        // The smaller part of a complex value also loses bits to rounding
        // that is the same at both precisions.
        let guard = if f == Func::Atanh || inexact.iter().any(|x| self.has_imaginary_part(x)) {
            self.conditioning_guard_bits(f, args)
        } else {
            0
        };
        self.evaluate_to_accuracy(inexact, prec, &|prec| value(prec + guard))
            .or_else(|| self.conditioned_function_evalf(f, args, prec))
    }

    /// A one-pass rounding and conditioning proof in two regions with
    /// exact, positive rational arguments. Other series keep the general
    /// precision probes, in particular near a zero, pole or branch cut.
    fn bounded_positive_series(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        use bela_mp::special::{positive_2f1, positive_meijer_0f0};
        use kernel::build::hyper_node::{hyper_parts, meijerg_parts};
        if args.len() != 3 {
            return None;
        }
        let ratio = |e: &Expr| match e.as_number()? {
            Number::Integer(n) => Some((u64::try_from(n.to_i64()?).ok()?, 1)),
            Number::Rational(q) => Some((
                u64::try_from(q.numer().to_i64()?).ok()?,
                u64::try_from(q.denom().to_i64()?).ok()?,
            )),
            _ => None,
        };
        let result = match f {
            Func::Hyper => {
                let ([a, b], [c], z) = hyper_parts(args) else {
                    return None;
                };
                positive_2f1([ratio(a)?, ratio(b)?, ratio(c)?, ratio(z)?], prec)?
            }
            Func::Meijerg => {
                let [[], [], [b], []] = meijerg_parts(args) else {
                    return None;
                };
                positive_meijer_0f0(ratio(b)?, ratio(args.get(2)?)?, prec)?
            }
            _ => return None,
        };
        if result.loss_bits > 24 {
            return None;
        }
        Some(self.mpmath_expr(MpNum::R(result.value), prec))
    }

    /// `value(work)` with the bits that the slope shows it to lose on top of
    /// `prec`; `None` when they can't be told from the value.
    fn evaluate_with_slope(
        self,
        slope: &Slope,
        prec: i64,
        value: &dyn Fn(i64) -> Option<Expr>,
    ) -> Option<Option<Expr>> {
        let mut extra = match slope {
            Slope::Relative(_) => slope.loss(&Exponent::ZERO),
            Slope::Absolute(_) => 0,
        };
        if extra <= ARGUMENT_BITS {
            extra = 0;
        }
        // Beside a zero each pass finds a smaller value, down to the true one.
        while extra <= MAX_LOSS {
            // More bits can be past a limit of the function that `prec` isn't.
            let v = self.quietly(|| value(prec + extra))?;
            let [re, im] = self.numeric_parts(&v)?;
            // A complex value of a real argument: a small real part can lose
            // bits beside the imaginary one.
            if re.is_zero() || !im.is_zero() {
                return None;
            }
            let loss = slope.loss(&fastlog(Some(&re)));
            if loss <= extra + ARGUMENT_BITS && (loss <= ARGUMENT_BITS || loss <= extra + 2) {
                return Some(Some(if extra == 0 {
                    v
                } else {
                    self.parts_expr([re, im], [prec; 2])
                }));
            }
            extra = loss + 2;
        }
        None
    }

    /// The arguments with the real part, or `I` times the imaginary one, in
    /// place of a number for which the other part is proved to be zero, but
    /// evaluates to rounding error, and zero in place of one that is proved to
    /// be zero. `None` when there is none.
    fn arguments_on_axes(self, args: &[Expr]) -> Option<Vec<Expr>> {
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
        let found: Vec<_> = args.iter().map(on_axis).collect();
        found.iter().any(Option::is_some).then(|| {
            let kept = found.into_iter().zip(args);
            kept.map(|(new, old)| new.unwrap_or_else(|| old.clone()))
                .collect()
        })
    }

    /// The parts of a function that jump with the sign of a part of the
    /// argument of which no digit is known: it decides the side of a branch
    /// cut, or may be large itself. `None` when there are none.
    fn jumps_at_unknown_side(
        self,
        f: Func,
        args: &[Expr],
        i: usize,
        prec: i64,
    ) -> Option<[bool; 2]> {
        let x = &args[i];
        if !self.is_unresolved(x) {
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
            let vague = part.is_some() && acc < 1;
            (part.unwrap_or_else(Mpf::zero), vague)
        };
        let ((re, vague_re), (im, vague_im)) = (part(q.re, q.re_acc), part(q.im, q.im_acc));
        if vague_re == vague_im || is_inf_nan(&re) || is_inf_nan(&im) {
            return None;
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
            !difference.is_zero() && fastlog(Some(&difference)) > noise.clone().min(0.into()) / 4
        };
        let jumps = [jumps(0), jumps(1)];
        jumps.contains(&true).then_some(jumps)
    }

    /// Whether a number evaluates without an accurate bit in some part.
    fn is_unresolved(self, x: &Expr) -> bool {
        if matches!(x.node(), Node::Number(_) | Node::Special(_)) || !is_number(x) {
            return false;
        }
        self.quietly(|| {
            let Ok(Res::Val(q)) = self.evalf_(x, 15, &mut Opts::default()) else {
                return None;
            };
            let vague = |part: &Option<Mpf>, acc: i64| part.is_some() && acc < 1;
            Some(vague(&q.re, q.re_acc) || vague(&q.im, q.im_acc))
        })
        .unwrap_or(false)
    }

    /// A function at exact arguments. Near a zero its terms cancel, and the
    /// smaller part of a complex value can be lost beside the larger one:
    /// the value is computed again with the bits from 1, or from the larger
    /// part, down to the smallest part.
    fn evaluate_at_exact(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        let value = |prec: i64| self.conditioned_function_evalf(f, args, prec);
        let first = value(prec)?;
        Some(self.follow_smallest_part(first, prec, &value))
    }

    /// `first`, the value at `prec`, computed again as long as its smallest
    /// part shrinks with the precision.
    fn follow_smallest_part(
        self,
        first: Expr,
        prec: i64,
        value: &dyn Fn(i64) -> Option<Expr>,
    ) -> Expr {
        let missing = |parts: &Parts| {
            let sizes = parts.iter().filter(|x| !x.is_zero());
            let smallest = sizes.map(|x| fastlog(Some(x))).min()?;
            let largest = size_of(parts).max(0.into());
            (largest - smallest).to_i64()
        };
        let Some(mut parts) = self.numeric_parts(&first) else {
            return first;
        };
        let Some(mut extra) = missing(&parts).filter(|bits| (8..4096).contains(bits)) else {
            return first;
        };
        // Measured from 1, a value far below it (`rf(-437.2, -499.9)`, about
        // 1e-1162) would take thousands of bits more. Rounding error shrinks
        // as the precision doubles, a value doesn't: one that keeps `prec`
        // bits over a step at least that large is no rounding error, as the
        // step below accepts it after the larger one.
        let probe = prec.max(PROBE_BITS);
        if extra > probe
            && let Some(again) = self
                .quietly(|| value(prec + probe + 8))
                .and_then(|v| self.numeric_parts(&v))
            && common_bits(&parts, &again) >= prec
        {
            return self.parts_expr(again, [prec; 2]);
        }
        let mut shrinks = false;
        loop {
            let again = self.quietly(|| value(prec + extra + 8));
            let previous = match again.and_then(|v| self.numeric_parts(&v)) {
                None if !shrinks => return first,
                None => break,
                Some(now) => std::mem::replace(&mut parts, now),
            };
            // Rounding error shrinks with the precision, a value doesn't.
            match missing(&parts).filter(|bits| *bits > extra + 1) {
                None => {
                    // The value no longer shrinks: its digits are those it
                    // shares with the one before.
                    // The first value is rounded to `prec` itself.
                    let common = common_bits(&previous, &parts);
                    if common >= prec {
                        return self.parts_expr(parts, [prec; 2]);
                    }
                    if extra >= 2 * MAX_LOSS {
                        return self.parts_expr(parts, [1; 2]);
                    }
                    extra = (extra + prec - common.max(0) + MARGIN).min(2 * MAX_LOSS);
                }
                Some(_) if extra >= MAX_LOSS => break,
                Some(bits) => extra = bits.min(2 * MAX_LOSS),
            }
            shrinks = true;
        }
        // No digit of the smallest part is known.
        let size = |i: usize| (!parts[i].is_zero()).then(|| fastlog(Some(&parts[i])));
        let smallest = match (size(0), size(1)) {
            (Some(re), Some(im)) => usize::from(im < re),
            (re, _) => usize::from(re.is_none()),
        };
        let mut accuracy = [prec; 2];
        accuracy[smallest] = 1;
        self.parts_expr(parts, accuracy)
    }

    /// Whether an argument is the bound of a power too small to compute.
    fn is_vanishing(self, x: &Expr) -> bool {
        let value = match x.node() {
            Node::Number(_) | Node::Special(_) | Node::Compound(Compound::Tuple, _) => None,
            _ => self.measured_value(x, LOW),
        };
        matches!(value, Some(MpNum::R(v)) if vanishes(&v)) && self.is_unresolved(x)
    }

    /// The value of a function of something too small to compute, of which
    /// only a bound is known: what the function has in common at three such
    /// numbers, a smaller one and a negative one among them. `None` where
    /// the value depends on the size, as for `log` and `gamma`.
    fn evaluate_at_vanishing(self, f: Func, args: &[Expr], prec: i64) -> Option<Expr> {
        let bound = super::arithmetic::VANISHING_EXPONENT;
        let small = mp::mpf_shift(&Mpf::one(), bound);
        let smaller = mp::mpf_shift(&small, 2 * (bound / 4));
        let trials = [small.clone(), smaller, mp::mpf_neg(&small, 0, RND)];
        let vanishing: Vec<bool> = args.iter().map(|x| self.is_vanishing(x)).collect();
        let mut values = (0..trials.len()).map(|i| {
            let args: Vec<Expr> = args
                .iter()
                .zip(&vanishing)
                .enumerate()
                .map(|(j, (x, vanishing))| {
                    let trial = &trials[(i + j) % trials.len()];
                    if *vanishing {
                        self.float_mpf(trial.clone(), prec, true)
                    } else {
                        x.clone()
                    }
                })
                .collect();
            let v = self.quietly(|| self.function_eval_evalf_in_range(f, &args, prec))?;
            self.numeric_parts(&v)
        });
        let first = values.next()??;
        let gone = |x: &Mpf| x.is_zero() || vanishes(x);
        for v in values {
            let v = v?;
            for (x, y) in first.iter().zip(&v) {
                let same = mp::mpf_pos(x, prec, RND) == mp::mpf_pos(y, prec, RND);
                if !same && !(gone(x) && gone(y)) {
                    return None;
                }
            }
        }
        let accuracy = [0, 1].map(|i| if gone(&first[i]) { 1 } else { prec });
        Some(self.parts_expr(first, accuracy))
    }

    /// `value(work)` at a precision high enough for `prec` accurate bits, or
    /// with the bits it has at the highest one tried.
    fn evaluate_to_accuracy(
        self,
        inexact: &[&Expr],
        prec: i64,
        value: &dyn Fn(i64) -> Option<Expr>,
    ) -> Option<Expr> {
        let (mut low, shift, mut moved) = self.measuring_precision(inexact, prec.max(HIGH));
        let mut base = prec.max(HIGH) + shift;
        let first = self.quietly(|| value(base))?;
        let finite = |v: &Expr| {
            self.numeric_parts(v)
                .filter(|parts| !parts.iter().all(Mpf::is_zero))
        };
        let parts = match finite(&first) {
            Some(parts) if moved.is_some() => parts,
            None if moved.is_some() => {
                // Zero or infinite, of arguments that are rounded: a singular
                // point or a zero, or so close to one that it takes more
                // bits to tell.
                let mut found = None;
                let mut work = base;
                while found.is_none() && work < base + MAX_LOSS {
                    work *= 2;
                    found = self.quietly(|| value(work)).and_then(|v| finite(&v));
                }
                let Some(_) = found else {
                    return Some(first);
                };
                low = work;
                base = work + HIGH.max(prec);
                moved = self.arguments_change(inexact, low, base);
                self.quietly(|| value(base)).and_then(|v| finite(&v))?
            }
            _ => {
                // Exact arguments after all.
                let first = self.follow_smallest_part(first, base, value);
                return Some(match self.numeric_parts(&first) {
                    Some(parts) if shift > 0 || prec < HIGH => {
                        let accuracy = self.part_accuracies(&first).map(|a| a.min(prec));
                        self.parts_expr(parts, accuracy)
                    }
                    _ => first,
                });
            }
        };
        let mut lower = self
            .quietly(|| value(low))
            .and_then(|v| self.numeric_parts(&v));
        // With `shift`, the arguments are beside a short number, which may
        // be a singular point: the loss counts from the first bit that
        // tells them apart.
        let mut now = Measured {
            loss: lost_bits(&parts, lower.as_ref(), moved.take(), low),
            parts,
        };
        let (mut work, mut previous) = (base, None::<i64>);
        let mut limit = None;
        loop {
            let worst = now.loss[0].max(now.loss[1]);
            let steady = match previous {
                Some(loss) => worst <= loss + STEADY,
                None => work == base,
            };
            let accuracy = now.loss.map(|loss| work + ARGUMENT_BITS - loss);
            if steady && work + ARGUMENT_BITS - worst >= prec {
                return Some(self.parts_expr(now.parts, [prec; 2]));
            }
            let claimed = || accuracy.map(|a| if steady { a.min(prec) } else { 1 });
            let limit = *limit.get_or_insert_with(|| MAX_LOSS + 2 * self.arguments_size(inexact));
            let extra = work - base;
            if extra >= limit {
                return Some(self.parts_expr(now.parts, claimed()));
            }
            let next = if worst >= UNKNOWN_LOSS {
                // Nothing in common. The size of the arguments is the loss
                // of a function that oscillates or grows with them.
                if extra == 0 {
                    limit / 2 - MAX_LOSS / 2 + 64
                } else {
                    2 * extra + 64
                }
            } else {
                (prec - base + worst + MARGIN).max(extra + extra / 2 + MARGIN)
            };
            let higher = base + next.min(limit);
            let Some(parts) = self
                .quietly(|| value(higher))
                .and_then(|v| self.numeric_parts(&v))
            else {
                return Some(self.parts_expr(now.parts, claimed()));
            };
            lower = Some(std::mem::replace(&mut now.parts, parts));
            low = work;
            work = higher;
            previous = (worst < UNKNOWN_LOSS).then_some(worst);
            now.loss = lost_bits(
                &now.parts,
                lower.as_ref(),
                self.arguments_change(inexact, low, work),
                low,
            );
            // A part that shrinks with the precision beside the other one is
            // rounding error, and more precision doesn't help it.
            for i in 0..2 {
                let (part, other) = (&now.parts[i], &now.parts[1 - i]);
                if now.loss[i] >= UNKNOWN_LOSS
                    && !other.is_zero()
                    && now.loss[1 - i] < UNKNOWN_LOSS
                    && fastlog(Some(part)) < fastlog(Some(other)) - low / 2
                    && work + ARGUMENT_BITS - now.loss[1 - i] >= prec
                {
                    let mut accuracy = [prec; 2];
                    accuracy[i] = 1;
                    return Some(self.parts_expr(now.parts, accuracy));
                }
            }
        }
    }

    /// The lower precision to measure at, the bits the higher one needs on
    /// top of `high`, and how far the arguments move between them: not at
    /// all when they are exact after all.
    fn measuring_precision(self, inexact: &[&Expr], high: i64) -> (i64, i64, Option<Exponent>) {
        // Small Gaussian integers do not move at any of the measuring
        // precisions (including the 16-bit spread probe). Keep the same
        // spread guard but skip the repeated conversions and comparisons.
        if let [x] = inexact
            && let Some((re, im)) = super::conversions::gaussian_parts(x)
        {
            let size = super::conversions::integer_bits;
            if size(re).max(size(im)) <= 16 {
                if re == 0 || size(re) == size(im) {
                    return (LOW, 0, None);
                }
                let spread = (size(re) - size(im)).abs();
                let low = LOW + spread;
                return (low, spread, Some(Exponent::from(-low - ARGUMENT_BITS - 4)));
            }
        }
        // An argument that happens to round well at one precision hides the
        // condition number, and so does one part of a complex argument.
        let pieces: Vec<(&Expr, usize)> = inexact
            .iter()
            .flat_map(|x| (0..1 + usize::from(self.has_imaginary_part(x))).map(|i| (*x, i)))
            .collect();
        let hidden = |low: i64| -> Vec<(&Expr, usize)> {
            let moves = |x: &Expr, i: usize| {
                self.part_change(x, i, low, high)
                    .is_some_and(|m| m >= -(low + ARGUMENT_BITS + 4))
            };
            pieces
                .iter()
                .copied()
                .filter(|(x, i)| !moves(x, *i))
                .collect()
        };
        let mut still = hidden(LOW);
        let mut low = LOW;
        while !still.is_empty() && low < LOW + 8 {
            low += 4;
            let now = hidden(low);
            if now.is_empty() {
                still = now;
            }
        }
        // A small part of a complex argument shows in the value only past the
        // bits of the other part: before, its part of the value is missing.
        let spread = if pieces.len() == inexact.len() {
            0
        } else {
            inexact.iter().map(|x| self.spread(x)).max().unwrap_or(0)
        };
        if still.is_empty() && spread == 0 {
            return (low, 0, self.arguments_change(inexact, low, high));
        }
        // Beside a number with few bits, like 1 - 10**-30: it takes this
        // many bits to tell them apart.
        let distance = still
            .iter()
            .filter_map(|(x, i)| {
                let most = (rational_bits(x) + 4 * high).min(1 << 14);
                self.settled_part_change(x, *i, high, most)
            })
            .map(|moved| accuracy_bound(&-moved))
            .max()
            .unwrap_or(0)
            .max(spread);
        if distance == 0 && still.len() == pieces.len() {
            return (LOW, 0, None);
        }
        let low = distance + LOW;
        let least = Exponent::from(-low - ARGUMENT_BITS - 4);
        let moved = self.arguments_change(inexact, low, high + distance);
        (
            low,
            distance,
            Some(moved.unwrap_or(least.clone()).max(least)),
        )
    }

    /// Run a probe whose failures and unsupported parts are its own.
    pub(super) fn quietly<T>(self, probe: impl FnOnce() -> Option<T>) -> Option<T> {
        use kernel::build::func::{raise_eval, take_eval_error};
        let previous = kernel::build::take_deferred_error();
        let raised = take_eval_error();
        let unsupported = unsupported_slot().with(|c| c.borrow_mut().take());
        let value = probe();
        let failed = kernel::build::take_deferred_error().is_some() | take_eval_error().is_some();
        unsupported_slot().with(|c| *c.borrow_mut() = unsupported);
        if let Some(error) = previous {
            kernel::build::defer_error(error);
        }
        if let Some(error) = raised {
            raise_eval(error);
        }
        value.filter(|_| !failed)
    }

    /// `x` converted at `prec` as a probe of its own (see `quietly`),
    /// computed once per measurement for a number whose value doesn't
    /// depend on what was computed before it.
    fn measured_value(self, x: &Expr, prec: i64) -> Option<MpNum> {
        let compute = || self.quietly(|| self.to_mpmath(x, prec, true));
        if let Some(value) = kept_value(x, prec) {
            return value;
        }
        if !measuring() || !same_each_time(x) {
            return compute();
        }
        let value = compute();
        MEASURING.with_borrow_mut(|m| {
            if let Some(m) = m.as_mut()
                && (m.len() < MEASURED_VALUES || m.contains_key(x))
            {
                m.entry(x.clone()).or_default().push((prec, value.clone()));
            }
        });
        value
    }

    /// The precision of each part of a numeric value.
    fn part_accuracies(self, value: &Expr) -> [i64; 2] {
        let precision = |x: &Expr| float_bits(x).filter(|bits| *bits > 0).unwrap_or(INF);
        match self.numeric_real_imag(value) {
            Some((re, im)) => [precision(&re), precision(&im)],
            None => [precision(value); 2],
        }
    }

    /// The real and imaginary part of a finite numeric value.
    fn numeric_parts(self, value: &Expr) -> Option<Parts> {
        let Some((re, im)) = self.numeric_real_imag(value) else {
            // A product of complex numbers that isn't expanded.
            let bits = float_bits(value).filter(|bits| *bits > 0)?;
            return self
                .quietly(|| self.to_mpmath(value, bits + MARGIN, true))
                .map(parts_of);
        };
        let part = |e: &Expr| match e.as_number()? {
            Number::Float(x) => Some(x.mpf().clone()),
            n => Some(
                n.to_mpf(
                    n.to_big_rational()
                        .map_or(53, |q| q.numer().bits() as i64 + 8),
                ),
            ),
        };
        Some([part(&re)?, part(&im)?])
    }

    fn parts_expr(self, [re, im]: Parts, accuracy: [i64; 2]) -> Expr {
        let part = |x: Mpf, accuracy: i64| {
            let accuracy = accuracy.max(1);
            Coeff::from_mpf(mp::mpf_pos(&x, accuracy, RND), accuracy).expr(self.0)
        };
        let re = part(re, accuracy[0]);
        if im.is_zero() {
            return re;
        }
        let im = self.mul_(vec![part(im, accuracy[1]), self.imaginary_unit()]);
        self.add_(vec![re, im])
    }

    /// Log2 of the relative change of a part of an argument between two
    /// precisions, if it changes.
    fn part_change(self, x: &Expr, part: usize, low: i64, high: i64) -> Option<Exponent> {
        let at = |prec: i64| {
            let value = self.measured_value(x, prec + ARGUMENT_BITS)?;
            Some(parts_of(value)[part].clone()).filter(|x| !is_inf_nan(x))
        };
        let (a, b) = (at(low)?, at(high)?);
        let moved = mp::mpf_sub(&b, &a, 53, RND);
        (!moved.is_zero() && !b.is_zero()).then(|| fastlog(Some(&moved)) - fastlog(Some(&b)))
    }

    /// `part_change(x, part, LOW, most)`, measured at the least precision
    /// from `2 * high` up, doubling, where the change is settled: far above
    /// the rounding of the value at that precision, so more bits refine it
    /// by less than `2**-SETTLED` and leave its size as it is. An argument
    /// that evalf gives with more bits than asked moves less than expected
    /// between the two measuring precisions without being beside a short
    /// number, and its change shows long before `most` (thousands of bits
    /// for a large expression, where each evaluation is costly).
    fn settled_part_change(self, x: &Expr, part: usize, high: i64, most: i64) -> Option<Exponent> {
        let mut work = (2 * high).min(most);
        loop {
            let moved = self.part_change(x, part, LOW, work);
            if work >= most || moved.as_ref().is_some_and(|m| *m >= SETTLED - work) {
                return moved;
            }
            work = (2 * work).min(most);
        }
    }

    /// How many bits apart the parts of a complex number are, or the larger
    /// one and 1.
    fn spread(self, x: &Expr) -> i64 {
        let Some(parts) = self.measured_value(x, 16).map(parts_of) else {
            return 0;
        };
        if parts.iter().any(|x| x.is_zero() || is_inf_nan(x)) {
            return 0;
        }
        let [re, im] = [0, 1].map(|i| fastlog(Some(&parts[i])));
        let large = re.clone().max(im.clone()).max(0.into());
        accuracy_bound(&(large - re.min(im))).min(1 << 14)
    }

    fn has_imaginary_part(self, x: &Expr) -> bool {
        self.quietly(|| facts(x).real()) != Some(true)
            && self
                .measured_value(x, 16)
                .is_some_and(|v| matches!(v, MpNum::C((_, im)) if !im.is_zero()))
    }

    /// Log2 of the largest relative change of an argument between the two
    /// precisions, if any changes.
    fn arguments_change(self, inexact: &[&Expr], low: i64, high: i64) -> Option<Exponent> {
        let at = |x: &Expr, prec: i64| self.measured_value(x, prec + ARGUMENT_BITS).map(parts_of);
        inexact
            .iter()
            .filter_map(|x| {
                let (a, b) = (at(x, low)?, at(x, high)?);
                if a.iter().chain(&b).any(is_inf_nan) {
                    return None;
                }
                let moved = [0, 1].map(|i| mp::mpf_sub(&b[i], &a[i], 53, RND));
                (!moved.iter().all(Mpf::is_zero)).then(|| size_of(&moved) - size_of(&b))
            })
            .max()
    }

    /// Log2 of the largest argument, at least 0.
    fn arguments_size(self, inexact: &[&Expr]) -> i64 {
        inexact
            .iter()
            .filter_map(|x| self.measured_value(x, 16).map(parts_of))
            .filter(|x| !x.iter().any(is_inf_nan))
            .map(|x| accuracy_bound(&size_of(&x)))
            .max()
            .unwrap_or(0)
            .clamp(0, 1 << 16)
    }
}

/// A loss that leaves nothing to measure it by.
const UNKNOWN_LOSS: i64 = 1 << 40;

/// The highest precision of a Float in an expression of nothing but numbers,
/// 0 without one.
fn float_bits(x: &Expr) -> Option<i64> {
    match x.node() {
        Node::Number(Number::Float(x)) => Some(x.prec()),
        Node::Number(_) | Node::Special(Special::ImaginaryUnit) => Some(0),
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) => x
            .args()
            .iter()
            .try_fold(0, |bits, x| Some(bits.max(float_bits(x)?))),
        _ => None,
    }
}

/// The bits of the rational numbers in an expression.
fn rational_bits(x: &Expr) -> i64 {
    match x.node() {
        Node::Number(Number::Rational(q)) => {
            bitcount(&q.numer().to_big().abs()) + bitcount(&q.denom().to_big())
        }
        Node::Number(Number::Integer(n)) => bitcount(&n.to_big().abs()),
        Node::Number(_) | Node::Special(_) | Node::Symbol(_) => 0,
        _ => x.args().iter().map(rational_bits).sum(),
    }
}

/// A number, or a tuple of them (the parameters of `hyper`).
fn is_numeric(x: &Expr) -> bool {
    match x.node() {
        Node::Compound(Compound::Tuple | Compound::TupleArg, parts) => parts.iter().all(is_numeric),
        _ => is_number(x),
    }
}

/// The numbers among the arguments that are rounded.
fn collect_inexact<'a>(x: &'a Expr, found: &mut Vec<&'a Expr>) {
    match x.node() {
        Node::Compound(Compound::Tuple | Compound::TupleArg, parts) => {
            parts.iter().for_each(|x| collect_inexact(x, found));
        }
        _ if !is_exact(x) => found.push(x),
        _ => {}
    }
}

/// Whether a function is given this argument without rounding it.
fn is_exact(x: &Expr) -> bool {
    match x.node() {
        Node::Number(Number::Integer(_) | Number::Float(_)) => true,
        Node::Number(Number::Rational(q)) => {
            let (n, d) = (q.numer().to_big(), q.denom().to_big());
            d.trailing_zeros() == Some(bitcount(&d) as u64 - 1) && bitcount(&n.abs()) <= 8
        }
        Node::Special(
            Special::ImaginaryUnit | Special::Infinity | Special::NegativeInfinity | Special::NaN,
        ) => true,
        _ => false,
    }
}

/// The bits that two values have in common, counted in each part that isn't
/// zero in both, relative to that part.
fn common_bits(a: &Parts, b: &Parts) -> i64 {
    (0..2)
        .filter(|&i| !(a[i].is_zero() && b[i].is_zero()))
        .map(|i| {
            if a[i].is_zero() || b[i].is_zero() {
                return 0;
            }
            let change = mp::mpf_sub(&a[i], &b[i], 53, RND);
            if change.is_zero() {
                return INF;
            }
            accuracy_bound(&(fastlog(Some(&b[i])) - fastlog(Some(&change))))
        })
        .min()
        .unwrap_or(INF)
}

/// Log2 of each part's condition number: how much more the value moved than
/// the arguments did.
fn lost_bits(parts: &Parts, lower: Option<&Parts>, moved: Option<Exponent>, low: i64) -> [i64; 2] {
    let Some(lower) = lower else {
        return [UNKNOWN_LOSS; 2];
    };
    let least = Exponent::from(-low - ARGUMENT_BITS - 4);
    let moved = moved.unwrap_or(least.clone()).max(least);
    [0, 1].map(|i| {
        if parts[i].is_zero() && lower[i].is_zero() {
            // A part that doesn't exist, beside one that does.
            return if parts[1 - i].is_zero() {
                UNKNOWN_LOSS
            } else {
                0
            };
        }
        if parts[i].is_zero() {
            return UNKNOWN_LOSS;
        }
        let change = mp::mpf_sub(&parts[i], &lower[i], 53, RND);
        let relative = fastlog(Some(&change)) - fastlog(Some(&parts[i]));
        // The value itself is rounded, at `low` bits.
        if relative < 3 - low {
            0
        } else if relative > -COMMON_BITS {
            UNKNOWN_LOSS
        } else {
            accuracy_bound(&(relative - moved.clone())).max(0)
        }
    })
}
