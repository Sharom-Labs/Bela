//! Origin-tagged, bounded CNF lowering over the reviewed sign vocabulary.
//! Search and proof replay share the lowering, but not the decision procedure.

use super::{Justification, Origin, PREMISES, Premise, Reason, clauses};
use crate::checked_kernel::{
    facts::{Atom, Literal, Property, Sign, Subject, Universe},
    proof::{Rule, resolve},
    search::{Resolution, derive_empty},
};
use std::{collections::BTreeSet, sync::Arc};
use bela_core::{
    Compound, Expr, Node, Special,
    assume::Fact,
    predicate::{Pred, as_applied_builtin},
};

mod codec;

type Clause = BTreeSet<Literal>;
const SYMBOLS: usize = 3;
const SOURCE_CLAUSES: usize = 96;
const SEARCH_STEPS: usize = 8192;
const CORE_ATTEMPTS: usize = 12;

#[derive(Clone, Copy, Debug)]
enum Source {
    Premise(usize, usize),
    Rule(Rule, Subject),
    OppositeQuery,
}

#[derive(Debug)]
struct Trace {
    sources: Vec<Source>,
    steps: Vec<Resolution>,
    end: usize,
}

#[derive(Debug)]
pub(crate) struct Proof {
    universe: Arc<Universe>,
    trace: Trace,
    witness: Option<Vec<i8>>,
    deletions: Vec<Vec<i8>>,
}

fn property(pred: Pred) -> Option<Property> {
    Some(match pred {
        Pred::Complex => Property::FiniteComplex,
        Pred::Real => Property::FiniteReal,
        Pred::NonZero => Property::FiniteRealNonzero,
        Pred::Zero => Property::Zero,
        Pred::Positive => Property::PositiveFiniteReal,
        Pred::Negative => Property::NegativeFiniteReal,
        Pred::Infinite => Property::Infinite,
        _ => return None,
    })
}

fn declared(fact: Fact) -> Option<Pred> {
    Some(match fact {
        Fact::Complex => Pred::Complex,
        Fact::Real => Pred::Real,
        Fact::Nonzero => Pred::NonZero,
        Fact::Zero => Pred::Zero,
        Fact::Positive => Pred::Positive,
        Fact::Negative => Pred::Negative,
        Fact::Infinite => Pred::Infinite,
        _ => return None,
    })
}

fn symbols(query: &Expr, premises: &[Premise]) -> Option<BTreeSet<Expr>> {
    let ctx = query.context();
    let symbols: BTreeSet<_> = std::iter::once(query)
        .chain(premises.iter().map(|p| &p.fact))
        .flat_map(|e| ctx.free_symbols(e))
        .collect();
    if symbols.len() > SYMBOLS
        || symbols.iter().any(|expr| {
            !matches!(expr.node(), Node::Symbol(s) if s.subclass().is_none() && !s.is_wild()
            && s.custom_assumptions().is_empty() && crate::assume::commutes(expr))
        })
    {
        return None;
    }
    Some(symbols)
}

fn add_declarations(premises: &mut Vec<Premise>, symbols: &BTreeSet<Expr>) -> Option<()> {
    for symbol in symbols {
        let Node::Symbol(s) = symbol.node() else {
            return None;
        };
        let ctx = symbol.context();
        for &(f, truth) in s.given() {
            if f == Fact::Commutative && truth {
                continue;
            }
            let pred = declared(f)?;
            let expr = ctx.q(pred, std::slice::from_ref(symbol));
            let fact = if truth { expr } else { ctx.not(&expr).ok()? };
            premises.push(Premise {
                fact,
                origin: Origin::Declared {
                    symbol: symbol.clone(),
                    predicate: f.name(),
                },
            });
        }
    }
    Some(())
}

fn literal(universe: &Universe, expr: &Expr, negative: bool) -> Option<Literal> {
    let (pred, [subject]) = as_applied_builtin(expr)? else {
        return None;
    };
    let sign = if negative {
        Sign::Negative
    } else {
        Sign::Positive
    };
    Some(Literal::new(
        universe.subject(subject)?,
        property(pred)?,
        sign,
    ))
}

fn query_literal(universe: &Universe, query: &Expr) -> Option<Literal> {
    match query.node() {
        Node::Compound(Compound::Not, args) => literal(universe, args.first()?, true),
        _ => literal(universe, query, false),
    }
}

fn lower(universe: &Universe, premises: &[Premise]) -> Option<Vec<Vec<Clause>>> {
    let mut remaining = SOURCE_CLAUSES;
    premises
        .iter()
        .map(|p| {
            let lowered = clauses(&p.fact.context(), p).ok()?;
            remaining = remaining.checked_sub(lowered.clauses.len())?;
            lowered
                .clauses
                .iter()
                .filter_map(|clause| {
                    let mut row = BTreeSet::new();
                    for (expr, negative) in clause {
                        if let Node::Special(value @ (Special::True | Special::False)) = expr.node()
                        {
                            if (*value == Special::True) != *negative {
                                return None;
                            }
                        } else if let Some(l) = literal(universe, expr, *negative) {
                            row.insert(l);
                        } else {
                            return Some(None);
                        }
                    }
                    Some(Some(row))
                })
                .collect()
        })
        .collect()
}

fn opposite(query: Literal, answer: Option<bool>) -> Option<Literal> {
    Some(if answer? { query.flipped() } else { query })
}

fn row(
    source: Source,
    lowered: &[Vec<Clause>],
    core: &[usize],
    goal: Option<Literal>,
) -> Option<Clause> {
    Some(match source {
        Source::Premise(id, index) if core.contains(&id) => lowered.get(id)?.get(index)?.clone(),
        Source::Premise(..) => return None,
        Source::Rule(rule, subject) => rule.clause(subject),
        Source::OppositeQuery => BTreeSet::from([goal?]),
    })
}

fn refute(
    universe: &Universe,
    lowered: &[Vec<Clause>],
    core: &[usize],
    goal: Option<Literal>,
) -> Option<Trace> {
    let mut sources = Vec::new();
    for &id in core {
        sources.extend((0..lowered.get(id)?.len()).map(|index| Source::Premise(id, index)));
    }
    let mut atoms = Vec::new();
    for subject in universe.subjects() {
        atoms.extend(Property::ALL.map(|property| Atom { subject, property }));
        sources.extend(Rule::ALL.map(|rule| Source::Rule(rule, subject)));
    }
    if goal.is_some() {
        sources.push(Source::OppositeQuery);
    }
    let rows = sources
        .iter()
        .map(|s| row(*s, lowered, core, goal))
        .collect::<Option<Vec<_>>>()?;
    let (steps, end) = derive_empty(rows, atoms, SEARCH_STEPS)?;
    Trace {
        sources,
        steps,
        end,
    }
    .prune()
}

// These are actual scalar models, not arbitrary assignments to propositional atoms.
fn holds(lit: Literal, values: &[i8]) -> bool {
    let x = values[lit.atom.subject.index];
    let actual = match lit.atom.property {
        Property::Defined | Property::FiniteComplex | Property::FiniteReal => true,
        Property::FiniteComplexNonzero | Property::FiniteRealNonzero | Property::NotEqualZero => {
            x != 0
        }
        Property::Zero => x == 0,
        Property::PositiveFiniteReal => x > 0,
        Property::NegativeFiniteReal => x < 0,
        Property::Infinite | Property::Nan => false,
    };
    actual == (lit.sign == Sign::Positive)
}

fn valid_model(
    values: &[i8],
    width: usize,
    lowered: &[Vec<Clause>],
    core: &[usize],
    goal: Option<Literal>,
) -> bool {
    values.len() == width
        && goal.is_none_or(|l| holds(l, values))
        && core.iter().all(|&i| {
            lowered
                .get(i)
                .is_some_and(|rows| rows.iter().all(|row| row.iter().any(|&l| holds(l, values))))
        })
}

fn model(
    width: usize,
    lowered: &[Vec<Clause>],
    core: &[usize],
    goal: Option<Literal>,
) -> Option<Vec<i8>> {
    (0..3usize.pow(width as u32)).find_map(|mut i| {
        let values = (0..width)
            .map(|_| {
                let v = (i % 3) as i8 - 1;
                i /= 3;
                v
            })
            .collect::<Vec<_>>();
        valid_model(&values, width, lowered, core, goal).then_some(values)
    })
}

pub(super) fn prove(query: &Expr, premises: &mut Vec<Premise>) -> Result<Justification, Reason> {
    let syms = symbols(query, premises).ok_or(Reason::Unsupported)?;
    add_declarations(premises, &syms).ok_or(Reason::Unsupported)?;
    if premises.len() > PREMISES {
        return Err(Reason::Budget);
    }
    let universe = Arc::new(Universe::new(syms));
    let q = query_literal(&universe, query).ok_or(Reason::Unsupported)?;
    let lowered = lower(&universe, premises).ok_or(Reason::Unsupported)?;
    let all: Vec<usize> = (0..premises.len()).collect();
    let witness = model(universe.len(), &lowered, &all, None);
    let (answer, mut trace) = if witness.is_none() {
        (
            None,
            refute(&universe, &lowered, &all, None).ok_or(Reason::Unsupported)?,
        )
    } else {
        [true, false]
            .into_iter()
            .find_map(|answer| {
                let goal = opposite(q, Some(answer));
                if model(universe.len(), &lowered, &all, goal).is_some() {
                    return None;
                }
                Some((Some(answer), refute(&universe, &lowered, &all, goal)?))
            })
            .ok_or(Reason::Underdetermined)?
    };
    let goal = opposite(q, answer);
    let mut core = trace.reached_premises()?;
    // Deletion only improves a sound core. Each failed attempt needs a checked
    // model before we can promise minimality rather than just sufficiency.
    for id in core.clone().into_iter().take(CORE_ATTEMPTS) {
        let reduced: Vec<_> = core.iter().copied().filter(|&i| i != id).collect();
        if let Some(shorter) = refute(&universe, &lowered, &reduced, goal) {
            core = shorter.reached_premises()?;
            trace = shorter;
        }
    }
    let deletions = core
        .iter()
        .map(|&id| {
            let reduced: Vec<_> = core.iter().copied().filter(|&i| i != id).collect();
            model(universe.len(), &lowered, &reduced, goal)
        })
        .collect::<Option<Vec<_>>>();
    let minimal = deletions.is_some();
    Ok(Justification {
        query: query.clone(),
        premises: premises.clone(),
        answer,
        core,
        minimal,
        proof: super::Proof::Resolution(Proof {
            universe,
            trace,
            witness,
            deletions: deletions.unwrap_or_default(),
        }),
    })
}

impl Trace {
    fn prune(self) -> Option<Self> {
        let mut mapped = self.reached()?;
        let mut next = 0;
        for id in &mut mapped {
            if id.is_some() {
                *id = Some(next);
                next += 1;
            }
        }
        let n = self.sources.len();
        let end = mapped[self.end]?;
        let sources = self
            .sources
            .into_iter()
            .enumerate()
            .filter_map(|(i, s)| mapped[i].map(|_| s))
            .collect();
        let steps = self
            .steps
            .into_iter()
            .enumerate()
            .filter_map(|(i, s)| {
                mapped[n + i]?;
                Some(Resolution {
                    left: mapped[s.left]?,
                    right: mapped[s.right]?,
                    pivot: s.pivot,
                })
            })
            .collect();
        Some(Self {
            sources,
            steps,
            end,
        })
    }

    fn reached(&self) -> Option<Vec<Option<usize>>> {
        let mut todo = vec![self.end];
        let mut visited = vec![None; self.sources.len() + self.steps.len()];
        while let Some(i) = todo.pop() {
            let visit = visited.get_mut(i)?;
            if visit.is_some() {
                continue;
            }
            *visit = Some(i);
            if i >= self.sources.len() {
                let step = self.steps.get(i - self.sources.len())?;
                if step.left >= i || step.right >= i {
                    return None;
                }
                todo.extend([step.left, step.right]);
            }
        }
        Some(visited)
    }

    fn reached_premises(&self) -> Result<Vec<usize>, Reason> {
        let reached = self.reached().ok_or(Reason::Unsupported)?;
        let core = self
            .sources
            .iter()
            .zip(reached)
            .filter_map(|(source, reached)| match (source, reached) {
                (Source::Premise(id, _), Some(_)) => Some(*id),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        Ok(core.into_iter().collect())
    }
}

impl Proof {
    pub(super) fn replay(
        &self,
        query: &Expr,
        premises: &[Premise],
        answer: Option<bool>,
        core: &[usize],
        minimal: bool,
    ) -> bool {
        self.replay_checked(query, premises, answer, core, minimal)
            .is_some()
    }

    fn replay_checked(
        &self,
        query: &Expr,
        premises: &[Premise],
        answer: Option<bool>,
        core: &[usize],
        minimal: bool,
    ) -> Option<()> {
        let universe = &self.universe;
        let q = query_literal(universe, query)?;
        let lowered = lower(universe, premises)?;
        let goal = opposite(q, answer);
        let all: Vec<usize> = (0..premises.len()).collect();
        match (&self.witness, answer) {
            (Some(values), Some(_))
                if valid_model(values, universe.len(), &lowered, &all, None) =>
            {
                ()
            }
            (None, None) => (),
            _ => return None,
        }
        if self.trace.reached_premises().ok()?.as_slice() != core {
            return None;
        }
        let rows = self.checked_clauses(&lowered, core, goal)?;
        if !rows.get(self.trace.end)?.is_empty() {
            return None;
        }
        if minimal
            && (core.len() != self.deletions.len()
                || core.iter().zip(&self.deletions).any(|(&id, values)| {
                    let reduced: Vec<_> = core.iter().copied().filter(|&i| i != id).collect();
                    !valid_model(values, universe.len(), &lowered, &reduced, goal)
                }))
        {
            return None;
        }
        Some(())
    }

    fn checked_clauses(
        &self,
        lowered: &[Vec<Clause>],
        core: &[usize],
        goal: Option<Literal>,
    ) -> Option<Vec<Clause>> {
        let mut rows: Vec<Clause> = self
            .trace
            .sources
            .iter()
            .map(|s| {
                if matches!(s, Source::Rule(_, subject) if !self.universe.owns(*subject)) {
                    return None;
                }
                row(*s, lowered, core, goal)
            })
            .collect::<Option<_>>()?;
        for step in &self.trace.steps {
            rows.push(resolve(rows.get(step.left)?, rows.get(step.right)?, step.pivot).ok()?);
        }
        Some(rows)
    }
}
