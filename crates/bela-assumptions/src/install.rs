//! Registration of the new-style assumptions with the kernel's extension
//! points: the queries kernel code makes (`ext::ask`) and the lifecycle of
//! the fact memos.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::{Context, Expr};

/// Register the assumptions' hooks (idempotent and cheap: the bindings call
/// it at start-up, and the assumptions call it before filling a memo).
pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::install_old_facts();
        crate::ext::ask::register(&Queries);
        crate::ext::lifecycle::register(&Lifecycle);
        bela_vector_core::frames::enable_pose_memo();
    });
}

/// `ask` and `is_eq` under assumptions, for kernel code.
struct Queries;

impl crate::ext::ask::Ask for Queries {
    fn ask(
        &self,
        c: &Context,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>> {
        c.ask_in(proposition, assumptions, context, global)
    }

    fn is_eq(
        &self,
        c: &Context,
        lhs: &Expr,
        rhs: &Expr,
        assumptions: Option<&Expr>,
        global: &[Expr],
    ) -> Result<Option<bool>> {
        c.is_eq_assuming(lhs, rhs, assumptions, global)
    }
}

/// The per-thread fact and spatial memos, emptied with the kernel's.
struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    fn clear_thread_memos(&self) {
        super::facts::clear_public_formulas();
        super::memo::clear();
        bela_vector_core::frames::clear_pose_memo();
    }
}
