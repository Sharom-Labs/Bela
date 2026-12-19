//! Cold resolution of an existing descriptor for transitional cross-owner readers.
use crate::{Args, Ctx, Op, Result, Value};

/// No interior mutable field: legacy const `.kernel` readers stay const-safe.
pub struct RegisteredOp {
    resolve: fn() -> &'static Op,
    pub kernel: crate::op::Kernel,
}
impl RegisteredOp {
    pub const fn new(resolve: fn() -> &'static Op, kernel: crate::op::Kernel) -> Self {
        Self { resolve, kernel }
    }

    pub fn run_kernel(&self, c: &Ctx<'_>, a: &Args) -> Result<Value> {
        ((self.resolve)().kernel)(c, a)
    }
}
impl std::ops::Deref for RegisteredOp {
    type Target = Op;

    fn deref(&self) -> &Op {
        (self.resolve)()
    }
}
