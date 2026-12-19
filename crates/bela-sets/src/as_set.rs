//! `Boolean.as_set` and `Relational.as_set` for univariate real conditions
//! (`sympy/logic/boolalg.py`, `sympy/core/relational.py` and
//! `solve_univariate_inequality` in `sympy/solvers/inequalities.py`).
//!
//! `solve_univariate_inequality` is ported for rational functions whose
//! numerator and denominator have roots that `roots` finds and whose
//! reality is known; other conditions (where SymPy would use `solveset` or
//! a `ConditionSet`) are unsupported.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_false, is_true};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node, Special};

/// Whether `e` has a function of `x` that may be periodic.
fn has_periodic(e: &Expr, x: &Expr) -> bool {
    use crate::expr::Func;
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| match n.node() {
            Node::Func(f, a) => {
                !matches!(f, Func::Abs | Func::Min | Func::Max)
                    && crate::traverse::post_order(a).contains(x)
            }
            Node::Pow([b, p]) => {
                // exp(x)**... and E**x
                matches!(b.node(), Node::Special(Special::E))
                    && crate::traverse::post_order(std::slice::from_ref(p)).contains(x)
            }
            _ => false,
        })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AsSetContext {
    /// `b.as_set()` for a Boolean `b`.
    fn sets_as_set(&self, b: &Expr) -> Result<Expr>;
}

impl AsSetContext for crate::Context {
    fn sets_as_set(&self, b: &Expr) -> Result<Expr> {
        crate::install();
        self.check(b)?;
        // Symbol.as_set is the universal set too.
        if is_true(b) || matches!(b.node(), Node::Symbol(_)) {
            return Ok(self.universal_set());
        }
        if is_false(b) {
            return Ok(self.empty_set());
        }
        if let Node::Compound(Compound::Contains, a) = b.node() {
            return Ok(a[1].clone());
        }
        let free = self.free_symbols(b);
        if free.len() != 1 {
            return Err(Error::NotImplemented(
                "Sorry, as_set has not yet been implemented for multivariate expressions".into(),
            ));
        }
        let x = free.into_iter().next().unwrap();
        // Periodic relationals are solved first; one that holds always or
        // never is replaced by its set as a relational.
        let mut reps = crate::hash::ExprMap::default();
        for n in crate::traverse::post_order(std::slice::from_ref(b)) {
            if let Node::Compound(k, _) = n.node()
                && k.is_relational()
                && self.relational_is_periodic(&n, &x)
            {
                let s = self.eval_as_set(&n, &x)?;
                let trivial = matches!(
                    s.node(),
                    Node::Compound(
                        Compound::EmptySet | Compound::UniversalSet | Compound::Reals,
                        _
                    )
                );
                if !trivial {
                    return Err(Error::NotImplemented(
                        "as_set is not implemented for relationals with periodic solutions".into(),
                    ));
                }
                reps.insert(n.clone(), self.set_as_relational(&s, &x)?);
            }
        }
        if !reps.is_empty() {
            let new = crate::subs::xreplace(std::slice::from_ref(b), &reps)?.remove(0);
            let same = match (new.node(), b.node()) {
                (Node::Compound(k1, _), Node::Compound(k2, _)) => k1 == k2,
                _ => false,
            };
            return if same {
                self.eval_as_set(&new, &x)
            } else {
                self.as_set(&new)
            };
        }
        self.eval_as_set(b, &x)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AsSetContextInternal {
    /// `periodicity(r, x) not in (0, None)`.
    fn relational_is_periodic(&self, r: &Expr, x: &Expr) -> bool;
    /// `b._eval_as_set()`.
    fn eval_as_set(&self, b: &Expr, x: &Expr) -> Result<Expr>;
    /// `solve_univariate_inequality(expr, var, relational=False)` over the
    /// reals.
    fn solve_univariate_inequality(&self, expr: &Expr, var: &Expr) -> Result<Expr>;
}

impl AsSetContextInternal for crate::Context {
    fn relational_is_periodic(&self, r: &Expr, x: &Expr) -> bool {
        match self.periodicity(r, x, false) {
            Ok(Some(p)) => !p.is_zero(),
            Ok(None) => false,
            Err(_) => has_periodic(r, x),
        }
    }
    fn eval_as_set(&self, b: &Expr, x: &Expr) -> Result<Expr> {
        let lattice = match b.node() {
            Node::Compound(k, _) => Some(*k),
            Node::Opaque(class, _) => class.def().lattice_kind(),
            _ => None,
        };
        if let Some(kind @ (Compound::And | Compound::Or)) = lattice {
            let sets = b
                .args()
                .iter()
                .map(|t| self.as_set(t))
                .collect::<Result<Vec<_>>>()?;
            return if kind == Compound::And {
                self.set_intersection(sets, true)
            } else {
                self.set_union(sets, true)
            };
        }
        match b.node() {
            Node::Compound(k, a) if k.is_relational() => {
                let _ = a;
                // Relational._eval_as_set: unsolvable gives a ConditionSet.
                match self.solve_univariate_inequality(b, x) {
                    Err(Error::NotImplemented(_)) => self.condition_set(x, b, &self.reals()),
                    r => r,
                }
            }
            Node::Compound(Compound::Not, a) => {
                let s = self.as_set(&a[0])?;
                self.set_complement(&self.reals(), &s, true)
            }
            // ITE._eval_as_set
            Node::Compound(Compound::ITE, _) => self.as_set(&self.to_nnf(b)?),
            _ => Err(Error::Unsupported(format!(
                "as_set of {}",
                crate::order::class_name(b)
            ))),
        }
    }
    fn solve_univariate_inequality(&self, expr: &Expr, var: &Expr) -> Result<Expr> {
        crate::install();
        self.solve_univariate_inequality_full(expr, var, false, &self.reals(), false)
    }
}
