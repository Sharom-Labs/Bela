//! `simplify` from `sympy/simplify/simplify.py`, with `collect_abs` and
//! `Expr.normal`.
//!
//! The steps bela can't do yet raise `NotImplementedError`: Piecewise
//! conditions in a single symbol (they need sets), and simplify with a
//! custom measure.
#[allow(unused_imports)]
use crate::prelude::*;

use super::fu::has_where;
use crate::Result;
use crate::assume::facts;
use crate::build::expand::Hints;
use crate::build::power_options::Combine;
use crate::error::Error;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::order::sympy_args;
use crate::traverse::post_order;

// The options and per-thread settings are the kernel's; the old paths
// stay for the callers outside the kernel's own modules.
pub use crate::settings::*;

pub mod bessel;
pub mod floating;
pub mod inverses;
pub mod normalization;
pub mod pipeline;
mod subexpr;

fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("simplify: {m}"))
}

fn has_func(e: &Expr, pred: &dyn Fn(Func) -> bool) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if pred(*f)))
}

/// A `CombinatorialFunction`.
fn is_combinatorial(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Factorial | Factorial2 | Binomial | RisingFactorial | FallingFactorial
    )
}

fn is_trig_or_hyp(f: Func) -> bool {
    use Func::*;
    matches!(
        f,
        Sin | Cos | Tan | Cot | Sec | Csc | Sinh | Cosh | Tanh | Coth | Sech | Csch
    )
}

thread_local! {
    /// `simplify(e, **opts)` with `count_ops` as the measure: SymPy's
    /// `simplify` and the solvers simplify the same subexpressions again
    /// and again.
    static SIMPLIFY: crate::build::memo::Memo<OptsKey, Result<Expr>> = Default::default();
}

/// Empty the `simplify` memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&SIMPLIFY);
}

/// `measure(e) > ratio*measure(original)`, failing as SymPy's for a ratio
/// that can't multiply a number.
fn exceeds_ratio(ctx: &Context, e: &Expr, original: &Expr, ratio: f64) -> Result<bool> {
    if ratio.is_nan()
        && let Some(m) = ratio_error()
    {
        // SymPy evaluates measure(expr) first.
        ctx.simplify_measure(e);
        return Err(Error::Type(m));
    }
    Ok(ctx.simplify_measure(e) > ratio * ctx.simplify_measure(original))
}

thread_local! {
    /// How many times `simplify` has called the quantity simplifier on this
    /// thread: a run that never called it has the same answer under any
    /// quantity simplifier, so it can be remembered.
    static QUANTITY_CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
#[cfg(test)]
thread_local! {
    /// How many times `simplify` has run (rather than answered from its
    /// memo) on this thread.
    static SIMPLIFY_RUNS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[path = "simplify_tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplifyContext {
    /// `simplify(expr, ratio, measure=count_ops, rational=False, inverse,
    /// doit)`: the implementation `install` registers for
    /// `Context::simplify` (`crate::ext::simplify`).
    fn simplify_run(&self, expr: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl SimplifyContext for crate::Context {
    fn simplify_run(&self, expr: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        if opts.wider {
            let plain = SimplifyOpts {
                wider: false,
                ..opts
            };
            let again = |e: &Expr| self.simplify_run(e, plain);
            return crate::wider::wider(self, &again(expr)?, again);
        }
        if !crate::pure::verifying()
            && !expr.has_impure_opaque()
            && measure_installed()
            && keyless_shorter().is_none()
            && quantity_simplifier().is_none()
            && ratio_error().is_none()
            && let Some(memo) = pure_simplify_memo()
        {
            let key = (
                crate::build::memo::Setting::of(self),
                expr.clone(),
                (
                    opts.ratio.map(f64::to_bits),
                    opts.inverse,
                    opts.doit,
                    opts.rational,
                    false,
                ),
            );
            let hit = memo.borrow().get(&key).cloned();
            if let Some(hit) = hit {
                crate::pure::hit();
                if crate::pure::debug() {
                    let fresh = crate::pure::verify(|| self.simplify_guarded(expr, opts))?;
                    if hit != fresh {
                        return Err(crate::pure::mismatch());
                    }
                }
                return Ok(hit);
            }
            let stamp = crate::build::func::eval_stamp();
            let dummies = crate::expr::dummy_count();
            let result = crate::recursion::nested(|| self.simplify_guarded(expr, opts))??;
            if stamp.is_some()
                && stamp == crate::build::func::eval_stamp()
                && dummies == crate::expr::dummy_count()
            {
                let old = if memo.borrow().len() >= 4096 {
                    Some(std::mem::take(&mut *memo.borrow_mut()))
                } else {
                    None
                };
                drop(old);
                let old = memo.borrow_mut().insert(key, result.clone());
                drop(old);
            }
            return Ok(result);
        }
        // A custom measure may answer differently from call to call: those
        // runs aren't remembered. Nor are those that raise a ratio's
        // `TypeError`, whose message the key doesn't record.
        if measure_installed()
            || ratio_error().is_some()
            || matches!(
                expr.node(),
                Node::Number(_) | Node::Symbol(_) | Node::Special(_)
            )
        {
            return crate::recursion::nested(|| self.simplify_guarded(expr, opts))?;
        }
        // The unit registry's callback may also answer differently from
        // call to call, so with one installed only the runs that never
        // called it are remembered (apart from the runs without one, whose
        // quantities stay as they are). Without this, the deep step's
        // simplification of function arguments, which each argument's own
        // simplify repeats below it, makes nested functions such as
        // `floor(floor(x/2)/2)` exponential in the nesting depth.
        let units = quantity_simplifier().is_some();
        let key = (
            opts.ratio.map(f64::to_bits),
            opts.inverse,
            opts.doit,
            opts.rational,
            units,
        );
        let calls = std::cell::Cell::new(0);
        crate::build::memo::memoized_checked(
            &SIMPLIFY,
            4096,
            self,
            expr,
            key,
            || {
                calls.set(QUANTITY_CALLS.get());
                crate::recursion::nested(|| self.simplify_guarded(expr, opts))?
            },
            |_| !units || QUANTITY_CALLS.get() == calls.get(),
        )
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplifyContextInternal {
    /// `shorter(*choices)`: the first choice of least `measure`, or the
    /// first if they are all equal.
    fn shorter(&self, choices: &[Expr]) -> Expr;
    /// `done(e)`: `doit`, then the shorter of it and `collect_abs` of it.
    fn simplify_done(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}

impl SimplifyContextInternal for crate::Context {
    fn shorter(&self, choices: &[Expr]) -> Expr {
        if choices.iter().all(|c| *c == choices[0]) {
            return choices[0].clone();
        }
        let mut best = &choices[0];
        if let Some(less) = keyless_shorter() {
            for c in &choices[1..] {
                if less(c, best) {
                    best = c;
                }
            }
            return best.clone();
        }
        let mut m = self.simplify_measure(best);
        for c in &choices[1..] {
            let k = self.simplify_measure(c);
            if k < m {
                best = c;
                m = k;
            }
        }
        best.clone()
    }
    fn simplify_done(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        // `e.doit()` re-evaluates unevaluated nodes (as `cos(x - pi/6,
        // evaluate=False)` from `rewrite`).
        let e = if opts.doit { self.doit(e)? } else { e.clone() };
        Ok(self.shorter(&[e.clone(), self.collect_abs(&e)]))
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_11.rs"));
