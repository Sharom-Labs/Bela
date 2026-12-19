//! Engine-owned mutable storage behind a binding's array view.
//! `Cell` is an opaque retained runtime cell, never interpreted by mathematics.
use super::{Array, Storage};
use std::collections::BTreeMap;
use bela_core::{Context, Expr};

#[derive(Clone, Debug)]
pub struct StorageRecord<Cell> {
    pub order: Vec<usize>,
    pub a: Array,
    pub valueless: bool,
    pub raw: BTreeMap<usize, Cell>,
}
impl<Cell> StorageRecord<Cell> {
    /// Commit a selection after the caller has evaluated every input/callback.
    /// Return displaced runtime cells so they can be released without keeping
    /// a borrow of this record (a finalizer can reenter the engine).
    pub fn assign(
        &mut self,
        ctx: &Context,
        ids: Vec<usize>,
        values: Vec<Expr>,
    ) -> (Vec<Cell>, Vec<Expr>) {
        let mut removed = Vec::new();
        let mut expressions = Vec::new();
        for (i, e) in ids.into_iter().zip(values) {
            if let Some(value) = self.raw.remove(&i) {
                removed.push(value);
            }
            if matches!(self.a.storage, Storage::Sparse(_)) {
                if e == ctx.integer(0) {
                    self.order.retain(|k| *k != i);
                } else if !self.order.contains(&i) {
                    self.order.push(i);
                }
            }
            match &mut self.a.storage {
                Storage::Dense(v) => expressions.push(std::mem::replace(&mut v[i], e)),
                Storage::Sparse(v) => {
                    let old = if e == ctx.integer(0) {
                        v.remove(&i)
                    } else {
                        v.insert(i, e)
                    };
                    if let Some(old) = old {
                        expressions.push(old);
                    }
                }
            }
        }
        (removed, expressions)
    }
}

#[cfg(test)]
#[path = "storage_record/tests.rs"]
mod tests;
