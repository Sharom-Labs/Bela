//! Generic views of the composed operation registry; no operations live here.
//!
//! The table itself is assembled by the facade crate (`bela-native`), which
//! depends on every operation crate; the base crate reads it through the
//! link-time hook below, so `crate::ops::{TABLE, find, methods_of}` keep
//! working here. The isolated runtime test registry is genuinely empty.

use crate::op::Op;

/// Compatibility view of the operation slice through the existing link hook.
/// The facade's public OPS remains an ordinary, identically ordered slice.
#[derive(Clone, Copy)]
pub struct TableView;
pub static TABLE: TableView = TableView;
impl std::ops::Deref for TableView {
    type Target = [&'static Op];
    fn deref(&self) -> &'static Self::Target {
        crate::registry::REGISTRY.operations
    }
}
impl IntoIterator for TableView {
    type Item = &'static &'static Op;
    type IntoIter = std::slice::Iter<'static, &'static Op>;
    fn into_iter(self) -> Self::IntoIter {
        crate::registry::REGISTRY.operations.iter()
    }
}
impl IntoIterator for &TableView {
    type Item = &'static &'static Op;
    type IntoIter = std::slice::Iter<'static, &'static Op>;
    fn into_iter(self) -> Self::IntoIter {
        crate::registry::REGISTRY.operations.iter()
    }
}

/// The operation named `name` (`"limit"`, `"Expr.series"`) or with SymPy's
/// qualified name (`"sympy.series.limits.limit"`).
pub fn find(name: &str) -> Option<&'static Op> {
    TABLE
        .iter()
        .copied()
        .find(|op| op.name == name || op.sympy == name)
}

/// The methods of class `class` (`"Expr"`), in table order.
pub fn methods_of(class: &str) -> impl Iterator<Item = &'static Op> + '_ {
    TABLE
        .iter()
        .copied()
        .filter(move |op| op.receiver == Some(class))
}

/// This crate's isolated test build has no facade: it defines the hook from
/// generated, compile-time-asserted empty groups.
#[cfg(test)]
#[path = "../ops_tests.rs"]
mod table_for_tests;
