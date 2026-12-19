//! Transitional descriptor references for callers owned by other prep units.
//! Resolves through the existing immutable table; no copied operation or engine.
use crate::Op;
use std::ops::Deref;
use std::sync::OnceLock;

pub struct OperationRef {
    name: &'static str,
    resolved: OnceLock<&'static Op>,
}
impl OperationRef {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            resolved: OnceLock::new(),
        }
    }
}
impl Deref for OperationRef {
    type Target = Op;
    fn deref(&self) -> &Op {
        self.resolved.get_or_init(|| {
            crate::ops::find(self.name).expect("owner operation is in the composed native table")
        })
    }
}
