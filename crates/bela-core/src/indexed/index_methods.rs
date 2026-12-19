//! Neutral indexed-analysis results and provider for code printers/frontends.
//!
//! Tensor owns free-index conformance and nested contraction analysis. Keeping
//! the contract here avoids a printing -> tensor -> printing dependency cycle.
use std::sync::OnceLock;

use crate::{Expr, Result};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Key {
    None,
    Indices(Vec<Expr>),
    Expr(Expr),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Terms(Vec<Expr>),
    Nested(Vec<Structure>),
    Single(Expr),
}
pub type Structure = Vec<(Key, Value)>;

/// Host set ordering remains a fallible, operation-local callback.
pub trait IndexAnalysis: Send + Sync + 'static {
    fn get_indices(&self, e: &Expr) -> Result<Vec<Expr>>;
    fn contraction_with_order(
        &self,
        e: &Expr,
        set_order: &mut dyn FnMut(Vec<Expr>) -> Result<Vec<Expr>>,
    ) -> Result<Structure>;
}

static ANALYSIS: OnceLock<&'static dyn IndexAnalysis> = OnceLock::new();

pub fn register(analysis: &'static dyn IndexAnalysis) {
    let _ = ANALYSIS.set(analysis);
}

fn analysis() -> Result<&'static dyn IndexAnalysis> {
    ANALYSIS.get().copied().ok_or_else(|| {
        crate::ext::required::missing(
            "bela-tensor",
            "indexed analysis: the tensor subsystem is not installed",
        )
    })
}

pub fn get_indices(e: &Expr) -> Result<Vec<Expr>> {
    analysis()?.get_indices(e)
}

pub fn get_contraction_structure(e: &Expr) -> Result<Structure> {
    contraction_with_order(e, &mut |v| Ok(v))
}

pub fn contraction_with_order(
    e: &Expr,
    set_order: &mut dyn FnMut(Vec<Expr>) -> Result<Vec<Expr>>,
) -> Result<Structure> {
    analysis()?.contraction_with_order(e, set_order)
}

/// Stable duplicate partition, shared data support rather than tensor analysis.
pub fn remove_repeated(indices: impl IntoIterator<Item = Expr>) -> (Vec<Expr>, Vec<Expr>) {
    let mut counts: Vec<(Expr, usize)> = vec![];
    for i in indices {
        if let Some((_, n)) = counts.iter_mut().find(|(x, _)| x == &i) {
            *n += 1;
        } else {
            counts.push((i, 1));
        }
    }
    let (u, r): (Vec<_>, Vec<_>) = counts.into_iter().partition(|(_, n)| *n == 1);
    (
        u.into_iter().map(|(i, _)| i).collect(),
        r.into_iter().map(|(i, _)| i).collect(),
    )
}
