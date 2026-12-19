//! Stats-owned class table, facts, typed behavior and standalone display.

pub mod classes;
mod facts;
mod family;
mod rules;
pub use family::install;

pub use classes::StatsClass;
pub(crate) use facts::{class_facts, fact_handler};
pub use rules::{DomainForm, StatsRules, doit, domain_form, matrix_shape, rebuild, register};

use crate::expr::{Compound, Expr, Node};

/// The class of a stats node.
pub fn class_of(e: &Expr) -> Option<StatsClass> {
    match e.node() {
        Node::Compound(Compound::Ext(h), _) if h.family == crate::ext::families::STATS => {
            StatsClass::ALL.get(h.index as usize).copied()
        }
        _ => None,
    }
}

/// Whether `e` is a `RandomSymbol` (or of a subclass).
pub fn is_random_symbol(e: &Expr) -> bool {
    class_of(e).is_some_and(StatsClass::is_random_symbol)
}

/// The key of a random indexed symbol: the index of its `Indexed` symbol,
/// or the argument of its function symbol.
pub fn ris_key(rv: &Expr) -> Option<Expr> {
    let s = &rv.args()[0];
    if crate::indexed::kind(s) == Some(crate::indexed::Kind::Indexed) {
        return s.args().get(1).cloned();
    }
    match s.node() {
        Node::Apply(_, a) => a.first().cloned(),
        _ => None,
    }
}
