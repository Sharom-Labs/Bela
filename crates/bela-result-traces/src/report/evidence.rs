//! Optional evidence about a report, produced independently of its steps.

use std::time::{Duration, Instant};

use bela_core::Expr;
pub use bela_evidence::Evidence as Level;
use bela_result_checkers::{CompletenessCertificate, Point, PointPredicate, Verdict};

/// A result checker proves only its declared claim. In particular,
/// factor reconstruction does not establish irreducibility.
#[derive(Clone, Copy, Debug)]
pub enum Claim {
    Simplification,
    FactorReconstruction,
}

#[derive(Clone, Debug)]
pub enum Detail {
    None,
    Samples {
        seed: u64,
        predicate: PointPredicate,
        points: Vec<Point>,
    },
    Counterexample(Point),
}

#[derive(Clone, Debug)]
pub enum Certificate {
    Completeness(CompletenessCertificate),
    AnalyticRemainder {
        radius: String,
        exponent: usize,
        bound: String,
    },
}

#[derive(Clone, Debug)]
pub struct Evidence {
    pub level: Level,
    pub scope: &'static str,
    pub method: &'static str,
    pub conditions: Box<[Expr]>,
    /// `None` means unknown; correctness alone does not prove completeness.
    pub is_complete: Option<bool>,
    pub detail: Detail,
    pub certificate: Option<Certificate>,
    pub elapsed: Duration,
}

/// A cheap guard for steps that carry no proof of their own: the bounded,
/// certified point checks of the simplification checker found a
/// counterexample. An inconclusive or unsupported check is not a
/// refutation, and passing this guard is not evidence of equality.
pub fn refutes_simplification(input: &Expr, result: &Expr) -> bool {
    matches!(
        bela_result_checkers::check_simplify(input, result),
        Verdict::Refuted { .. }
    )
}

impl Evidence {
    /// Check the reported expression, not the producer's recipe or a
    /// recomputed candidate. No check is done on the ordinary path.
    pub fn check(claim: Claim, input: &Expr, result: &Expr) -> Self {
        let start = Instant::now();
        let (scope, verdict) = match claim {
            Claim::Simplification => (
                "equivalence of input and result",
                if bela_result_checkers::check_exact_simplify(input, result) {
                    Verdict::ProvenByExactCheck {
                        method: "exact-trigonometric-normal-form",
                    }
                } else {
                    bela_result_checkers::check_simplify(input, result)
                },
            ),
            Claim::FactorReconstruction => (
                "factor reconstruction, not irreducibility",
                bela_result_checkers::check_factor(input, result),
            ),
        };
        Self::from_verdict(scope, verdict, start.elapsed())
    }

    /// A checker cannot cover this coefficient field or result type.
    pub fn unsupported(scope: &'static str, reason: &'static str) -> Self {
        Self {
            level: Level::Unsupported,
            scope,
            method: reason,
            conditions: Box::new([]),
            is_complete: None,
            detail: Detail::None,
            certificate: None,
            elapsed: Duration::ZERO,
        }
    }

    fn from_verdict(scope: &'static str, verdict: Verdict, elapsed: Duration) -> Self {
        let mut detail = Detail::None;
        let mut certificate = None;
        let mut is_complete = None;
        let (level, method) = match verdict {
            Verdict::ProvenByExactCheck { method } => (Level::Proved, method),
            Verdict::Complete {
                method,
                certificate: proof,
            } => {
                certificate = Some(Certificate::Completeness(proof));
                is_complete = Some(true);
                (Level::Proved, method)
            }
            Verdict::AnalyticRemainder {
                method,
                radius,
                exponent,
                bound,
            } => {
                certificate = Some(Certificate::AnalyticRemainder {
                    radius,
                    exponent,
                    bound,
                });
                (Level::Proved, method)
            }
            Verdict::CertifiedAtPoints {
                seed,
                predicate,
                points,
            } => {
                detail = Detail::Samples {
                    seed,
                    predicate,
                    points,
                };
                (Level::Inconclusive, "bounded point checks")
            }
            Verdict::Refuted {
                obligation,
                counterexample,
            } => {
                detail = Detail::Counterexample(counterexample);
                (Level::Failed, obligation)
            }
            Verdict::Unknown { reason } => (Level::Inconclusive, reason),
        };
        Self {
            level,
            scope,
            method,
            conditions: Box::new([]),
            is_complete,
            detail,
            certificate,
            elapsed,
        }
    }
}

#[cfg(test)]
mod tests;
