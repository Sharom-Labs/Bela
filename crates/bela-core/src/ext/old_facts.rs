//! Specialist old-style function facts supplied by the assumptions owner.
//!
//! The caller selects the factorial/gamma family after the existing elementary
//! and subject-specific handlers. Ordinary scalar queries never consult this
//! registry. A missing provider is a configuration error; only a registered
//! provider may answer no specialist handler or an unknown result.

use std::sync::OnceLock;

use crate::assume::Fact;
use crate::{Context, Expr, Func};

/// None: no handler; Some(None): a handler with an unknown result.
pub type SpecialistFact = fn(&Context, Func, &[Expr], Fact) -> Option<Option<bool>>;

static SPECIALIST: OnceLock<SpecialistFact> = OnceLock::new();

/// Register the specialist fact implementation (first registration wins).
pub fn register_specialist_fact(fact: SpecialistFact) {
    let _ = SPECIALIST.set(fact);
}

pub fn specialist_fact(c: &Context, func: Func, args: &[Expr], fact: Fact) -> Option<Option<bool>> {
    SPECIALIST.get().map_or_else(
        || super::required::unavailable("bela-assumptions", "specialist old facts"),
        |handler| handler(c, func, args, fact),
    )
}
