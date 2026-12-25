//! Automatic evaluation of the built-in functions: each function's `eval`
//! classmethod, then `Function._new_`'s numeric evaluation of float
//! arguments.
//!
//! Ported from `sympy/functions/elementary/` (SymPy 1.14). Rules that need
//! `pi` multiples beyond simple cases, accumulation bounds or assumptions on
//! symbols are not ported yet.

use super::add::is_special;
use super::num::Coeff;
use crate::assume::{facts, is_number};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};
use crate::numeric::complex_value;
use crate::order::sympy_args;

mod absolute;
mod angles;
mod exact_trig;
mod hyperbolic;
mod inverse_hyperbolic;
mod inverse_trigonometric;
mod logarithms;
mod trigonometric;

/// Python's `round(x)` for a number: to the nearest integer, ties to even.
pub fn round_half_even(n: &Number) -> Option<Integer> {
    let v = n.exact_value();
    let fl = v.floor();
    let diff = &v - &fl;
    let half = num_rational::BigRational::new(1.into(), 2.into());
    let fl = fl.to_integer();
    let r = match diff.cmp(&half) {
        std::cmp::Ordering::Less => fl,
        std::cmp::Ordering::Greater => fl + 1,
        std::cmp::Ordering::Equal => {
            if num_integer::Integer::is_even(&fl) {
                fl
            } else {
                fl + 1
            }
        }
    };
    Some(Integer::from_big(r))
}

/// `int(x)` for a number: truncated towards zero.
fn trunc(n: &Number) -> Option<Integer> {
    Some(Integer::from_big(n.exact_value().trunc().to_integer()))
}

/// Nesting limit for function evaluation.
const MAX_EVAL_DEPTH: u32 = 48;

/// Entries kept in the `cos(p*pi/q)` memo before it is cleared.
const COS_PI_LIMIT: usize = 4096;

type CosPiMemo =
    std::collections::HashMap<(crate::build::memo::ContextKey, i64, i64), Option<Expr>>;

thread_local! {
    /// `cos(p*pi/q)` by (context and construction profile, p, q).
    static COS_PI: std::cell::RefCell<CosPiMemo> = std::cell::RefCell::new(CosPiMemo::new());
    static EVAL_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    /// The times something cut an evaluation short: `func_` left a
    /// function unevaluated at `MAX_EVAL_DEPTH`, or an interrupt, deadline
    /// or work budget stopped a computation ([`crate::interrupt::note_cut_short`]).
    static EVAL_TRIPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// An error raised by a function's `eval` (SymPy raises from
    /// `Function.__new__`); `Context::func` reports it.
    static EVAL_ERROR: std::cell::RefCell<Option<crate::Error>> =
        const { std::cell::RefCell::new(None) };
}

pub(super) fn clear_memo() {
    COS_PI.with(|m| m.borrow_mut().clear());
    FUNC.with(|m| m.borrow_mut().clear());
}

/// A stamp of what can cut an evaluation short on this thread: the
/// recursion limit, the function nesting limit, an interrupt, a deadline,
/// a work budget, and a raised `eval` or deferred error. A memo compares
/// it before and after computing and caches only when unchanged.
pub fn eval_stamp() -> Option<(u64, u64)> {
    if crate::interrupt::host_error_pending()
        || (bela_mp::mpf::error_maybe_pending()
            && (eval_error_pending() || super::deferred_error_pending()))
    {
        return None;
    }
    Some((
        crate::recursion::trips(),
        EVAL_TRIPS
            .with(std::cell::Cell::get)
            .wrapping_add(bela_par::work::stops()),
    ))
}

/// Count `n` cut-short events in the stamp (see [`crate::interrupt::note_cut_short`]).
pub(crate) fn note_trips(n: u64) {
    EVAL_TRIPS.with(|t| t.set(t.get() + n));
}

/// Take back `n` events of an outermost work scope that has closed: every
/// memo that saw them started and ended inside it (see
/// [`crate::interrupt::note_cut_short`]).
pub(crate) fn forgive_trips(n: u64) {
    EVAL_TRIPS.with(|t| t.set(t.get() - n));
}

/// Record an error raised while evaluating a function (the first one wins).
pub fn raise_eval(e: crate::Error) {
    bela_mp::mpf::note_error_pending();
    EVAL_ERROR.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = Some(e);
        }
    });
}

/// Whether an `eval` has already raised: SymPy stops at the exception, so
/// the caller shouldn't go on evaluating (which can be expensive).
#[inline]
pub fn eval_error_pending() -> bool {
    EVAL_ERROR.with(|c| c.borrow().is_some())
}

/// The slot of [`raise_eval`] (emptied after a panic).
pub(crate) fn eval_error_slot()
-> &'static std::thread::LocalKey<std::cell::RefCell<Option<crate::Error>>> {
    &EVAL_ERROR
}

/// Take the error recorded by `raise_eval`, if any.
pub fn take_eval_error() -> Option<crate::Error> {
    EVAL_ERROR.with(|c| c.borrow_mut().take())
}

/// Entries kept in the function memo before it is cleared.
const FUNC_LIMIT: usize = 8192;

type FuncMemo = std::collections::HashMap<
    (crate::build::memo::ContextKey, Func, Vec<Expr>),
    Expr,
    crate::hash::MixBuildHasher,
>;

thread_local! {
    /// `f(*args)` by (context and construction profile, f, args), for the
    /// functions of `memoized`.
    static FUNC: std::cell::RefCell<FuncMemo> = std::cell::RefCell::new(FuncMemo::default());
}

/// Functions whose `eval` is costly and asked again and again for the same
/// arguments: the assumption handlers build `arg(b)`, `log(b)`, `re` and
/// `im` parts on every query, and `arg` evaluates `atan2`, which asks the
/// signs of its arguments numerically; the hyperbolic handlers reduce the
/// imaginary part with `Mod(im, pi)`. SymPy caches all of these
/// (`@cacheit` on `Function.__new__`).
fn memoized(f: Func) -> bool {
    matches!(
        f,
        Func::Arg
            | Func::Atan2
            | Func::Log
            | Func::Re
            | Func::Im
            | Func::Sign
            | Func::Abs
            | Func::Mod
    )
}

impl Context {
    /// `f(*args)` with evaluation.
    pub fn func_(&self, f: Func, args: Vec<Expr>) -> Expr {
        if !memoized(f) {
            // `Function.__new__`'s cacheit (the constructor memo; not
            // consulted while an error is pending: `eval_stamp`).
            return super::ctor_memo::memo(
                self,
                super::ctor_memo::Ctor::Func(f as u16),
                args,
                |args| self.func_uncached(f, args),
            );
        }
        let Some(stamp) = eval_stamp() else {
            return self.func_uncached(f, args);
        };
        let key = (crate::build::memo::ContextKey::of(self), f, args);
        if let Some(hit) = FUNC.with(|m| m.borrow().get(&key).cloned()) {
            return hit;
        }
        let r = self.func_uncached(f, key.2.clone());
        #[cfg(test)]
        let r = super::memo::profile::test_rule("func", r, || self.symbol("native_func"));
        if eval_stamp() == Some(stamp) {
            FUNC.with(|m| {
                let mut m = m.borrow_mut();
                if m.len() >= FUNC_LIMIT {
                    m.clear();
                }
                m.insert(key, r.clone());
            });
        }
        r
    }

    /// `f(part)` in the evaluation of `f` at an expression that `part` is a
    /// part of. The nesting is that of the expression, not of rules that may
    /// call each other without end, so it doesn't count for those.
    pub(crate) fn func_of_part(&self, f: Func, part: &Expr) -> Expr {
        let unevaluated = || self.intern(Node::Func(f, Box::new([part.clone()])));
        crate::recursion::nested_or(unevaluated, || {
            let depth = EVAL_DEPTH.replace(0);
            let _level = crate::unwind::OnDrop(|| EVAL_DEPTH.set(depth));
            self.f1(f, part)
        })
    }

    fn func_uncached(&self, f: Func, args: Vec<Expr>) -> Expr {
        if eval_error_pending() {
            return self.intern(Node::Func(f, args.into()));
        }
        // Guard against rules that call each other without end, which would
        // overflow the stack (SymPy raises RecursionError there).
        let depth = EVAL_DEPTH.get();
        let evaluated = if depth >= MAX_EVAL_DEPTH {
            note_trips(1);
            raise_eval(crate::Error::Unsupported(
                crate::recursion::RECURSION_MSG.into(),
            ));
            return self.intern(Node::Func(f, args.into()));
        } else {
            EVAL_DEPTH.set(depth + 1);
            // Restored also when a panic unwinds through `eval`.
            let _level = crate::unwind::OnDrop(|| EVAL_DEPTH.set(depth));
            self.eval_func(f, &args)
        };
        // Python's eval returning None means no evaluation, even when
        // that value is carried by a held-host-object expression.
        if let Some(e) = evaluated.filter(|e| !crate::opaque::is_none(e)) {
            return e;
        }
        // Function.__new__: evaluate numerically when every argument is a
        // float (or a complex number with float parts).
        let should: Vec<i64> = args.iter().map(|a| self.should_evalf(a)).collect();
        let node = self.intern(Node::Func(f, args.into()));
        if should.iter().min().is_some_and(|&p| p > 0) {
            let pr = *should.iter().max().expect("arguments");
            let n = super::evalf::prec_to_dps(pr);
            match self.evalf(&node, n, &super::evalf::EvalfOptions::default()) {
                Ok(v) => return v,
                Err(super::evalf::EvalfError::NotImplemented(m)) => {
                    raise_eval(crate::Error::Unsupported(m));
                }
                Err(_) => {}
            }
        }
        node
    }

    /// `cls.eval(*args)` of a built-in function class: the value, or
    /// `None` where the application stays unevaluated. This is the `eval`
    /// classmethod alone, without `Function.__new__`'s numeric evaluation
    /// of float arguments.
    pub fn func_eval(&self, f: Func, args: &[Expr]) -> crate::Result<Option<Expr>> {
        if args.len() < f.arity() || args.len() > f.max_arity() {
            return Err(crate::Error::Arity {
                func: f,
                expected: f.arity(),
                got: args.len(),
            });
        }
        self.check_all(args)?;
        if bela_mp::mpf::error_maybe_pending() {
            let _ = take_eval_error();
        }
        let depth = EVAL_DEPTH.get();
        if depth >= MAX_EVAL_DEPTH {
            return Err(crate::Error::Unsupported(
                crate::recursion::RECURSION_MSG.into(),
            ));
        }
        let evaluated = {
            EVAL_DEPTH.set(depth + 1);
            let _level = crate::unwind::OnDrop(|| EVAL_DEPTH.set(depth));
            self.eval_func(f, args)
        };
        if bela_mp::mpf::error_maybe_pending() {
            let evaluation_error = take_eval_error();
            if let Some(error) = super::take_deferred_error().or(evaluation_error) {
                return Err(error);
            }
        }
        // An `eval` never returns the application it was asked about.
        Ok(evaluated.filter(|e| {
            !crate::opaque::is_none(e)
                && !matches!(e.node(), Node::Func(g, a) if *g == f && a[..] == *args)
        }))
    }

    fn eval_func(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        if matches!(f, Func::Min | Func::Max) {
            return self.eval_minmax(f, args);
        }
        if f == Func::Piecewise {
            return self.eval_piecewise_func(args);
        }
        if f == Func::Log && args.len() == 2 {
            return Some(self.eval_log_base(&args[0], &args[1]));
        }
        if f == Func::LeviCivita {
            // any number of arguments, none included
            return self.special_fn_eval(f, args);
        }
        if let Some(r) = self.accum_eval_func(f, args) {
            return Some(r);
        }
        if let Some(r) = self.setexpr_eval_func(f, args) {
            return Some(r.unwrap_or_else(|e| {
                raise_eval(e);
                self.nan()
            }));
        }
        if let Some(result) = crate::ext::operations::of(&args[0])
            .and_then(|family| family.eval_func(self, f, &args[0]))
        {
            return Some(result.unwrap_or_else(|error| {
                super::defer_error(error);
                self.nan()
            }));
        }
        let a = &args[0];
        if matches!(f, Func::Conjugate | Func::Transpose | Func::Adjoint)
            && crate::opaque::is_none(a)
        {
            raise_eval(crate::Error::Attribute(format!(
                "'NoneType' object has no attribute '_eval_{}'",
                f.name()
            )));
            return None;
        }
        match f {
            Func::Sin => self.eval_sin(a),
            Func::Cos => self.eval_cos(a),
            Func::Tan => self.eval_tan(a),
            Func::Asin => self.eval_asin(a),
            Func::Acos => self.eval_acos(a),
            Func::Atan => self.eval_atan(a),
            Func::Atan2 => self.eval_atan2(&args[0], &args[1]),
            Func::Sinh | Func::Cosh | Func::Tanh => self.eval_hyperbolic(f, a),
            Func::Exp => self.eval_exp(a),
            Func::Log => self.eval_log(a),
            Func::Abs => self.eval_abs(a),
            Func::Asinh => self.eval_asinh(a),
            Func::Acosh => self.eval_acosh(a),
            Func::Atanh => self.eval_atanh(a),
            Func::Re => self.eval_re_im(a, true),
            Func::Im => self.eval_re_im(a, false),
            Func::Conjugate => self.eval_conjugate(a),
            Func::Arg => self.eval_arg(a),
            Func::Sign => self.eval_sign(a),
            Func::Cot => self.eval_cot(a),
            Func::Coth => self.eval_coth(a),
            Func::Acot => self.eval_acot(a),
            Func::Acoth => self.eval_acoth(a),
            Func::Sec | Func::Csc => self.eval_recip_trig(f, a),
            Func::Sech | Func::Csch => self.eval_recip_hyperbolic(f, a),
            Func::Asec => self.eval_asec(a),
            Func::Acsc => self.eval_acsc(a),
            Func::Asech => self.eval_asech(a),
            Func::Acsch => self.eval_acsch(a),
            Func::Min | Func::Max | Func::Piecewise => unreachable!("handled above"),
            Func::Floor => self.eval_round(false, a),
            Func::Ceiling => self.eval_round(true, a),
            Func::Frac => self.eval_frac(a),
            Func::TruncatedFrac => match a.as_number() {
                Some(Number::Integer(_)) => Some(self.zero()),
                Some(n @ Number::Rational(_)) => {
                    Some(self.sub_(a, &self.number(Number::Integer(trunc(n)?))))
                }
                _ => None,
            },
            Func::Mod => self.eval_mod(&args[0], &args[1]),
            Func::Jacobi
            | Func::Gegenbauer
            | Func::ChebyshevT
            | Func::ChebyshevU
            | Func::ChebyshevTRoot
            | Func::ChebyshevURoot
            | Func::Legendre
            | Func::AssocLegendre
            | Func::Hermite
            | Func::HermiteProb
            | Func::Laguerre
            | Func::AssocLaguerre => {
                crate::ext::special_functions::get().and_then(|methods| methods.eval(self, f, args))
            }
            f if f.is_codegen_fn() => crate::ext::codegen_functions::rules().eval(self, f, args),
            f if f.is_special_fn() || f.is_function_payload() => self.special_fn_eval(f, args),
            // `IntegralTransform` has no `eval`.
            f if f.is_transform() => None,
            Func::Adjoint => self.eval_adjoint_func(a),
            Func::Transpose => self.eval_transpose_func(a),
            Func::Heaviside
            | Func::DiracDelta
            | Func::Factorial
            | Func::Factorial2
            | Func::Binomial
            | Func::RisingFactorial
            | Func::FallingFactorial
            | Func::Gamma
            | Func::LogGamma
            | Func::Polygamma
            | Func::Zeta
            | Func::Beta
            | Func::Catalan
            | Func::Harmonic => unreachable!("F1 payload"),
            Func::Fibonacci
            | Func::Lucas
            | Func::Tribonacci
            | Func::Bernoulli
            | Func::Bell
            | Func::Euler
            | Func::Genocchi
            | Func::Andre
            | Func::Partition
            | Func::Motzkin => unreachable!("is_comb_number"),
            Func::Totient
            | Func::ReducedTotient
            | Func::Mobius
            | Func::Primenu
            | Func::Primeomega
            | Func::Primepi
            | Func::DivisorSigma
            | Func::UdivisorSigma
            | Func::LegendreSymbol
            | Func::JacobiSymbol
            | Func::KroneckerSymbol => unreachable!("is_nt_func"),
            Func::KroneckerDelta => self.eval_kronecker_delta(&args[0], &args[1], args.get(2)),
            _ => unreachable!("is_special_fn"),
        }
    }

    pub fn pi(&self) -> Expr {
        self.special(Special::Pi)
    }

    /// `-f(-arg)` for odd functions, `f(-arg)` for even ones.
    fn reflect(&self, f: Func, arg: &Expr, odd: bool) -> Expr {
        let inner = self.func_(f, vec![self.neg_(arg)]);
        if odd { self.neg_(&inner) } else { inner }
    }

    /// `sqrt(1 - 1/x**2)`.
    fn sqrt_1_minus_inv_sq(&self, x: &Expr) -> Expr {
        let inv = self.div_(&self.one(), &self.pow_(x, &self.int(2)));
        self.pow_(&self.sub_(&self.one(), &inv), &self.half())
    }

    /// `sqrt(1 + 1/x**2)`.
    fn sqrt_1_plus_inv_sq(&self, x: &Expr) -> Expr {
        let inv = self.div_(&self.one(), &self.pow_(x, &self.int(2)));
        self.pow_(&self.add_(vec![self.one(), inv]), &self.half())
    }

    /// `(2*pi_coeff).is_integer`.
    fn twice_integer(&self, pc: &Expr) -> bool {
        facts(&self.mul_(vec![self.int(2), pc.clone()])).integer() == Some(true)
    }

    /// A trigonometric `eval` with a non-rational `pi_coeff`: `f(pi_coeff*pi)`
    /// if that is a different argument.
    fn rebuild_pi_arg(&self, f: Func, arg: &Expr, pc: &Expr) -> Option<Expr> {
        let narg = self.mul_(vec![pc.clone(), self.pi()]);
        (narg != *arg).then(|| self.func_(f, vec![narg]))
    }

    /// `AccumBounds(-pi/2, pi/2)`, the value of `atan(zoo)`.
    fn half_pi_bounds(&self) -> Option<Expr> {
        self.accum_new(&self.pi_frac(-1, 2), &self.pi_frac(1, 2))
            .ok()
    }

    /// `pi * p / q`.
    fn pi_frac(&self, p: i64, q: i64) -> Expr {
        self.pi_times(&self.rat(Integer::Small(p), Integer::Small(q)))
    }

    /// `match_real_imag(z)`: `(r, i)` with `z = r + I*i` for real `r` and
    /// `i`, matched structurally.
    fn match_real_imag(&self, z: &Expr) -> Option<(Expr, Expr)> {
        let i_unit = self.imaginary_unit();
        let (mut r, mut im) = (Vec::new(), Vec::new());
        for t in self.make_add_args(z) {
            if crate::traverse::post_order(std::slice::from_ref(&t)).contains(&i_unit) {
                im.push(t);
            } else {
                r.push(t);
            }
        }
        let (r, im) = (self.add_(r), self.add_(im));
        if facts(&r).real() != Some(true) {
            return None;
        }
        if im.is_zero() {
            return Some((r, im));
        }
        let i = self.as_coefficient(&im, Special::ImaginaryUnit)?;
        (facts(&i).real() == Some(true)).then_some((r, i))
    }

    /// `floor(x)` for a real number `x`, when it can be decided.
    pub(crate) fn floor_real(&self, x: &Expr) -> Option<Integer> {
        if let Some(n) = x.as_number().filter(|n| n.is_exact()) {
            let (p, q) = n.as_fraction().unwrap();
            return Some(p.div_mod_floor(&q).0);
        }
        if !super::compare::is_comparable(x) {
            return None;
        }
        let v = complex_value(x)?.re;
        let k = v.floor();
        if k.abs() > 9e15 {
            return None;
        }
        // Near an integer the float floor could be off by one: decide the
        // sign of x - round(x) symbolically.
        let near = v.round();
        if (v - near).abs() < 1e-9 {
            let d = self.sub_(x, &self.int(near as i64));
            return match facts(&d).extended_nonnegative() {
                Some(true) => Some(Integer::from(near as i64)),
                Some(false) => Some(Integer::from(near as i64 - 1)),
                None => None,
            };
        }
        Some(Integer::from(k as i64))
    }

    /// `log(exp(z))` for a number `z = r + I*i` with real `r`, `i`: the
    /// imaginary part is reduced into `(-pi, pi]`.
    fn log_exp_number(&self, z: &Expr) -> Option<Expr> {
        let i_unit = self.imaginary_unit();
        let (r, i) = self.match_real_imag(z)?;
        if i.is_zero() || !super::compare::is_comparable(&i) {
            return None;
        }
        // i %= 2*pi (Mod's evaluation by ratio), then shift above pi.
        let ratio = self.div_(&i, &self.mul_(vec![self.int(2), self.pi()]));
        let mut i = if facts(&ratio).integer() == Some(true) {
            self.zero()
        } else {
            self.mod_pi(&i, 2)
        };
        if self.gt(&i, &self.pi()) {
            i = self.sub_(&i, &self.mul_(vec![self.int(2), self.pi()]));
        }
        let ii = self.expand_mul_shallow(&self.mul_(vec![i, i_unit]));
        Some(self.add_(vec![r, ii]))
    }

    /// `Mod(ang, k*pi)` for a real number `ang`: `ang - n*k*pi`.
    fn mod_pi(&self, ang: &Expr, k: i64) -> Expr {
        // `ang %= k*pi`: Mod's evaluation, which takes the integer part of
        // the ratio exactly (a double would be off for a large `ang`).
        let period = self.mul_(vec![self.int(k), self.pi()]);
        self.mod_eval(ang, &period).unwrap_or_else(|| ang.clone())
    }

    /// Whether `a > b` for real numbers (decided as `Expr.__gt__` does,
    /// at the precision it takes).
    fn gt(&self, a: &Expr, b: &Expr) -> bool {
        self.is_gt(a, b) == Some(true)
    }

    fn lookup(table: &[(Expr, Expr)], key: &Expr) -> Option<Expr> {
        table.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    /// A function built as `func(arg, evaluate=False)`.
    fn func_raw(&self, f: Func, a: Expr) -> Expr {
        self.intern(Node::Func(f, vec![a].into()))
    }

    pub fn half(&self) -> Expr {
        self.rat(Integer::ONE, Integer::Small(2))
    }

    /// `sqrt(1 + x**2)`.
    fn sqrt1p(&self, x: &Expr) -> Expr {
        let s = self.add_(vec![self.one(), self.pow_(x, &self.int(2))]);
        self.pow_(&s, &self.half())
    }

    /// `sqrt(1 - x**2)`.
    fn sqrt1m(&self, x: &Expr) -> Expr {
        let s = self.sub_(&self.one(), &self.pow_(x, &self.int(2)));
        self.pow_(&s, &self.half())
    }

    /// `sqrt(x**2 + y**2)`.
    fn hypot(&self, x: &Expr, y: &Expr) -> Expr {
        let s = self.add_(vec![self.pow_(x, &self.int(2)), self.pow_(y, &self.int(2))]);
        self.pow_(&s, &self.half())
    }
}

/// Symbols of `e` of unknown realness that don't only occur inside `Abs`.
fn symbols_outside_abs(e: &Expr) -> Vec<Expr> {
    let mut out = Vec::new();
    let mut stack = vec![e.clone()];
    let mut seen = crate::hash::ExprSet::default();
    while let Some(n) = stack.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        match n.node() {
            Node::Symbol(_) => {
                if facts(&n).extended_real().is_none() {
                    out.push(n.clone());
                }
            }
            Node::Func(Func::Abs, _) => {}
            _ => stack.extend(n.args().iter().cloned()),
        }
    }
    out
}

/// `is_algebraic` for expressions without free symbols.
/// `is_comparable`: a real number whose value can be computed.
pub(super) fn is_comparable(e: &Expr) -> bool {
    super::compare::is_comparable(e)
}

#[cfg(test)]
mod numeric_constant_coefficient_tests;
