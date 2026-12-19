//! `bool_map` of `sympy/logic/boolalg.py`: match the variables of two
//! Boolean functions by their simplified forms' fingerprints (`_finger`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeMap;

use crate::Result;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node};
use crate::order::{class_name, sort_key, sympy_args};

/// The result of `bool_map`'s `match`: `None`, `False`, or a mapping.
#[derive(Debug)]
pub enum BoolMatch {
    None,
    False,
    Map(Vec<(Expr, Expr)>),
}

/// A `_finger` key: four counts and the sorted `(i, j, k)` triples.
type Finger = ([usize; 4], Vec<(usize, usize, usize)>);

/// A symbol's counts while fingerprinting: the four counts and `(i, j)`
/// to how often it was seen.
type Tally = ([usize; 4], BTreeMap<(usize, usize), usize>);

fn is_symbol(e: &Expr) -> bool {
    matches!(e.node(), Node::Symbol(_))
}

fn not_arg(e: &Expr) -> Option<&Expr> {
    match e.node() {
        Node::Compound(Compound::Not, a) => Some(&a[0]),
        _ => None,
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolmapContext {
    /// `_finger(eq)`: the symbols of `eq` grouped by fingerprint, in
    /// first-seen order of the fingerprints over the sorted symbols.
    fn finger(&self, eq: &Expr) -> Result<Vec<(Finger, Vec<Expr>)>>;
    /// `bool_map(bool1, bool2)`: the simplified `bool1` and the match of
    /// the variables.
    fn bool_map(&self, b1: &Expr, b2: &Expr) -> Result<(Expr, BoolMatch)>;
}

impl BoolmapContext for crate::Context {
    fn finger(&self, eq: &Expr) -> Result<Vec<(Finger, Vec<Expr>)>> {
        let mut syms: Vec<Expr> = self.free_symbols(eq).into_iter().collect();
        syms.sort_by_cached_key(sort_key);
        let mut d: Vec<Tally> = vec![([0; 4], BTreeMap::new()); syms.len()];
        let slot = |s: &Expr| -> Result<usize> {
            syms.iter()
                .position(|x| x == s)
                .ok_or_else(|| Error::InvalidArgument(format!("KeyError: {s}")))
        };
        for a in sympy_args(eq) {
            if is_symbol(&a) {
                d[slot(&a)?].0[0] += 1;
            } else if let Some(s) = not_arg(&a) {
                d[slot(s)?].0[1] += 1;
            } else {
                let args = sympy_args(&a);
                let o = (
                    args.len(),
                    args.iter().filter(|x| not_arg(x).is_some()).count(),
                );
                for ai in &args {
                    if is_symbol(ai) {
                        let i = slot(ai)?;
                        d[i].0[2] += 1;
                        *d[i].1.entry(o).or_default() += 1;
                    } else if let Some(s) = not_arg(ai) {
                        d[slot(s)?].0[3] += 1;
                    } else {
                        return Err(Error::NotImplemented("unexpected level of nesting".into()));
                    }
                }
            }
        }
        // SymPy walks `ordered(d.items())`: by `_nodes` of `(symbol,
        // [c0, c1, c2, c3, {o: k, ...}])` first (8 + 4 per shape `o`),
        // then by the symbol.
        let mut items: Vec<(Expr, Tally)> = syms.into_iter().zip(d).collect();
        items.sort_by_key(|(_, (_, shapes))| shapes.len());
        let mut inv: Vec<(Finger, Vec<Expr>)> = vec![];
        for (s, (counts, triples)) in items {
            let key = (
                counts,
                triples.into_iter().map(|((i, j), k)| (i, j, k)).collect(),
            );
            match inv.iter_mut().find(|(k, _)| *k == key) {
                Some((_, v)) => v.push(s),
                None => inv.push((key, vec![s])),
            }
        }
        Ok(inv)
    }
    fn bool_map(&self, b1: &Expr, b2: &Expr) -> Result<(Expr, BoolMatch)> {
        let a = self.simplify_logic(b1, None, true, false, None)?;
        let b = self.simplify_logic(b2, None, true, false, None)?;
        let m = self.bool_match(&a, &b)?;
        Ok((a, m))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait BoolmapContextInternal {
    /// `bool_map`'s `match(function1, function2)` on simplified functions.
    fn bool_match(&self, f1: &Expr, f2: &Expr) -> Result<BoolMatch>;
}

impl BoolmapContextInternal for crate::Context {
    fn bool_match(&self, f1: &Expr, f2: &Expr) -> Result<BoolMatch> {
        if class_name(f1) != class_name(f2) || f1.args().len() != f2.args().len() {
            return Ok(BoolMatch::None);
        }
        if is_symbol(f1) {
            return Ok(BoolMatch::Map(vec![(f1.clone(), f2.clone())]));
        }
        let (g1, g2) = (self.finger(f1)?, self.finger(f2)?);
        if g1.len() != g2.len() {
            return Ok(BoolMatch::False);
        }
        let mut out: Vec<(Expr, Expr)> = vec![];
        for (k, v1) in &g1 {
            let Some((_, v2)) = g2.iter().find(|(k2, _)| k2 == k) else {
                return Ok(BoolMatch::False);
            };
            if v1.len() != v2.len() {
                return Ok(BoolMatch::False);
            }
            for (x, y) in v1.iter().zip(v2) {
                match out.iter_mut().find(|(m, _)| m == x) {
                    Some(entry) => entry.1 = y.clone(),
                    None => out.push((x.clone(), y.clone())),
                }
            }
        }
        Ok(BoolMatch::Map(out))
    }
}
