//! The behaviour of the vector classes that kernel operations need, as
//! registered by the vector owner. A vector
//! node exists only after the subsystem's constructors ran, which register
//! it.

use std::sync::OnceLock;

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node};
use crate::vector_class::is_vector;

/// What the kernel asks of the vector classes.
pub trait VectorRules: Send + Sync + 'static {
    /// `func(*args)` of the node `old` of class `k`.
    fn rebuild(&self, cx: &Context, old: &Node, k: Compound, args: Vec<Expr>) -> Result<Expr>;

    /// `n.doit()` of the node `n` of class `k`, given its arguments after
    /// `doit`.
    fn doit_node(&self, cx: &Context, n: &Expr, k: Compound, args: Vec<Expr>) -> Result<Expr>;

    /// `_add_func(*[f(v) * k for k, v in components.items()])` of a vector
    /// or dyadic with components.
    fn map_components(
        &self,
        cx: &Context,
        e: &Expr,
        f: &dyn Fn(&Expr) -> Result<Expr>,
    ) -> Result<Expr>;

    /// `Add(*args)` of a sum with a vector among its terms (the
    /// postprocessor of SymPy's `Vector`).
    fn post_add(&self, cx: &Context, sum: Expr) -> Expr;

    /// The derivative of a vector node in `s`, if it has one of its own.
    fn derivative(&self, cx: &Context, e: &Expr, s: &Expr) -> Result<Option<Expr>>;

    /// `conjugate(e)` of a vector node, if it has one of its own.
    fn conjugate(&self, cx: &Context, e: &Expr) -> Option<Result<Expr>>;

    /// `str` of a sum or product of vectors or dyadics (`VectorAdd`,
    /// `DyadicAdd`, `VectorMul`, `DyadicMul`), with `print` the `str`
    /// printer of the parts.
    fn str_basis(&self, e: &Expr, k: Compound, print: &mut dyn FnMut(&Expr) -> String) -> String;

    // prep-classes: no rule means use the retained structural reader.
    fn ordered_terms(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }
    fn ordered_factors(&self, _e: &Expr) -> Option<Vec<Expr>> {
        None
    }
}

static RULES: OnceLock<&'static dyn VectorRules> = OnceLock::new();

/// Register the vector subsystem's rules (the first registration wins).
pub fn register(rules: &'static dyn VectorRules) {
    let _ = RULES.set(rules);
}

fn rules(what: &str) -> Result<&'static dyn VectorRules> {
    RULES
        .get()
        .copied()
        .ok_or_else(|| super::required::missing("bela-vector", what))
}

/// `func(*args)` of the vector node `old` of class `k`.
pub fn rebuild(cx: &Context, old: &Node, k: Compound, args: Vec<Expr>) -> Result<Expr> {
    if !k.is_vector() {
        return Err(Error::Type("not a native vector head".into()));
    }
    rules(k.name())?.rebuild(cx, old, k, args)
}

/// `n.doit()` of a vector node, given its arguments after `doit`.
pub fn doit_node(cx: &Context, n: &Expr, k: Compound, args: Vec<Expr>) -> Result<Expr> {
    if !k.is_vector() {
        return Err(Error::Type("not a native vector head".into()));
    }
    rules(k.name())?.doit_node(cx, n, k, args)
}

/// `_add_func(*[f(v) * k for k, v in components.items()])` of a vector or
/// dyadic with components (`crate::vector_class::has_components`).
pub fn map_components(cx: &Context, e: &Expr, f: &dyn Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
    if !crate::vector_class::has_components(e) {
        return Err(Error::Type("not a native component-bearing head".into()));
    }
    rules("map_components")?.map_components(cx, e, f)
}

/// `Add(*args)` with a vector among the terms of the sum, else `sum`
/// itself (the check is the kernel's, so plain sums never leave it).
#[inline]
pub fn post_add(cx: &Context, sum: Expr) -> Expr {
    if !matches!(sum.node(), Node::Add(a) if a.iter().any(is_vector)) {
        return sum;
    }
    match RULES.get() {
        Some(r) => r.post_add(cx, sum),
        None => {
            let _ = super::required::missing("bela-vector", "vector post-add evaluation");
            cx.nan()
        }
    }
}

/// The derivative of a vector node in `s`, if it has one of its own.
pub fn derivative(cx: &Context, e: &Expr, s: &Expr) -> Result<Option<Expr>> {
    if crate::vector_class::class(e).is_none() {
        return Ok(None);
    }
    rules("diff")?.derivative(cx, e, s)
}

/// `conjugate(e)` of a vector node, if it has one of its own.
pub fn conjugate(cx: &Context, e: &Expr) -> Option<Result<Expr>> {
    crate::vector_class::class(e)?;
    match rules("conjugate") {
        Ok(r) => r.conjugate(cx, e),
        Err(err) => Some(Err(err)),
    }
}

/// `str` of a sum or product of vectors or dyadics.
pub(crate) fn str_basis(e: &Expr, k: Compound, print: &mut dyn FnMut(&Expr) -> String) -> String {
    match RULES.get() {
        Some(r) => r.str_basis(e, k, print),
        None => {
            let _ = super::required::missing("bela-vector", "vector basis formatting");
            "UninstalledVector".into()
        }
    }
}

/// Selected built-in heads only; scalar Add/Mul never call an owner.
pub fn ordered_terms(e: &Expr) -> Option<Vec<Expr>> {
    if !matches!(
        e.node(),
        Node::Compound(Compound::VectorAdd | Compound::DyadicAdd, _)
    ) {
        return None;
    }
    rules("ordered vector terms")
        .ok()
        .and_then(|r| r.ordered_terms(e))
}
pub fn ordered_factors(e: &Expr) -> Option<Vec<Expr>> {
    if !matches!(
        e.node(),
        Node::Compound(Compound::VectorMul | Compound::DyadicMul, _)
    ) {
        return None;
    }
    rules("ordered vector factors")
        .ok()
        .and_then(|r| r.ordered_factors(e))
}

#[cfg(test)]
#[path = "native_vector/tests.rs"]
mod tests;
