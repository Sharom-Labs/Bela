//! Read-only precompiled old-fact tables shared with the rule compiler.
//!
//! Construction and deduction use these tables directly; the compiler and its
//! string-keyed FactRules representation belong to the assumptions subsystem.

pub use super::rules::{BETA_RULES, BETA_TRIGGERS, IMPLICATIONS, PREREQ};
