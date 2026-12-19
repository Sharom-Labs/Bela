//! `Expr.is_constant(simplify=False, failing_number=True)` and
//! `Expr._random` from `sympy/core/expr.py`, as `Expr.equals` uses them.
//!
//! SymPy evaluates at points drawn with `random.uniform` (from the global
//! `sympy.core.random.rng`, unseeded) inside fixed bounds. bela draws the
//! same way from Python's Mersenne Twister, seeded with 0 at the start of
//! each outermost `equals` call, so a result is reproducible and is what
//! SymPy gives right after `sympy.core.random.seed(0)`. Where SymPy's
//! result doesn't depend on the draw (the value is the same at almost every
//! point in the bounds), the two always agree. Where it does, SymPy's result
//! varies from run to run: e.g. `(sqrt(x**2) - x).equals(0)` is `False`
//! when SymPy's real draw is negative (about half the time) and `None`
//! otherwise; after `seed(0)` the draw is positive, and both give `None`.
//! With several symbols SymPy hands out the draws in set order, which
//! depends on the string hash seed; bela uses sort-key order.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::RefCell;

use bela_ntheory::rng::PyRandom;

use crate::Result;
use crate::assume::is_number;
use crate::build::evalf::EvalfOptions;
use crate::build::simplification_options::NsimplifyOpts;
use crate::error::Error;
use crate::expr::{Expr, Func, Node, Special};

pub use crate::build::simplification_options::Constant;

/// `(re_min, im_min, re_max, im_max)` for `_random`.
type Bounds = (f64, f64, f64, f64);

/// `_random()`'s default bounds.
pub(super) const DEFAULT_BOUNDS: Bounds = (-1.0, -1.0, 1.0, 1.0);

thread_local! {
    /// `sympy.core.random.rng` for the `equals` call in progress.
    static RNG: RefCell<Option<PyRandom>> = const { RefCell::new(None) };
}

/// Whether no `equals` call is drawing from the random state (see
/// `crate::par`).
pub(crate) fn at_default() -> bool {
    RNG.with(|r| r.borrow().is_none())
}

/// Clears the random state when the outermost `equals` call ends.
struct RngScope(bool);

impl Drop for RngScope {
    fn drop(&mut self) {
        if self.0 {
            RNG.with(|r| *r.borrow_mut() = None);
        }
    }
}

/// Runs `f` (an `equals` call) with SymPy's random state as right after
/// `seed(0)`; nested calls go on drawing from the same state.
pub(super) fn with_seeded_rng<T>(f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    let outer = RNG.with(|r| {
        let mut r = r.borrow_mut();
        let outer = r.is_none();
        if outer {
            *r = Some(PyRandom::from_u64(0));
        }
        outer
    });
    let _scope = RngScope(outer);
    f()
}

/// `uniform(a, b)`, from the state of [`with_seeded_rng`]. Outside one
/// it draws from a fresh state without keeping it: state left behind
/// would shift every later `equals` and `_random` on the thread.
fn uniform(a: f64, b: f64) -> f64 {
    RNG.with(|r| match r.borrow_mut().as_mut() {
        Some(rng) => rng.uniform(a, b),
        None => {
            debug_assert!(false, "uniform() outside with_seeded_rng");
            PyRandom::from_u64(0).uniform(a, b)
        }
    })
}

// A failed sample is caught by is_constant/_random, but construction may
// have recorded that exception in either deferred-error slot as well as
// returning Err. Do not leak it into the next sample or differentiation,
// and do not consume an exception belonging to an enclosing evaluation.
pub(super) fn sample<T>(f: impl FnOnce() -> Result<T>) -> Result<T> {
    let previous = crate::build::take_deferred_error();
    let previous_eval = crate::build::func::take_eval_error();
    let result = f();
    let failure = crate::build::take_deferred_error();
    let eval_failure = crate::build::func::take_eval_error();
    if let Some(error) = previous {
        crate::build::defer_error(error);
    }
    if let Some(error) = previous_eval {
        crate::build::func::raise_eval(error);
    }
    result.and_then(|value| match failure.or(eval_failure) {
        Some(error) => Err(error),
        None => Ok(value),
    })
}

#[cfg(test)]
#[path = "constant/sampling_tests.rs"]
mod sampling_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsConstantContext {
    /// `e._random(n, re_min, im_min, re_max, im_max)`, drawing as SymPy
    /// does right after `seed(0)` (or, inside `equals`, from its state).
    /// An invalid first substituted probe gives `None`; numerical-only
    /// probes and later evaluations propagate their errors.
    fn random_eval(
        &self,
        e: &Expr,
        n: Option<i64>,
        bounds: (f64, f64, f64, f64),
    ) -> Result<Option<Expr>>;
    /// `e.is_constant(*wrt, simplify=simplify, failing_number=failing_number)`
    /// for an `e` that is not a number: whether `e` doesn't depend on `wrt`
    /// (by default its free symbols), from values at sample points and the
    /// derivatives. `None` (in `Option`) where bela doesn't follow SymPy
    /// (free symbols that aren't plain symbols). Without `failing_number`
    /// the result is never [`Constant::Failing`].
    /// Its sample points come from the random state of [`with_seeded_rng`]
    /// (an enclosing `equals` call's, or a fresh one cleared afterwards).
    fn is_constant(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Option<Constant>>;
}

impl EqualsConstantContext for crate::Context {
    fn random_eval(
        &self,
        e: &Expr,
        n: Option<i64>,
        bounds: (f64, f64, f64, f64),
    ) -> Result<Option<Expr>> {
        self.check(e)?;
        with_seeded_rng(|| match sample(|| self.random_value(e, n, bounds)) {
            Err(Error::Unsupported(_)) => Ok(None),
            r => r,
        })
    }
    fn is_constant(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Option<Constant>> {
        if let Node::Pow(_) = e.node() {
            return with_seeded_rng(|| self.pow_is_constant(e, wrt, simplify)).map(Some);
        }
        with_seeded_rng(|| self.is_constant_sampled(e, wrt, simplify, failing_number))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsConstantContextInternal {
    /// `Expr._random(n, re_min, im_min, re_max, im_max)`: the value of `e`
    /// at a random point within the bounds, at a precision with
    /// significance, or `None`.
    fn random_value(&self, e: &Expr, n: Option<i64>, bounds: Bounds) -> Result<Option<Expr>>;
    /// Constancy sampling uses _random's own narrowly scoped error
    /// handler, not a blanket catch of numerical failures.
    fn random_value_for_constancy(&self, e: &Expr, bounds: Bounds) -> Result<Option<Expr>>;
    /// `b.equals(a) is False`, with an undecidable comparison as `None`.
    fn differs(&self, b: &Expr, a: &Expr) -> Result<bool>;
    /// `e.is_constant(simplify=False, failing_number=True)` for an `e`
    /// that is not a number, or `None` (in `Option`) where bela doesn't
    /// follow SymPy (free symbols that aren't plain symbols).
    fn is_constant_failing(&self, e: &Expr) -> Result<Option<Constant>>;
    /// `Pow.is_constant(*wrt, simplify=simplify)`: from the base and the
    /// exponent of the (simplified) power, never a failing number.
    fn pow_is_constant(&self, e: &Expr, wrt: &[Expr], simplify: bool) -> Result<Constant>;
    fn is_constant_sampled(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Option<Constant>>;
    /// `e.subs({s: v for s in syms}, simultaneous=True)`, `None` on a
    /// `ZeroDivisionError`.
    fn subs_constant(&self, e: &Expr, syms: &[Expr], v: i64) -> Result<Option<Expr>>;
}

impl EqualsConstantContextInternal for crate::Context {
    fn random_value(&self, e: &Expr, n: Option<i64>, bounds: Bounds) -> Result<Option<Expr>> {
        let mut free: Vec<Expr> = self.free_symbols(e).into_iter().collect();
        free.sort_by_key(crate::order::sort_key);
        let (re_min, im_min, re_max, im_max) = bounds;
        // random_complex_number(re_min, im_min, re_max, im_max, rational=True)
        let rational = |v: f64| {
            let opts = NsimplifyOpts {
                rational: Some(true),
                ..NsimplifyOpts::default()
            };
            self.nsimplify(&self.float(v), &opts)
        };
        let mut reps = vec![];
        for s in &free {
            let (a, b) = (uniform(re_min, re_max), uniform(im_min, im_max));
            let im = self.mul_(vec![rational(b)?, self.imaginary_unit()]);
            reps.push((s.clone(), self.add_(vec![rational(a)?, im])));
        }
        let opts = EvalfOptions {
            subs: (!reps.is_empty()).then_some(reps),
            ..EvalfOptions::default()
        };
        let ev = |n: i64| -> Result<Expr> {
            use crate::build::evalf::EvalfError as E;
            self.evalf(e, n, &opts).map_err(|error| match error {
                E::Value(message) => Error::InvalidArgument(message),
                E::Type(message) => Error::Type(message),
                E::Unsupported(message)
                | E::NotImplemented(message)
                | E::PrecisionExhausted(message) => Error::Unsupported(message),
            })
        };
        // the precision of `abs(e.evalf(n, subs=reps))`, `None` without one
        let mag = |n: i64| -> Result<Option<i64>> {
            let a = self.func_(Func::Abs, vec![ev(n)?]);
            Ok(match a.as_number() {
                Some(n) => Some(n.prec()),
                None if matches!(
                    a.node(),
                    Node::Special(Special::Infinity | Special::NaN | Special::ComplexInfinity)
                ) =>
                {
                    Some(-1)
                }
                None => None,
            })
        };
        // Source catches ValueError/TypeError only for the first probe
        // with free-symbol substitutions, not for a numeric expression
        // or for later precision escalation/final evaluation.
        let first = sample(|| mag(2));
        let first = match first {
            Err(error)
                if !free.is_empty()
                    && matches!(
                        error.exception_kind(),
                        crate::error::foreign::ExceptionKind::Value
                            | crate::error::foreign::ExceptionKind::Type
                    ) =>
            {
                return Ok(None);
            }
            result => result?,
        };
        let Some(mut p) = first else {
            return Ok(None);
        };
        let mut prec = 1;
        if p == 1 {
            for pr in bela_mp::int::giant_steps(2, 333, 2) {
                prec = pr;
                match sample(|| mag(pr))? {
                    Some(q) => p = q,
                    None => return Ok(None),
                }
                if p != 1 {
                    break;
                }
            }
        }
        if p != 1 {
            return Ok(Some(sample(|| ev(n.unwrap_or(prec.max(15))))?));
        }
        Ok(None)
    }
    fn random_value_for_constancy(&self, e: &Expr, bounds: Bounds) -> Result<Option<Expr>> {
        match sample(|| self.random_value(e, None, bounds)) {
            // RecursionError is no error _random handles.
            Err(e @ Error::Unsupported(_)) if !crate::recursion::is_recursion_error(&e) => Ok(None),
            result => result,
        }
    }
    fn differs(&self, b: &Expr, a: &Expr) -> Result<bool> {
        match self.equals(b, a) {
            Ok(v) => Ok(v == Some(false)),
            Err(Error::Unsupported(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn is_constant_failing(&self, e: &Expr) -> Result<Option<Constant>> {
        self.is_constant(e, &[], false, true)
    }
    fn pow_is_constant(&self, e: &Expr, wrt: &[Expr], simplify: bool) -> Result<Constant> {
        self.check(e)?;
        let expr = if simplify {
            self.simplify(e, crate::settings::SimplifyOpts::default())?
        } else {
            e.clone()
        };
        let (b, x) = self.as_base_exp(&expr);
        let zero = self.zero();
        if self.equals(&b, &zero)? == Some(true) {
            // recalculate with assumptions in case it's unevaluated
            let new = self.pow(&b, &x)?;
            if new != expr {
                return Ok(self
                    .is_constant(&new, &[], true, false)?
                    .unwrap_or(Constant::Unknown));
            }
        }
        let truth = |c: Option<Constant>| match c {
            Some(Constant::True) | Some(Constant::Failing(_)) => Some(true),
            Some(Constant::False) => Some(false),
            // free symbols that aren't plain symbols: not decided here
            Some(Constant::Unknown) | None => None,
        };
        let econ = truth(self.is_constant(&x, wrt, true, false)?);
        let bcon = truth(self.is_constant(&b, wrt, true, false)?);
        match bcon {
            Some(true) => {
                if econ == Some(true) {
                    return Ok(Constant::True);
                }
                if self.equals(&b, &zero)? == Some(false) {
                    return Ok(Constant::False);
                }
            }
            None => return Ok(Constant::Unknown),
            Some(false) => {}
        }
        Ok(match self.equals(&x, &zero)? {
            Some(true) => Constant::True,
            Some(false) => Constant::False,
            None => Constant::Unknown,
        })
    }
    fn is_constant_sampled(
        &self,
        e: &Expr,
        wrt: &[Expr],
        simplify: bool,
        failing_number: bool,
    ) -> Result<Option<Constant>> {
        self.check(e)?;
        let free = self.free_symbols(e);
        if free.is_empty() {
            return Ok(Some(Constant::True));
        }
        if free.iter().any(|s| !matches!(s.node(), Node::Symbol(_))) {
            return Ok(None);
        }
        // only some symbols, none of them free: constant with respect to them
        if !wrt.is_empty() && !wrt.iter().any(|w| free.contains(w)) {
            return Ok(Some(Constant::True));
        }
        let mut syms: Vec<Expr> = free.iter().cloned().collect();
        syms.sort_by_key(crate::order::sort_key);
        let wrt: Vec<Expr> = if wrt.is_empty() {
            syms.clone()
        } else {
            wrt.to_vec()
        };
        let expr = if simplify {
            self.simplify(e, crate::settings::SimplifyOpts::default())?
        } else {
            e.clone()
        };
        if crate::assume::facts(&expr).zero() == Some(true) {
            return Ok(Some(Constant::True));
        }
        // differentiate only with respect to symbols that are numbers
        let wrt_number: Vec<Expr> = wrt
            .into_iter()
            .filter(|w| crate::kind::kind(w) == crate::kind::Kind::Number)
            .collect();
        let nan = |x: &Expr| matches!(x.node(), Node::Special(Special::NaN));
        let mut failing = None;
        // try 0 (for a) and 1 (for b), then a random real and a random
        // complex point
        let all_numbers =
            wrt_number.len() == free.len() && wrt_number.iter().all(|w| free.contains(w));
        if all_numbers {
            if let Some(a) = self.subs_constant(&expr, &syms, 0)?.filter(|a| !nan(a)) {
                let b = self.subs_constant(&expr, &syms, 1)?;
                if let Some(b) = b.filter(|b| !nan(b)) {
                    if self.differs(&b, &a)? {
                        return Ok(Some(Constant::False));
                    }
                }
                let b = self.random_value_for_constancy(&expr, (-1.0, 0.0, 1.0, 0.0))?;
                if let Some(b) = b.filter(|b| !nan(b)) {
                    if self.differs(&b, &a)? {
                        return Ok(Some(Constant::False));
                    }
                }
                let b = self.random_value_for_constancy(&expr, DEFAULT_BOUNDS)?;
                if let Some(b) = b.filter(|b| !nan(b)) {
                    if self.differs(&b, &a)? {
                        return Ok(Some(Constant::False));
                    }
                    failing = Some(if is_number(&a) { a } else { b });
                }
            }
        }
        // a nonzero derivative: False when it's a number, else the
        // failing number (if asked for)
        for w in &wrt_number {
            let mut deriv = self.diff1(&expr, w)?;
            if simplify {
                deriv = self.simplify(&deriv, crate::settings::SimplifyOpts::default())?;
            }
            if !deriv.is_zero() {
                let (_, t) = self.as_coeff_add(&deriv);
                let pure = t.is_zero() || self.pure_complex(&deriv).is_some();
                if !pure && failing_number {
                    return Ok(Some(match failing {
                        Some(n) => Constant::Failing(n),
                        None => Constant::Unknown,
                    }));
                }
                return Ok(Some(Constant::False));
            }
        }
        // fuzzy_not(fuzzy_or(den.is_zero for den in denoms(self)))
        let mut all_nonzero = true;
        for d in self.denoms_of(e, &[]) {
            match crate::assume::facts(&d).zero() {
                Some(true) => return Ok(Some(Constant::False)),
                Some(false) => {}
                None => all_nonzero = false,
            }
        }
        Ok(Some(if all_nonzero {
            Constant::True
        } else {
            Constant::Unknown
        }))
    }
    fn subs_constant(&self, e: &Expr, syms: &[Expr], v: i64) -> Result<Option<Expr>> {
        // Simultaneous substitution must protect derivative variables:
        // substituting x=0 in f(x).diff(x) gives Subs(..., x, 0), not a
        // derivative with respect to the number 0.
        let pairs: Vec<_> = syms.iter().map(|s| (s.clone(), self.int(v))).collect();
        // Source's try covers both substitution and the NaN fallback's
        // fixed-point _random call. Only ZeroDivisionError is caught here.
        match sample(|| {
            let value = self.subs_simultaneous_pairs(e, &pairs)?;
            if matches!(value.node(), Node::Special(Special::NaN)) {
                let point = v as f64;
                self.random_value_for_constancy(e, (point, 0.0, point, 0.0))
            } else {
                Ok(Some(value))
            }
        }) {
            Err(error)
                if error.exception_kind() == crate::error::foreign::ExceptionKind::ZeroDivision =>
            {
                Ok(None)
            }
            result => result,
        }
    }
}
