//! End-to-end claims checked independently of the producer.
use bela_core::{Expr, Func, Node, Number, Special};

mod algebraic;
mod families;

mod gcd;
pub use families::*;

pub use gcd::check_gcd;
mod homogeneous;
mod local;
mod matrix;
pub use homogeneous::{closed_residual_nonzero, homogeneous_residual_nonzero};
mod point_checks;
pub use local::{check_definite_integral, check_diff, check_limit, check_series};
pub use matrix::{MatrixClaim, check_det, check_inverse, check_matrix_claim};
pub use point_checks::{has_positive_witness, refutes_constancy, refutes_zero_identity};
mod poly_cert;
mod polynomial;
pub use poly_cert::{
    FactorClaim, Factorization, check_cofactors, check_factorization, check_resultant,
};
pub use polynomial::{POLYNOMIAL_ADMISSION_BITS, PolynomialAdmission, polynomial_bounds};
mod solutions;

pub use solutions::{
    Condition, InitialCondition, SolvingDomain, check_dsolve, check_root_multiplicities,
    check_scalar_solveset, check_solve, check_solve_set, solving_domain,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub substitutions: Vec<(Expr, Expr)>,
    pub left: Expr,
    pub right: Expr,
    /// `None` for exact values; otherwise the enclosure precision.
    pub bits: Option<u32>,
    /// Closed dyadic endpoint pairs, when the conclusion used enclosures.
    pub bounds: Option<[[Expr; 2]; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointPredicate {
    ExactEquality,
    TightEnclosureOverlap,
    /// Residual overlaps zero tightly; each non-exact side condition is decided.
    SolutionResidualAndConditions,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Complete {
        method: &'static str,
        certificate: CompletenessCertificate,
    },
    ProvenByExactCheck {
        method: &'static str,
    },
    AnalyticRemainder {
        method: &'static str,
        radius: String,
        exponent: usize,
        bound: String,
    },
    CertifiedAtPoints {
        seed: u64,
        predicate: PointPredicate,
        points: Vec<Point>,
    },
    Refuted {
        obligation: &'static str,
        counterexample: Point,
    },
    Unknown {
        reason: &'static str,
    },
}

/// Bounded exact witnesses. Replay regenerates these from the request and result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompletenessCertificate {
    PolynomialDegree {
        degree: usize,
        multiplicity: usize,
    },
    RealSturm {
        degree: usize,
        distinct_roots: usize,
        intervals: Vec<(String, String)>,
    },
    LinearRank {
        rank: usize,
        augmented_rank: usize,
        nullity: usize,
    },
    FiniteEnumeration {
        domain_size: usize,
        matches: usize,
    },
}

/// The factorization reconstructs the input. This does not prove irreducibility.
pub fn check_factor(input: &Expr, candidate: &Expr) -> Verdict {
    compare(input, candidate, false, None, "factor-reconstruction")
}

/// Check a simplification without trusting the producer or its rewrite list.
pub fn check_simplify(input: &Expr, candidate: &Expr) -> Verdict {
    compare(input, candidate, true, None, "simplification-equivalence")
}

/// Verification lane for explicit principal-branch challenges. A positive
/// sample result is limited to certified overlaps, never a global identity.
pub fn check_branch_equivalence(input: &Expr, claim: &Expr) -> Verdict {
    if !input.same_context(claim) {
        return Verdict::Unknown {
            reason: "unsupported mixed contexts",
        };
    }
    if check_exact_simplify(input, claim) {
        return Verdict::ProvenByExactCheck {
            method: "exact arithmetic and trigonometric normal form",
        };
    }
    if let Some(v) = point_checks::branch_challenge(input, claim) {
        return v;
    }
    if point_checks::inspect(&[input, claim]).is_ok_and(|f| !f.inexact) {
        let verdict = point_checks::compare(
            input,
            claim,
            None,
            "certified branch-aware equivalence challenge",
        );
        if matches!(verdict, Verdict::CertifiedAtPoints { .. })
            && !point_checks::symmetric_real_admission(input, claim)
        {
            return Verdict::Unknown {
                reason: "asymmetric real-branch admission at a challenge point",
            };
        }
        return verdict;
    }
    Verdict::Unknown {
        reason: "unsupported branch challenge expression",
    }
}

/// Admit only the bounded total grammar used by the exact normal form.
pub fn admits_total_scalar(e: &Expr) -> bool {
    admissible(e, true, 0, &mut 1024).is_ok()
}

/// Exact replay predicate: admits only total arithmetic and entire functions.
/// Trigonometric square reduction uses cos(z)^2 = 1 - sin(z)^2.
pub fn check_exact_simplify(input: &Expr, candidate: &Expr) -> bool {
    if !input.same_context(candidate) {
        return false;
    }
    if input == candidate {
        return true;
    }
    let mut fuel = 1024;
    admissible(input, true, 0, &mut fuel).is_ok()
        && admissible(candidate, true, 0, &mut fuel).is_ok()
        && polynomial::Normalizer::with_trig()
            .pair(input, candidate)
            .is_ok_and(|(a, b)| a == b)
}

/// Admission for the opt-in entire-function integration proof. This does not
/// change the polynomial-only ABI operation's type or delegated kernel.
pub fn admits_entire_integral(input: &Expr, x: &Expr) -> bool {
    local::admits_entire_derivative(input, x)
}

/// The candidate is a local antiderivative with respect to `variable`.
pub fn check_integrate(input: &Expr, variable: &Expr, candidate: &Expr) -> Verdict {
    if !matches!(variable.node(), Node::Symbol(_)) || !bela_core::assume::commutes(variable) {
        return Verdict::Unknown {
            reason: "unsupported integration variable",
        };
    }
    // Inspect before differentiation: a thunk or undefined subexpression
    // must not disappear and thereby turn into a spurious certificate.
    if !input.same_context(variable) || !candidate.same_context(variable) {
        return Verdict::Unknown {
            reason: "context mismatch",
        };
    }
    if let Err(reason) = point_checks::inspect(&[input, candidate]) {
        return Verdict::Unknown { reason };
    }
    // For bounded polynomials, check formal derivative coefficients without
    // trusting the engine's differentiation path.
    match check_diff(candidate, variable, input) {
        Verdict::Unknown { .. } => (),
        Verdict::Refuted { counterexample, .. } => {
            return Verdict::Refuted {
                obligation: "antiderivative",
                counterexample,
            };
        }
        verdict => return verdict,
    }
    // Sampling does not prove anything at a Piecewise switching surface.
    // Decline these primitives until the report can carry interval guards.
    let mut stack = vec![candidate, input];
    while let Some(e) = stack.pop() {
        if matches!(e.node(), Node::Func(Func::Piecewise, _)) {
            return Verdict::Unknown {
                reason: "piecewise branch boundaries not certified",
            };
        }
        stack.extend(e.args());
    }
    match variable.context().diff1(candidate, variable) {
        Ok(derivative) => compare(input, &derivative, true, Some(candidate), "antiderivative"),
        Err(_) => Verdict::Unknown {
            reason: "derivative unavailable",
        },
    }
}

fn admissible(e: &Expr, entire: bool, depth: u32, fuel: &mut u32) -> Result<(), &'static str> {
    if depth > 40 || *fuel == 0 {
        return Err("expression budget exhausted");
    }
    *fuel -= 1;
    match e.node() {
        Node::Number(n)
            if n.to_big_rational()
                .is_some_and(|r| r.numer().bits().max(r.denom().bits()) <= 4096) =>
        {
            ()
        }
        Node::Symbol(_) if bela_core::assume::commutes(e) => (),
        Node::Special(Special::Pi | Special::E) => (),
        Node::Add(_) | Node::Mul(_) => (),
        Node::Pow([_, n]) if exponent(n).is_some() => (),
        Node::Func(Func::Sin | Func::Cos | Func::Exp, args) if entire && args.len() == 1 => (),
        _ => return Err("unsupported expression or domain obligation"),
    }
    for child in e.args() {
        admissible(child, entire, depth + 1, fuel)?;
    }
    Ok(())
}

fn exponent(e: &Expr) -> Option<u32> {
    let Number::Integer(n) = e.as_number()? else {
        return None;
    };
    let n = u32::try_from(n.to_i64()?).ok()?;
    (n > 0 && n <= 64).then_some(n)
}

fn compare(
    left: &Expr,
    right: &Expr,
    entire: bool,
    candidate: Option<&Expr>,
    obligation: &'static str,
) -> Verdict {
    let mut fuel = 1024;
    let exact_fragment = [Some(left), Some(right), candidate]
        .into_iter()
        .flatten()
        .all(|e| admissible(e, entire, 0, &mut fuel).is_ok());
    if exact_fragment {
        if left == right {
            return Verdict::ProvenByExactCheck {
                method: "structural-identity",
            };
        }
        let mut normalizer = polynomial::Normalizer::default();
        if let Ok((a, b)) = normalizer.pair(left, right) {
            if a == b {
                return Verdict::ProvenByExactCheck {
                    method: if candidate.is_some() {
                        "differentiate-and-normalize"
                    } else {
                        "exact-coefficient-reconstruction"
                    },
                };
            }
            if let Some(counterexample) = normalizer.witness(left, &a, &b) {
                return Verdict::Refuted {
                    obligation,
                    counterexample,
                };
            }
        }
    }
    point_checks::compare(left, right, candidate, obligation)
}

#[cfg(test)]
mod tests;

mod typed_integer;
pub use typed_integer::{IntegerClaim, check_typed_integer};
mod typed_poly;
pub use typed_poly::{PolynomialClaim, check_typed_polynomial};
mod typed_root;
pub use typed_root::{RootClaim, check_typed_root};
mod typed_rational;
pub use typed_rational::{RationalClaim, check_rational_rewrite};

mod typed_matrix;
pub use typed_matrix::{Dense, TypedMatrixClaim, check_typed_matrix};

mod typed_text;
pub use typed_text::{ArithmeticText, check_arithmetic_text};

mod typed_scalar;
pub use typed_scalar::{ScalarObligation, check_scalar_obligation};
