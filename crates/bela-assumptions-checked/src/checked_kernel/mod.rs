//! Stage-1 replacement kernel, never a second supported evaluator.
//!
//! Typed facts, captured contexts and independent propositional certificate
//! replay, plus a bounded shadow-only producer: no production dispatch or
//! public APIs. Only the test shadow driver calls legacy references.
//! Facts are premises relative to the captured context, not assertions that the
//! checker independently proved them about a concrete expression. Constant-fact
//! extraction / front-end policy admission belong to the later shadow stage.
//! A Boolean base model prevents explosion within this bounded theory; it is
//! NOT a realizable mathematical counterexample or a proof of a negative query.
//! The small versioned rule/step enums and local indices can later map to Lean.

pub(crate) mod context;
pub(crate) mod facts;
pub(crate) mod language;
pub(crate) mod proof;
pub(crate) mod search;
#[cfg(test)]
mod shadow;

use std::sync::atomic::{AtomicU64, Ordering};

fn fresh_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut current = NEXT.load(Ordering::Relaxed);
    loop {
        let next = current
            .checked_add(1)
            .expect("assumptions prototype identity space exhausted");
        match NEXT.compare_exchange_weak(current, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return current,
            Err(actual) => current = actual,
        }
    }
}

#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod tests;
