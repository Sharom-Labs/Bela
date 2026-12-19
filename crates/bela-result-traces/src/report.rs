//! Engine-owned records for native operation reports. These records describe
//! what the producer did; the optional evidence is supplied by a checker.

use std::time::{Duration, Instant};

use bela_core::Expr;

use crate::Condition;

pub mod evidence;
mod replay;
pub mod traversal;

/// A single local substitution in the expression immediately before this
/// rewrite. The empty position denotes the root. Only the subtrees at the
/// position are stored, not a snapshot of their context.
#[derive(Debug)]
pub struct Rewrite {
    pub rule: &'static str,
    pub position: Box<[usize]>,
    pub bindings: Box<[(&'static str, Expr)]>,
    pub before: Expr,
    pub after: Expr,
    pub conditions: Box<[Condition]>,
}

/// Rejected candidates cannot retain their expression tree, rewrites or
/// evidence. Their diagnostic size is independent of the retained result.
#[derive(Debug)]
pub enum Decision<E> {
    Accepted {
        after: Expr,
        size_after: usize,
        rewrites: Box<[Rewrite]>,
        evidence: Option<E>,
    },
    Rejected {
        size_after: usize,
    },
}

#[derive(Debug)]
pub struct Step<E> {
    pub method: &'static str,
    pub rule: &'static str,
    pub before: Expr,
    pub size_before: usize,
    pub elapsed: Duration,
    pub conditions: Box<[Condition]>,
    pub decision: Decision<E>,
}

impl<E> Step<E> {
    pub fn after(&self) -> Option<&Expr> {
        match &self.decision {
            Decision::Accepted { after, .. } => Some(after),
            Decision::Rejected { .. } => None,
        }
    }

    pub fn size_after(&self) -> usize {
        match self.decision {
            Decision::Accepted { size_after, .. } | Decision::Rejected { size_after } => size_after,
        }
    }

    pub fn rewrites(&self) -> &[Rewrite] {
        match &self.decision {
            Decision::Accepted { rewrites, .. } => rewrites,
            Decision::Rejected { .. } => &[],
        }
    }

    pub fn evidence(&self) -> Option<&E> {
        match &self.decision {
            Decision::Accepted { evidence, .. } => evidence.as_ref(),
            Decision::Rejected { .. } => None,
        }
    }
}

/// Owns a stable, indexable step sequence without constructing any adapter
/// objects. An adapter publishes each step on demand.
#[derive(Debug)]
pub struct Report<E> {
    pub result: Expr,
    pub steps: Box<[Step<E>]>,
    pub elapsed: Duration,
    pub evidence: Option<E>,
    /// Deterministic replay count when the producer supports a work budget.
    pub work_done: Option<u64>,
}

/// Constructed only for the report entry point. There is no global or
/// thread-local recorder for plain calls to read or reset.
pub struct Recorder<E> {
    start: Instant,
    current: Expr,
    size: usize,
    steps: Vec<Step<E>>,
}

impl<E> Recorder<E> {
    pub fn new(original: Expr, size: usize) -> Self {
        Self {
            start: Instant::now(),
            current: original,
            size,
            steps: Vec::new(),
        }
    }

    pub fn record(
        &mut self,
        method: &'static str,
        rule: &'static str,
        elapsed: Duration,
        conditions: Box<[Condition]>,
        decision: Decision<E>,
    ) {
        let before = self.current.clone();
        let size_before = self.size;
        if let Decision::Accepted {
            after, size_after, ..
        } = &decision
        {
            self.current = after.clone();
            self.size = *size_after;
        }
        self.steps.push(Step {
            method,
            rule,
            before,
            size_before,
            elapsed,
            conditions,
            decision,
        });
    }

    pub fn finish(self, evidence: Option<E>) -> Report<E> {
        Report {
            result: self.current,
            steps: self.steps.into_boxed_slice(),
            elapsed: self.start.elapsed(),
            evidence,
            work_done: None,
        }
    }
}

#[cfg(test)]
mod tests;
