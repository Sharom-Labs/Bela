//! Small replay checker, independent of search, handlers and compatibility code.
//! Only captured facts and this versioned rule catalogue can introduce clauses.

use super::context::{ContextError, Fact, Revisions, Snapshot, SnapshotId, THEORY_VERSION};
use super::facts::{Atom, Literal, Property, Sign, Subject};
use std::collections::BTreeSet;

use Property::*;
use Sign::{Negative as N, Positive as P};

type Clause = BTreeSet<Literal>;

/// Version the logical trace, never Rust memory layout. A Lean translation maps
/// local subjects to binders, Rule ordinals to lemmas and prior-step indices to
/// DAG premises; snapshot nonces are admission metadata, not logical axioms.
pub(crate) const CERTIFICATE_VERSION: u32 = 1;

/// Explicit ordinal rules and premise lists: intentionally simple to translate
/// to a later proof backend. Adding/changing axioms requires a theory revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Rule {
    FiniteDefined = 0,
    RealFinite = 1,
    ComplexNonzeroFinite = 2,
    ComplexNonzeroUnequal = 3,
    RealNonzeroReal = 4,
    RealNonzeroComplex = 5,
    FiniteUnequalComplexNonzero = 6,
    RealUnequalRealNonzero = 7,
    ZeroReal = 8,
    ZeroNotUnequal = 9,
    PositiveNonzero = 10,
    NegativeNonzero = 11,
    PositiveNotNegative = 12,
    InfiniteNotFinite = 13,
    NanNotDefined = 14,
    NanNotInfinite = 15,
    RealPartition = 16,
}

impl Rule {
    pub(crate) const ALL: [Self; 17] = [
        Self::FiniteDefined,
        Self::RealFinite,
        Self::ComplexNonzeroFinite,
        Self::ComplexNonzeroUnequal,
        Self::RealNonzeroReal,
        Self::RealNonzeroComplex,
        Self::FiniteUnequalComplexNonzero,
        Self::RealUnequalRealNonzero,
        Self::ZeroReal,
        Self::ZeroNotUnequal,
        Self::PositiveNonzero,
        Self::NegativeNonzero,
        Self::PositiveNotNegative,
        Self::InfiniteNotFinite,
        Self::NanNotDefined,
        Self::NanNotInfinite,
        Self::RealPartition,
    ];
    fn implication(self) -> (&'static [(Property, Sign)], (Property, Sign)) {
        match self {
            Self::FiniteDefined => (&[(FiniteComplex, P)], (Defined, P)),
            Self::RealFinite => (&[(FiniteReal, P)], (FiniteComplex, P)),
            Self::ComplexNonzeroFinite => (&[(FiniteComplexNonzero, P)], (FiniteComplex, P)),
            Self::ComplexNonzeroUnequal => (&[(FiniteComplexNonzero, P)], (NotEqualZero, P)),
            Self::RealNonzeroReal => (&[(FiniteRealNonzero, P)], (FiniteReal, P)),
            Self::RealNonzeroComplex => (&[(FiniteRealNonzero, P)], (FiniteComplexNonzero, P)),
            Self::FiniteUnequalComplexNonzero => (
                &[(FiniteComplex, P), (NotEqualZero, P)],
                (FiniteComplexNonzero, P),
            ),
            Self::RealUnequalRealNonzero => (
                &[(FiniteReal, P), (NotEqualZero, P)],
                (FiniteRealNonzero, P),
            ),
            Self::ZeroReal => (&[(Zero, P)], (FiniteReal, P)),
            Self::ZeroNotUnequal => (&[(Zero, P)], (NotEqualZero, N)),
            Self::PositiveNonzero => (&[(PositiveFiniteReal, P)], (FiniteRealNonzero, P)),
            Self::NegativeNonzero => (&[(NegativeFiniteReal, P)], (FiniteRealNonzero, P)),
            Self::PositiveNotNegative => (&[(PositiveFiniteReal, P)], (NegativeFiniteReal, N)),
            Self::InfiniteNotFinite => (&[(Infinite, P)], (FiniteComplex, N)),
            Self::NanNotDefined => (&[(Nan, P)], (Defined, N)),
            Self::RealPartition => unreachable!("non-Horn rule"),
            Self::NanNotInfinite => (&[(Nan, P)], (Infinite, N)),
        }
    }
    pub(crate) fn clause(self, subject: Subject) -> Clause {
        if self == Self::RealPartition {
            return [
                (FiniteReal, N),
                (Zero, P),
                (PositiveFiniteReal, P),
                (NegativeFiniteReal, P),
            ]
            .into_iter()
            .map(|(property, sign)| Literal::new(subject, property, sign))
            .collect();
        }
        let (premises, (property, sign)) = self.implication();
        premises
            .iter()
            .map(|&(property, sign)| Literal::new(subject, property, sign.flipped()))
            .chain([Literal::new(subject, property, sign)])
            .collect()
    }
}

/// A full Boolean valuation of this bounded abstraction, not a mathematical
/// witness. Rows follow the captured arena, columns Property::ALL.
#[derive(Clone, Debug)]
pub(crate) struct Model(pub(crate) Vec<[bool; Property::ALL.len()]>);

impl Model {
    fn satisfies(&self, literal: Literal) -> bool {
        self.0[literal.atom.subject.index][literal.atom.property as usize] == (literal.sign == P)
    }
    fn check(&self, snapshot: &Snapshot, facts: &BTreeSet<Fact>) -> bool {
        self.0.len() == snapshot.universe().len()
            && facts.iter().all(|fact| self.satisfies(fact.literal))
            && snapshot.universe().subjects().all(|subject| {
                Rule::ALL.iter().all(|rule| {
                    rule.clause(subject)
                        .iter()
                        .any(|&literal| self.satisfies(literal))
                })
            })
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Goal {
    Entails { query: Literal, base_model: Model },
    Inconsistent,
}

#[derive(Clone, Debug)]
pub(crate) enum Step {
    Fact(Fact),
    Theory {
        rule: Rule,
        subject: Subject,
    },
    OppositeQuery,
    Resolve {
        left: usize,
        right: usize,
        pivot: Atom,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct Certificate {
    pub(crate) format_version: u32,
    pub(crate) snapshot: SnapshotId,
    pub(crate) revisions: Revisions,
    pub(crate) goal: Goal,
    pub(crate) steps: Vec<Step>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub(crate) subjects: usize,
    pub(crate) facts: usize,
    pub(crate) depth: usize,
    pub(crate) steps: usize,
    pub(crate) clause_width: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Checked {
    Entails(Literal),
    Inconsistent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CheckError {
    WrongFormat,
    WrongSnapshot,
    WrongRevision,
    UnsupportedTheory,
    ForeignSubject,
    ResourceLimit,
    InvalidBaseModel,
    UncapturedFact,
    UnexpectedHypothesis,
    ForwardReference,
    InvalidPivot,
    MissingContradiction,
}

impl From<ContextError> for CheckError {
    fn from(error: ContextError) -> Self {
        match error {
            ContextError::ForeignSubject => Self::ForeignSubject,
            ContextError::ResourceLimit => Self::ResourceLimit,
            ContextError::Syntax(_) => Self::UnsupportedTheory,
        }
    }
}

pub(crate) fn resolve(left: &Clause, right: &Clause, pivot: Atom) -> Result<Clause, CheckError> {
    let positive = Literal {
        atom: pivot,
        sign: P,
    };
    let negative = positive.flipped();
    let lp = left.contains(&positive);
    let ln = left.contains(&negative);
    let rp = right.contains(&positive);
    let rn = right.contains(&negative);
    // Tautological parents must not lose both pivot signs and fake an empty
    // clause. Exactly one occurrence in each parent, with opposite signs.
    if lp == ln || rp == rn || lp == rp {
        return Err(CheckError::InvalidPivot);
    }
    Ok(left
        .union(right)
        .copied()
        .filter(|lit| lit.atom != pivot)
        .collect())
}

pub(crate) fn check(
    snapshot: &Snapshot,
    certificate: &Certificate,
    limits: Limits,
) -> Result<Checked, CheckError> {
    if certificate.format_version != CERTIFICATE_VERSION {
        return Err(CheckError::WrongFormat);
    }
    if certificate.snapshot != snapshot.id() {
        return Err(CheckError::WrongSnapshot);
    }
    if certificate.revisions != snapshot.revisions() {
        return Err(CheckError::WrongRevision);
    }
    if certificate.revisions.theory != THEORY_VERSION {
        return Err(CheckError::UnsupportedTheory);
    }
    if snapshot.universe().len() > limits.subjects || certificate.steps.len() > limits.steps {
        return Err(CheckError::ResourceLimit);
    }
    let structured = snapshot.structured_facts(limits.depth, limits.facts)?;
    if snapshot.domains() != super::language::DomainContext::default() || !structured.is_empty() {
        // Representation support is not theory admission. Never discard an
        // unsupported relational/quantified context to check an easier claim.
        return Err(CheckError::UnsupportedTheory);
    }
    let facts = snapshot.facts(limits.depth, limits.facts)?;
    let result = match &certificate.goal {
        Goal::Entails { query, base_model } => {
            if !snapshot.universe().owns(query.atom.subject) {
                return Err(CheckError::ForeignSubject);
            }
            // No definitive query answer may be obtained by explosion from a
            // contradictory base. Models do NOT stand in for refutation proofs.
            if !base_model.check(snapshot, &facts) {
                return Err(CheckError::InvalidBaseModel);
            }
            Checked::Entails(*query)
        }
        Goal::Inconsistent => Checked::Inconsistent,
    };
    let mut clauses: Vec<Clause> = Vec::new();
    for step in &certificate.steps {
        let clause = match *step {
            Step::Fact(fact) => {
                if !snapshot.universe().owns(fact.literal.atom.subject) {
                    return Err(CheckError::ForeignSubject);
                }
                if !facts.contains(&fact) {
                    return Err(CheckError::UncapturedFact);
                }
                BTreeSet::from([fact.literal])
            }
            Step::Theory { rule, subject } => {
                if !snapshot.universe().owns(subject) {
                    return Err(CheckError::ForeignSubject);
                }
                rule.clause(subject)
            }
            Step::OppositeQuery => match &certificate.goal {
                Goal::Entails { query, .. } => BTreeSet::from([query.flipped()]),
                Goal::Inconsistent => return Err(CheckError::UnexpectedHypothesis),
            },
            Step::Resolve { left, right, pivot } => {
                if !snapshot.universe().owns(pivot.subject) {
                    return Err(CheckError::ForeignSubject);
                }
                let (Some(left), Some(right)) = (clauses.get(left), clauses.get(right)) else {
                    return Err(CheckError::ForwardReference);
                };
                resolve(left, right, pivot)?
            }
        };
        if clause.len() > limits.clause_width {
            return Err(CheckError::ResourceLimit);
        }
        clauses.push(clause);
    }
    if !clauses.last().is_some_and(BTreeSet::is_empty) {
        return Err(CheckError::MissingContradiction);
    }
    Ok(result)
}

#[cfg(test)]
#[path = "proof/tests.rs"]
mod tests;
