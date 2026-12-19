//! Bounded, untrusted producer for the shadow migration only. The shared
//! decision engine selects a goal; only resolution replay admits a definitive answer.
use super::context::{Snapshot, THEORY_VERSION};
use super::facts::{Atom, Literal, Property, Sign};
use super::language::DomainContext;
use super::proof::*;
use crate::decision::{self, Decision};
use std::collections::{BTreeMap, BTreeSet};

type Clause = BTreeSet<Literal>;
pub(crate) const LIMITS: Limits = Limits {
    subjects: 1,
    facts: 64,
    depth: 32,
    steps: 4096,
    clause_width: 11,
};
#[derive(Clone, Debug)]
pub(crate) enum Answer {
    Checked(Certificate),
    Unknown(&'static str),
}
impl Answer {
    pub(crate) fn value(&self) -> Option<bool> {
        match self {
            Self::Checked(Certificate {
                goal: Goal::Entails { query, .. },
                ..
            }) => Some(query.sign == Sign::Positive),
            _ => None,
        }
    }
    pub(crate) fn inconsistent(&self) -> bool {
        matches!(
            self,
            Self::Checked(Certificate {
                goal: Goal::Inconsistent,
                ..
            })
        )
    }
}

pub(crate) fn query(snapshot: &Snapshot, query: Atom, budget: usize) -> Result<Answer, CheckError> {
    if snapshot.universe().len() != 1
        || snapshot.domains() != DomainContext::default()
        || snapshot.revisions().theory != THEORY_VERSION
        || !snapshot
            .structured_facts(LIMITS.depth, LIMITS.facts)?
            .is_empty()
    {
        return Ok(Answer::Unknown("unsupported-theory"));
    }
    if !snapshot.universe().owns(query.subject) {
        return Err(CheckError::ForeignSubject);
    }
    let subject = query.subject;
    let mut clauses = Vec::new();
    let mut steps = Vec::new();
    for fact in snapshot.facts(LIMITS.depth, LIMITS.facts)? {
        clauses.push(BTreeSet::from([fact.literal]));
        steps.push(Step::Fact(fact));
    }
    for rule in Rule::ALL {
        clauses.push(rule.clause(subject));
        steps.push(Step::Theory { rule, subject });
    }
    let model_count = 1usize << Property::ALL.len();
    if budget < model_count {
        return Ok(Answer::Unknown("model-budget"));
    }
    let mut encoded: Vec<Vec<i64>> = clauses
        .iter()
        .map(|clause| {
            clause
                .iter()
                .map(|l| {
                    let id = l.atom.property as i64 + 1;
                    if l.sign == Sign::Positive { id } else { -id }
                })
                .collect()
        })
        .collect();
    let query_id = query.property as i64 + 1;
    let goal = match decision::classify(|positive| {
        encoded.push(vec![if positive { query_id } else { -query_id }]);
        let result = decision::consistent(&encoded);
        encoded.pop();
        result
    }) {
        Decision::Inconsistent => Goal::Inconsistent,
        Decision::Underdetermined => return Ok(Answer::Unknown("bounded-theory-underdetermined")),
        Decision::Entails(value) => {
            // An independent base witness prevents explosion. It is a Boolean
            // model of these clauses, not a mathematical counterexample.
            let row = (0..model_count)
                .map(|bits| std::array::from_fn(|i| bits & (1 << i) != 0))
                .find(|row: &[bool; Property::ALL.len()]| {
                    clauses.iter().all(|c| {
                        c.iter()
                            .any(|l| row[l.atom.property as usize] == (l.sign == Sign::Positive))
                    })
                })
                .ok_or(CheckError::MissingContradiction)?;
            let query = Literal::new(
                subject,
                query.property,
                if value {
                    Sign::Positive
                } else {
                    Sign::Negative
                },
            );
            clauses.push(BTreeSet::from([query.flipped()]));
            steps.push(Step::OppositeQuery);
            Goal::Entails {
                query,
                base_model: Model(vec![row]),
            }
        }
    };
    let (resolutions, end) = match derive_empty(
        clauses,
        Property::ALL.map(|property| Atom { subject, property }),
        budget.min(LIMITS.steps).saturating_sub(steps.len()),
    ) {
        Some(refutation) => refutation,
        None => return Ok(Answer::Unknown("resolution-budget")),
    };
    if end < steps.len() {
        steps.truncate(end + 1);
    }
    steps.extend(
        resolutions
            .into_iter()
            .map(|Resolution { left, right, pivot }| Step::Resolve { left, right, pivot }),
    );
    let certificate = Certificate {
        format_version: CERTIFICATE_VERSION,
        snapshot: snapshot.id(),
        revisions: snapshot.revisions(),
        goal,
        steps,
    };
    check(snapshot, &certificate, LIMITS)?;
    Ok(Answer::Checked(certificate))
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Resolution {
    pub(crate) left: usize,
    pub(crate) right: usize,
    pub(crate) pivot: Atom,
}

/// Bounded Davis–Putnam resolution. The checker replays each pivot rather
/// than trusting SAT search or this producer.
pub(crate) fn derive_empty(
    mut clauses: Vec<Clause>,
    atoms: impl IntoIterator<Item = Atom>,
    mut work: usize,
) -> Option<(Vec<Resolution>, usize)> {
    let mut steps = Vec::new();
    if let Some(i) = clauses.iter().position(BTreeSet::is_empty) {
        return Some((steps, i));
    }
    let mut active: Vec<usize> = (0..clauses.len())
        .filter(|&i| !clauses[i].iter().any(|l| clauses[i].contains(&l.flipped())))
        .collect();
    for atom in atoms {
        let pivot = Literal {
            atom,
            sign: Sign::Positive,
        };
        let positive: Vec<_> = active
            .iter()
            .copied()
            .filter(|&i| clauses[i].contains(&pivot))
            .collect();
        let negative: Vec<_> = active
            .iter()
            .copied()
            .filter(|&i| clauses[i].contains(&pivot.flipped()))
            .collect();
        let mut next: BTreeMap<Clause, usize> = active
            .iter()
            .copied()
            .filter(|&i| !positive.contains(&i) && !negative.contains(&i))
            .map(|i| (clauses[i].clone(), i))
            .collect();
        for &left in &positive {
            for &right in &negative {
                work = work.checked_sub(1)?;
                let clause: Clause = clauses[left]
                    .union(&clauses[right])
                    .copied()
                    .filter(|l| l.atom != pivot.atom)
                    .collect();
                if clause.iter().any(|l| clause.contains(&l.flipped()))
                    || next.contains_key(&clause)
                {
                    continue;
                }
                steps.push(Resolution {
                    left,
                    right,
                    pivot: pivot.atom,
                });
                let index = clauses.len();
                clauses.push(clause.clone());
                if clause.is_empty() {
                    return Some((steps, index));
                }
                next.insert(clause, index);
            }
        }
        active = next.into_values().collect();
    }
    None
}
