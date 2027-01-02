//! The `Integral` node: `Integral(function, *limits)`, each limit a `Tuple`
//! `(x,)`, `(x, b)` or `(x, a, b)` (SymPy's `Integral`, an
//! `AddWithLimits`). Its hints, construction and the class methods the kernel calls
//! (`_eval_is_zero`, `_eval_derivative`, `_eval_simplify`, `_eval_nseries`)
//! are the kernel's (`bela_core::integration`); this module has the rest.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/integrals.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod as_sum;
pub mod atan_continuity;
pub(crate) mod binomial;
pub(crate) mod definite;
pub mod doit;
mod effort;
mod endpoint_germs;
pub(crate) mod exceptional;
mod function_singularities;
pub(crate) mod path;
#[cfg(test)]
mod polar_limit_tests;
pub(crate) mod pole_free;
mod poles;
pub mod principal_value;
pub(crate) mod reorder;
pub(crate) mod rest;
mod settle;
#[cfg(test)]
mod simplify_tests;
pub(crate) mod singular_points;
pub mod transform;
pub(crate) mod with_floats;

use crate::error::Result;
use crate::expr::Expr;

pub use crate::integration::{Conds, IntegralHints};
pub use effort::with_highest_effort;

/// Let explicitly supplied assumptions discharge convergence conditions during
/// an integral call. If the host facts are not usable, leave the result guarded.
pub fn with_assumptions<T>(facts: &[Expr], c: &bela_core::Context, run: impl FnOnce() -> T) -> T {
    use bela_assumptions_checked::native_conditions as scope;

    struct Scope<'a>(&'a bela_core::Context, i64);
    impl Drop for Scope<'_> {
        fn drop(&mut self) {
            let _ = scope::leave(self.0, self.1);
        }
    }

    let _active = if facts.is_empty() {
        None
    } else {
        scope::enter(c, facts).ok().map(|token| Scope(c, token))
    };
    run()
}

/// A symbolic zero-base power is zero only where its exponent has
/// positive real part. In particular, dropping the power can turn a
/// singular integrand into a smooth one.
pub(crate) fn check_zero_base_domain(f: &Expr, limits: &[Expr]) -> Result<()> {
    use crate::assume::{Fact, ask};
    use crate::expr::Node;

    let c = f.context();
    // Inspect arithmetic factors and terms. Opaque function arguments
    // retain their own domain/evaluation rules and need not be reduced.
    let mut terms = vec![f];
    while let Some(term) = terms.pop() {
        match term.node() {
            Node::Add(_) | Node::Mul(_) => terms.extend(term.args()),
            Node::Pow([base, exponent]) => {
                if base.as_number().is_some_and(|n| n.is_zero()) {
                    let free = c.free_symbols(exponent);
                    if limits
                        .iter()
                        .any(|limit| limit.args().first().is_some_and(|x| free.contains(x)))
                        && ask(&c.re_(exponent), Fact::Positive) != Some(true)
                    {
                        return Err(crate::error::Error::NotImplemented(
                            "zero-base power requires conditions on its exponent".into(),
                        ));
                    }
                }
                terms.extend([base, exponent]);
            }
            _ => (),
        }
    }
    Ok(())
}

/// The method flags and `conds` that `doit` passes on to
/// `_eval_integral` (its `eval_kwargs`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct EvalKw {
    pub meijerg: Option<bool>,
    pub risch: Option<bool>,
    pub manual: Option<bool>,
    pub heurisch: Option<bool>,
    pub conds: Conds,
}

impl EvalKw {
    /// No method chosen: try them all.
    pub(crate) fn default_kw(conds: Conds) -> EvalKw {
        EvalKw {
            meijerg: None,
            risch: None,
            manual: None,
            heurisch: None,
            conds,
        }
    }

    /// `manual or meijerg or risch`.
    pub(crate) fn special(&self) -> bool {
        self.manual == Some(true) || self.meijerg == Some(true) || self.risch == Some(true)
    }

    pub(crate) fn hints(&self) -> IntegralHints {
        IntegralHints {
            deep: false,
            meijerg: self.meijerg,
            risch: self.risch,
            manual: self.manual,
            heurisch: self.heurisch,
            conds: self.conds,
            ..Default::default()
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait IntegralContextInternal {
    /// `Integral(...)._eval_interval(x, a, b)` (`ExprWithLimits`): the
    /// limit of `x` replaced by `(x, a, b)`.
    fn limits_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr>;
}

impl IntegralContextInternal for crate::Context {
    fn limits_eval_interval(
        &self,
        e: &Expr,
        x: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> Result<Expr> {
        let args = e.args();
        let mut limits = vec![];
        let mut orientation = 1;
        for l in &args[1..] {
            if l.args()[0] == *x {
                let mut v = vec![x.clone()];
                v.extend(a.cloned());
                v.extend(b.cloned());
                if a.is_some() && b.is_none() {
                    orientation = -orientation;
                }
                limits.push(self.tuple_(v));
            } else {
                limits.push(l.clone());
            }
        }
        let kind = match e.node() {
            crate::expr::Node::Compound(k, _) => *k,
            _ => unreachable!(),
        };
        self.limits_new_(kind, &args[0], limits, orientation)
    }
}
