//! The terms SymPy's LaTeX and pretty printers show of a sequence.
#[allow(unused_imports)]
use crate::prelude::*;

use super::SeqTerms;
use crate::error::Result;
use crate::expr::{Compound, Expr, Node, Special};

/// An item of the printed form of a sequence.
pub enum SeqItem {
    /// `\ldots` (`…` or `...`).
    Dots,
    Term(Expr),
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SequencesPrintContext {
    /// The items of `_print_SeqFormula`: the first four terms and dots
    /// (the last four for a sequence unbounded below), or all of a short
    /// one; `None` for symbolic bounds.
    fn seq_print_items(&self, s: &Expr) -> Result<Option<Vec<SeqItem>>>;
}

impl SequencesPrintContext for crate::Context {
    fn seq_print_items(&self, s: &Expr) -> Result<Option<Vec<SeqItem>>> {
        let (start, stop) = (self.seq_start(s)?, self.seq_stop(s)?);
        if !self.free_symbols(&start).is_empty() || !self.free_symbols(&stop).is_empty() {
            return Ok(None);
        }
        let term = |pt: &Expr| self.seq_coeff(s, pt).map(SeqItem::Term);
        if matches!(start.node(), Node::Special(Special::NegativeInfinity)) {
            let mut items = vec![SeqItem::Dots];
            for d in [3, 2, 1, 0] {
                items.push(term(&self.sub_(&stop, &self.int(d)))?);
            }
            return Ok(Some(items));
        }
        let long = matches!(stop.node(), Node::Special(Special::Infinity))
            || self.rel_truth(&self.relational(
                Compound::StrictGreaterThan,
                &self.seq_length(s)?,
                &self.int(4),
            )?)?;
        if long {
            let mut items: Vec<SeqItem> = self
                .seq_slice(s, None, Some(4), None)?
                .into_iter()
                .map(SeqItem::Term)
                .collect();
            items.push(SeqItem::Dots);
            return Ok(Some(items));
        }
        let mut items = vec![];
        let mut terms = SeqTerms::iter(self, s)?;
        while let Some(t) = terms.next_term()? {
            items.push(SeqItem::Term(t));
        }
        Ok(Some(items))
    }
}
