//! Registering the stats subsystem with the kernel: the behaviour of the
//! stats classes (`crate::metadata::StatsRules`) and the scoped
//! integration hints as per-thread state (`crate::ext::lifecycle`).
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::metadata::{DomainForm, StatsClass, StatsRules};

struct Rules;

impl StatsRules for Rules {
    fn rebuild(&self, cx: &Context, c: StatsClass, args: Vec<Expr>) -> Result<Expr> {
        cx.stats_new(c, args)
    }

    fn doit(&self, cx: &Context, c: StatsClass, n: &Expr, args: Vec<Expr>) -> Result<Expr> {
        cx.stats_node_doit(c, n, args)
    }

    fn matrix_shape(&self, cx: &Context, e: &Expr) -> Result<(Expr, Expr)> {
        cx.stats_matrix_shape(e)
    }

    fn domain_form(&self, d: &Expr) -> DomainForm {
        super::domain_form_of(d)
    }
}

struct Lifecycle;

impl crate::ext::lifecycle::Subsystem for Lifecycle {
    /// No integration hints in force (a parallel region started with
    /// them runs serially).
    fn state_at_default(&self) -> bool {
        !super::dist::has_kwargs()
    }
}

/// Register the stats subsystem (idempotent). Its constructors and the
/// setter of the integration hints call it; the bindings call it at start-up.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::metadata::install();
        crate::metadata::register(&Rules);
        crate::ext::lifecycle::register(&Lifecycle);
    });
}
