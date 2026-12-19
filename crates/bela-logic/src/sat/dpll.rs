//! The integer half of `sympy/logic/algorithms/dpll.py`: the recursive
//! DPLL search and its helpers on clauses of integer literals.
//!
//! A clause is a Python `set` of ints, held as its elements in Python's
//! iteration order; a model is a `dict`, held in insertion order.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;

use bela_core::{
    Integer, Number,
    python_hash::{numeric_hash, py_set_order_by},
};

fn set_order(values: impl IntoIterator<Item = Integer>) -> Vec<Integer> {
    py_set_order_by(values, |v| numeric_hash(&Number::Integer(v.clone())))
}

/// A clause: a set of literals in Python's iteration order.
pub type Clause = Vec<Integer>;

/// A partial model `{variable: value}`, in insertion order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model(pub Vec<(Integer, bool)>);

impl Model {
    pub fn get(&self, var: &Integer) -> Option<bool> {
        self.0.iter().find(|(k, _)| k == var).map(|(_, v)| *v)
    }

    pub fn contains(&self, var: &Integer) -> bool {
        self.0.iter().any(|(k, _)| k == var)
    }

    /// `model.update({var: value})`.
    pub fn set(&mut self, var: Integer, value: bool) {
        match self.0.iter_mut().find(|(k, _)| *k == var) {
            Some(entry) => entry.1 = value,
            None => self.0.push((var, value)),
        }
    }
}

/// `clause - {lit}`, as CPython builds it: a copy with `lit` discarded
/// for a big clause, else a new set of the remaining elements.
fn without(clause: &[Integer], lit: &Integer) -> Clause {
    let rest = clause.iter().filter(|l| *l != lit).cloned();
    if clause.len() >> 2 > 1 {
        rest.collect()
    } else {
        set_order(rest)
    }
}

/// `unit_propagate_int_repr(clauses, s)`.
pub fn unit_propagate_int_repr(clauses: &[Clause], s: &Integer) -> Vec<Clause> {
    let negated = s.neg();
    clauses
        .iter()
        .filter(|c| !c.contains(s))
        .map(|c| without(c, &negated))
        .collect()
}

/// `find_pure_symbol_int_repr(symbols, unknown_clauses)`, with `symbols`
/// in its iteration order (`symbols_is_set` when it is a `set`, not a list).
pub fn find_pure_symbol_int_repr(
    symbols: &[Integer],
    clauses: &[Clause],
    symbols_is_set: bool,
) -> Option<(Integer, bool)> {
    let all = set_order(clauses.iter().flatten().cloned());
    // `all_symbols.intersection(other)` walks `other`, or the smaller
    // operand when `other` is a set.
    let meet = |other: &[Integer], is_set: bool| -> Vec<Integer> {
        if is_set && other.len() > all.len() {
            set_order(all.iter().filter(|x| other.contains(x)).cloned())
        } else {
            set_order(other.iter().filter(|x| all.contains(x)).cloned())
        }
    };
    let found_pos = meet(symbols, symbols_is_set);
    let negs: Vec<Integer> = symbols.iter().map(Integer::neg).collect();
    let found_neg = meet(&negs, false);
    for p in found_pos.iter() {
        if !found_neg.contains(&p.neg()) {
            return Some((p.clone(), true));
        }
    }
    for p in found_neg.iter() {
        if !found_pos.contains(&p.neg()) {
            return Some((p.neg(), false));
        }
    }
    None
}

/// `find_unit_clause_int_repr(clauses, model)`.
pub fn find_unit_clause_int_repr(clauses: &[Clause], model: &Model) -> Option<(Integer, bool)> {
    for clause in clauses {
        let unbound: Vec<Integer> = clause
            .iter()
            .filter(|l| !(model.contains(l) || model.contains(&l.neg())))
            .cloned()
            .collect();
        if let [p] = unbound.as_slice() {
            return Some(if p.is_negative() {
                (p.neg(), false)
            } else {
                (p.clone(), true)
            });
        }
    }
    None
}

/// `pl_true_int_repr(clause, model)`: `Some(true)`, `Some(false)` or
/// `None` (unknown).
pub fn pl_true_int_repr(clause: &[Integer], model: &Model) -> Option<bool> {
    let mut result = Some(false);
    for lit in clause {
        let p = if lit.is_negative() {
            model.get(&lit.neg()).map(|v| !v)
        } else {
            model.get(lit)
        };
        match p {
            Some(true) => return Some(true),
            None => result = None,
            Some(false) => {}
        }
    }
    result
}

/// The symbols left to branch on: a Python set of `1..=n`, which pops its
/// smallest element.
pub type Symbols = BTreeSet<Integer>;

/// `dpll_int_repr(clauses, symbols, model)`: a model, or `None` when the
/// clauses are unsatisfiable.
pub fn dpll_int_repr(
    mut clauses: Vec<Clause>,
    mut symbols: Symbols,
    mut model: Model,
) -> Option<Model> {
    while let Some((p, value)) = find_unit_clause_int_repr(&clauses, &model) {
        model.set(p.clone(), value);
        symbols.remove(&p);
        let p = if value { p } else { p.neg() };
        clauses = unit_propagate_int_repr(&clauses, &p);
    }
    loop {
        let syms: Vec<Integer> = symbols.iter().cloned().collect();
        let Some((p, value)) = find_pure_symbol_int_repr(&syms, &clauses, true) else {
            break;
        };
        model.set(p.clone(), value);
        symbols.remove(&p);
        let p = if value { p } else { p.neg() };
        clauses = unit_propagate_int_repr(&clauses, &p);
    }
    let mut unknown = Vec::new();
    for c in clauses {
        match pl_true_int_repr(&c, &model) {
            Some(false) => return None,
            Some(true) => {}
            None => unknown.push(c),
        }
    }
    if unknown.is_empty() {
        return Some(model);
    }
    // An empty `symbols.pop()` raises KeyError in SymPy; it cannot happen
    // with unknown clauses left, as each mentions an unset symbol.
    let p = symbols.pop_first()?;
    let mut model_copy = model.clone();
    model.set(p.clone(), true);
    model_copy.set(p.clone(), false);
    let symbols_copy = symbols.clone();
    dpll_int_repr(unit_propagate_int_repr(&unknown, &p), symbols, model).or_else(|| {
        dpll_int_repr(
            unit_propagate_int_repr(&unknown, &p.neg()),
            symbols_copy,
            model_copy,
        )
    })
}

#[cfg(test)]
#[path = "dpll/tests.rs"]
mod tests;
