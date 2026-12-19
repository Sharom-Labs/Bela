//! `IndexedIntegral._indexed_process_limits`: integration variables that
//! are `Indexed` objects, replaced by dummies.
//!
//! Ported from SymPy 1.14 (`sympy/sandbox/indexed_integrals.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Compound, Expr, Node};
use bela_core::indexed::{Kind, kind};

/// The replacements `(indexed, dummy)` in the order made, and the limits.
pub type IndexedLimits = (Vec<(Expr, Expr)>, Vec<Expr>);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait IndexedContext {
    /// `IndexedIntegral._indexed_process_limits(limits)`: each `Indexed`
    /// variable (alone or first in a `Tuple`) replaced by a `Dummy` named
    /// `str(v)`, one per distinct variable; other limits kept as given.
    /// As in SymPy, a repeated variable takes the dummy made last.
    fn indexed_integral_limits(&self, limits: &[Expr]) -> Result<IndexedLimits>;
}

impl IndexedContext for crate::Context {
    fn indexed_integral_limits(&self, limits: &[Expr]) -> Result<IndexedLimits> {
        let mut repl: Vec<(Expr, Expr)> = vec![];
        let mut newlimits = vec![];
        let mut r: Option<Expr> = None;
        for i in limits {
            let (v, vrest) = match i.node() {
                Node::Compound(Compound::Tuple, a) if !a.is_empty() => (&a[0], &a[1..]),
                _ => (i, &[][..]),
            };
            if kind(v) == Some(Kind::Indexed) {
                if !repl.iter().any(|(k, _)| k == v) {
                    let name = crate::display::to_str(v);
                    let d = self.dummy(Some(&name), &[], None)?;
                    repl.push((v.clone(), d.clone()));
                    r = Some(d);
                }
                let mut l = vec![r.clone().expect("a dummy was made for this variable")];
                l.extend(vrest.iter().cloned());
                newlimits.push(self.tuple(&l)?);
            } else {
                newlimits.push(i.clone());
            }
        }
        Ok((repl, newlimits))
    }
}
