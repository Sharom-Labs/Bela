//! The naming helpers of `sympy.core.symbol`: `uniquely_named_symbol`'s
//! default name increment and the names it avoids, and `disambiguate`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

use crate::error::Result;
use crate::expr::{Expr, Node};
use crate::hash::ExprMap;
use crate::traverse::post_order;
use crate::{Context, assume::Fact};

/// `numbered_string_incr(s)`: `s` with its trailing number incremented,
/// or `0` appended when it has none (`x` -> `x0`, `x9` -> `x10`).
pub fn numbered_string_incr(s: &str) -> String {
    let digits = s.chars().rev().take_while(char::is_ascii_digit).count();
    let (head, tail) = s.split_at(s.len() - digits);
    match tail.parse::<num_bigint::BigInt>() {
        Ok(n) => format!("{head}{}", n + 1),
        Err(_) => format!("{head}0"),
    }
}

/// The names `uniquely_named_symbol` avoids: of the symbols and the
/// undefined functions of `exprs`.
pub fn symbol_names(exprs: &[Expr]) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for n in post_order(exprs) {
        let name = match n.node() {
            Node::Symbol(s) => s.name(),
            Node::Apply(h, _) if h.is_undefined() => h.name(),
            _ => continue,
        };
        if !names.iter().any(|m| m == name) {
            names.push(name.to_string());
        }
    }
    names
}

/// How a symbol prints (`str`): a Dummy with a leading underscore.
fn printed_name(s: &Expr) -> String {
    match s.node() {
        Node::Symbol(sym) if sym.dummy_index().is_some() => format!("_{}", sym.name()),
        Node::Symbol(sym) => sym.name().to_string(),
        _ => s.to_string(),
    }
}

fn assumptions_of(s: &Expr) -> Vec<(Fact, bool)> {
    match s.node() {
        Node::Symbol(sym) => sym.assumptions().to_vec(),
        _ => vec![],
    }
}

impl Context {
    /// `disambiguate(*exprs)`: the expressions (as a `Tuple`) with the
    /// symbols that print the same replaced by numbered `Symbol`s (`x`,
    /// `x_1`, ...) and every Dummy by a Symbol, keeping assumptions.
    pub fn disambiguate(&self, exprs: &[Expr]) -> Result<Expr> {
        let tuple = self.tuple(exprs)?;
        let mut syms: Vec<Expr> = self.free_symbols(&tuple).into_iter().collect();
        // `ordered(syms, keys=sorted assumptions0 items)`
        let mut keys = crate::order::SortKeys;
        syms.sort_by_cached_key(|s| {
            let mut facts: Vec<(&'static str, bool)> = assumptions_of(s)
                .iter()
                .map(|(f, v)| (f.name(), *v))
                .collect();
            facts.sort();
            (facts, keys.key(s))
        });
        let mut mapping: Vec<(String, Vec<Expr>)> = vec![];
        for s in syms {
            let k = printed_name(&s).trim_start_matches('_').to_string();
            match mapping.iter_mut().find(|(m, _)| *m == k) {
                Some((_, v)) => v.push(s),
                None => mapping.push((k, vec![s])),
            }
        }
        let mut reps: ExprMap<Expr> = ExprMap::default();
        for (k, group) in &mapping {
            // The first doesn't get subscripted, but is made a Symbol.
            let mapk0 = self.symbol_with(k, &assumptions_of(&group[0]))?;
            if group[0] != mapk0 {
                reps.insert(group[0].clone(), mapk0);
            }
            let mut skip = 0;
            for (i, ki) in group.iter().enumerate().skip(1) {
                let name = loop {
                    let name = format!("{k}_{}", i + skip);
                    if !mapping.iter().any(|(m, _)| *m == name) {
                        break name;
                    }
                    skip += 1;
                };
                reps.insert(ki.clone(), self.symbol_with(&name, &assumptions_of(ki))?);
            }
        }
        Ok(self.xreplace_one(&tuple, &reps))
    }
}

#[cfg(test)]
#[path = "symbol_names/tests.rs"]
mod tests;
