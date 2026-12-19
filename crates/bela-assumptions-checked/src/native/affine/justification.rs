//! A sourced DNF proof for the finite real affine fragment. The same
//! normalizer as the private affine prover supplies all proof rows, while
//! replay checks a model and each Farkas sum without invoking elimination.

use super::*;
use crate::justified::{Justification, Origin, Premise, Proof as Evidence};
use bela_core::assume::Fact;

#[derive(Debug)]
pub(crate) struct Certificate {
    pub(crate) binders: Vec<Expr>,
    pub(crate) witness: Option<Feasible>,
    pub(crate) branches: Vec<Refutation>,
    pub(crate) deletions: Vec<Feasible>,
}

#[derive(Debug)]
pub(crate) struct Feasible {
    pub(crate) branch: usize,
    pub(crate) point: Vec<Q>,
}

#[derive(Debug)]
pub(crate) struct Refutation {
    // Each row number names a row of the independently lowered branch.
    pub(crate) sum: Sum,
    pub(crate) strict: bool,
}

mod codec;

type TaggedBranch = (Vec<Linear>, Vec<Option<usize>>);

struct Problem<'a> {
    binders: Vec<&'a Expr>,
    query: Formula,
    premises: Vec<Formula>,
}

impl<'a> Problem<'a> {
    fn new(query: &'a Expr, premises: &'a [Premise]) -> Option<Self> {
        let mut ad = Admission {
            remaining: 384,
            ..Admission::default()
        };
        let mut q = parse(query, &mut ad, 0)?;
        let mut facts = premises
            .iter()
            .map(|p| {
                if let Some((Pred::Real, [arg])) = as_applied_builtin(&p.fact) {
                    // The affine normalizer accepts only explicitly Real binders.
                    // The declaration is represented in the binder sort, not by
                    // a fabricated numeric inequality.
                    ad.form(arg)?;
                    if matches!(arg.node(), Node::Symbol(s) if s.given() == [(Fact::Real, true)]) {
                        return Some(Formula::Bool(true));
                    }
                }
                parse(&p.fact, &mut ad, 0)
            })
            .collect::<Option<Vec<_>>>()?;
        let n = ad.binders.len();
        q.truncate(n);
        facts.iter_mut().for_each(|f| f.truncate(n));
        Some(Self {
            binders: ad.binders,
            query: q,
            premises: facts,
        })
    }

    /// Attach provenance before forming branch products. A branch for the
    /// opposite query carries `None` instead of a premise id on its rows.
    fn lower(&self, include: &[usize], opposite: Option<bool>) -> Option<Vec<TaggedBranch>> {
        let mut out = vec![(vec![], vec![])];
        for selected in include
            .iter()
            .map(|&i| Some((self.premises.get(i)?, true, Some(i))))
            .chain(opposite.map(|answer| Some((&self.query, !answer, None))))
        {
            let (formula, truth, origin) = selected?;
            let rows = formula.dnf(truth)?;
            if out.len() * rows.len() > BRANCHES {
                return None;
            }
            let mut next = Vec::new();
            for (prior, sources) in &out {
                for branch in &rows {
                    if prior.len() + branch.len() > linear::PREMISES {
                        return None;
                    }
                    let mut ids = sources.clone();
                    ids.resize(sources.len() + branch.len(), origin);
                    next.push((prior.iter().chain(branch).cloned().collect(), ids));
                }
            }
            out = next;
        }
        Some(out)
    }

    fn find_model(&self, branches: &[TaggedBranch]) -> Option<Feasible> {
        let n = self.binders.len();
        branches.iter().enumerate().find_map(|(branch, (rows, _))| {
            let point = linear::model(rows, n)?;
            validate_linear(rows, &zero_row(n), &point)?;
            Some(Feasible { branch, point })
        })
    }

    fn accepts_model(&self, branches: &[TaggedBranch], model: &Feasible) -> bool {
        let n = self.binders.len();
        model.point.len() == n
            && branches.get(model.branch).is_some_and(|(rows, _)| {
                validate_linear(rows, &zero_row(n), &model.point).is_some()
            })
    }

    fn refute(&self, branches: &[TaggedBranch]) -> Option<Vec<Refutation>> {
        branches
            .iter()
            .map(|(rows, sources)| {
                let mut sum = linear::refute(rows, self.binders.len())?;
                // Normalize a single opposite-goal inequality to coefficient one.
                // For a conjunction in the opposite goal, preserve every weight.
                if sources.iter().filter(|p| p.is_none()).count() == 1
                    && let Some((_, scale)) = sum.iter().find(|(i, _)| sources[*i].is_none())
                {
                    let scale = scale.clone();
                    for (_, weight) in &mut sum {
                        *weight /= &scale;
                    }
                }
                if !linear::check_refutation(rows, self.binders.len(), &sum) {
                    return None;
                }
                let strict = sum.iter().any(|(i, _)| rows[*i].strict);
                Some(Refutation { sum, strict })
            })
            .collect()
    }
}

fn without(core: &[usize], id: usize) -> Vec<usize> {
    core.iter().copied().filter(|&i| i != id).collect()
}

pub(crate) fn prove(query: &Expr, mut premises: Vec<Premise>) -> Option<Justification> {
    let mut problem = Problem::new(query, &premises)?;
    let all = (0..premises.len()).collect::<Vec<_>>();
    let base = problem.lower(&all, None)?;
    let witness = problem.find_model(&base);
    let (answer, mut branches) = if witness.is_some() {
        [true, false].into_iter().find_map(|truth| {
            Some((
                Some(truth),
                problem.refute(&problem.lower(&all, Some(truth))?)?,
            ))
        })?
    } else {
        (None, problem.refute(&base)?)
    };
    let mut core = all;
    for id in core.clone().into_iter().take(12) {
        let reduced = without(&core, id);
        if let Some(proof) = problem
            .lower(&reduced, answer)
            .and_then(|lowered| problem.refute(&lowered))
        {
            branches = proof;
            core = reduced;
        }
    }
    let deletions = core
        .iter()
        .map(|&id| problem.find_model(&problem.lower(&without(&core, id), answer)?))
        .collect::<Option<Vec<_>>>();
    let binders = std::mem::take(&mut problem.binders)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    drop(problem);
    append_declarations(&mut premises, &binders);
    Some(Justification {
        query: query.clone(),
        premises,
        answer,
        core,
        minimal: deletions.is_some(),
        proof: Evidence::Farkas(Certificate {
            binders,
            witness,
            branches,
            deletions: deletions.unwrap_or_default(),
        }),
    })
}

fn append_declarations(premises: &mut Vec<Premise>, binders: &[Expr]) {
    // Keep the declaration visible to consumers even though its checked
    // semantics is the finite-real binder sort rather than a Farkas row.
    for symbol in binders {
        premises.push(Premise {
            fact: symbol.context().q(Pred::Real, std::slice::from_ref(symbol)),
            origin: Origin::Declared {
                symbol: symbol.clone(),
                predicate: "real",
            },
        });
    }
}

impl Certificate {
    pub(crate) fn replay(
        &self,
        query: &Expr,
        premises: &[Premise],
        answer: Option<bool>,
        core: &[usize],
        minimal: bool,
    ) -> bool {
        self.validate(query, premises, answer, core, minimal)
            .is_some()
    }

    fn validate(
        &self,
        query: &Expr,
        premises: &[Premise],
        answer: Option<bool>,
        core: &[usize],
        minimal: bool,
    ) -> Option<()> {
        let problem = Problem::new(query, premises)?;
        if problem.binders.len() != self.binders.len()
            || problem
                .binders
                .iter()
                .zip(&self.binders)
                .any(|(a, b)| *a != b)
            || core.windows(2).any(|w| w[0] >= w[1])
        {
            return None;
        }
        let all = (0..premises.len()).collect::<Vec<_>>();
        match (&self.witness, answer) {
            (Some(w), Some(_)) if problem.accepts_model(&problem.lower(&all, None)?, w) => (),
            (None, None) => (),
            _ => return None,
        }
        let counter = problem.lower(core, answer)?;
        if counter.len() != self.branches.len() {
            return None;
        }
        let n = problem.binders.len();
        for ((rows, sources), proof) in counter.iter().zip(&self.branches) {
            if proof.sum.windows(2).any(|w| w[0].0 >= w[1].0)
                || !linear::check_refutation(rows, n, &proof.sum)
                || proof.strict != proof.sum.iter().any(|(i, _)| rows[*i].strict)
            {
                return None;
            }
            if sources.iter().filter(|p| p.is_none()).count() == 1
                && proof
                    .sum
                    .iter()
                    .any(|(i, w)| sources[*i].is_none() && *w != rational(1))
            {
                return None;
            }
        }
        if minimal {
            if core.len() != self.deletions.len() {
                return None;
            }
            for (&id, model) in core.iter().zip(&self.deletions) {
                let reduced = problem.lower(&without(core, id), answer)?;
                if !problem.accepts_model(&reduced, model) {
                    return None;
                }
            }
        }
        Some(())
    }
}

#[cfg(test)]
mod tests;
