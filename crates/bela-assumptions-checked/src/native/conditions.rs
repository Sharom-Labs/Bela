//! Assumption abduction for admitted finite-real comparisons. Conditions are
//! scoped obligations, not asserted truths or facts injected into the caller.
use super::{Certificate, affine, ask, function, number};
use bela_core::{Compound, Expr, Func, Node};

#[derive(Clone, Debug)]
pub enum Answer {
    Proved(Certificate),
    Conditional(Conditional),
    Unknown,
}

/// The true answer is certified under the original premises and every listed
/// condition. Dropping any one condition fails to imply the reduced target:
/// an exact countermodel witnesses that failure. Minimal means subset-minimal
/// in the admitted vocabulary, not a global optimum over arbitrary formulas.
#[derive(Clone, Debug)]
pub struct Conditional {
    query: Expr,
    facts: Vec<Expr>,
    conditions: Vec<Expr>,
    sufficient: Certificate,
    feasible: affine::Model,
    necessary: Vec<affine::Model>,
}
impl Conditional {
    pub fn conditions(&self) -> &[Expr] {
        &self.conditions
    }
    pub fn replay(&self) -> bool {
        if self.conditions.is_empty()
            || self.conditions.len() != self.necessary.len()
            || self.sufficient.replay() != Some(true)
        {
            return false;
        }
        let Some((atoms, opposite)) = target(&self.query) else {
            return false;
        };
        self.conditions.iter().all(|c| atoms.contains(c))
            && self.feasible.replay_for(
                &self.query,
                &hypotheses(&self.facts, &self.conditions, None, None),
            )
            && self.necessary.iter().enumerate().all(|(i, p)| {
                p.replay_for(
                    &self.query,
                    &hypotheses(&self.facts, &self.conditions, Some(i), Some(&opposite)),
                )
            })
    }
}

fn atoms(query: &Expr, list: &mut Vec<Expr>, depth: usize) -> Option<()> {
    if depth > 8 || list.len() >= 16 {
        return None;
    }
    if let Node::Compound(Compound::And, args) = query.node() {
        for arg in args.iter() {
            atoms(arg, list, depth + 1)?;
        }
        return Some(());
    }
    let c = query.context();
    let a = affine::compare(query)?;
    let (left, right) = (
        a.left.cloned().unwrap_or_else(|| c.zero()),
        a.right.cloned().unwrap_or_else(|| c.zero()),
    );
    let strict = match a.relation {
        affine::Relation::Lt => true,
        affine::Relation::Le => false,
        _ => {
            list.push(query.clone());
            return Some(());
        }
    };
    let relation = if strict {
        Compound::StrictLessThan
    } else {
        Compound::LessThan
    };
    let rel = |l, r| c.logic_unevaluated(relation, vec![l, r]).ok();
    let replacement = if number(&left, 0)
        && let Some(x) = function(&right, Func::Log)
    {
        rel(c.one(), x.clone())?
    } else if let (Some(x), Some(y)) = (function(&left, Func::Exp), function(&right, Func::Exp)) {
        rel(x.clone(), y.clone())?
    } else {
        query.clone()
    };
    if !list.contains(&replacement) {
        list.push(replacement);
    }
    Some(())
}

fn and(anchor: &Expr, items: Vec<Expr>) -> Option<Expr> {
    if let [only] = items.as_slice() {
        return Some(only.clone());
    }
    anchor
        .context()
        .logic_unevaluated(Compound::And, items)
        .ok()
}

fn target(query: &Expr) -> Option<(Vec<Expr>, Expr)> {
    let mut conditions = Vec::new();
    atoms(query, &mut conditions, 0)?;
    let reduced = and(query, conditions.clone())?;
    let opposite = query
        .context()
        .logic_unevaluated(Compound::Not, vec![reduced])
        .ok()?;
    Some((conditions, opposite))
}

fn hypotheses(
    facts: &[Expr],
    conditions: &[Expr],
    omit: Option<usize>,
    extra: Option<&Expr>,
) -> Vec<Expr> {
    facts
        .iter()
        .chain(
            conditions
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != omit)
                .map(|(_, e)| e),
        )
        .chain(extra)
        .cloned()
        .collect()
}

/// Ask for a checked answer, or for explicit conditions sufficient for a
/// positive answer. Unsupported domains, inconsistent inputs and inability
/// to certify minimality remain unknown. A condition never acts as a proof
/// without appearing among the hypotheses of the checked conclusion.
pub fn ask_with_conditions(query: &Expr, facts: &[Expr]) -> Answer {
    if let Some(cert) = ask(query, facts) {
        return Answer::Proved(cert);
    }
    solve(query, facts).unwrap_or(Answer::Unknown)
}

fn solve(query: &Expr, facts: &[Expr]) -> Option<Answer> {
    let (mut atoms_, opposite) = target(query)?;
    let reduced = and(query, atoms_.clone())?;
    let extended = |atoms: &[Expr]| facts.iter().chain(atoms).cloned().collect::<Vec<_>>();
    affine::satisfiable(query, &extended(&atoms_))?;
    let mut i = 0;
    while i < atoms_.len() {
        let rest: Vec<_> = atoms_
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, a)| a.clone())
            .collect();
        if ask(&reduced, &extended(&rest)).is_some_and(|c| c.replay() == Some(true)) {
            atoms_.remove(i);
        } else {
            i += 1;
        }
    }
    let facts_with_conditions = extended(&atoms_);
    let sufficient = ask(query, &facts_with_conditions)?;
    let feasible = affine::satisfiable(query, &facts_with_conditions)?;
    if atoms_.is_empty() {
        return (sufficient.replay() == Some(true)).then_some(Answer::Proved(sufficient));
    }
    // These witnesses describe the affine reduced target. The only nonlinear
    // reductions admitted above are exact (including the log domain).
    let necessary = (0..atoms_.len())
        .map(|i| affine::satisfiable(query, &hypotheses(facts, &atoms_, Some(i), Some(&opposite))))
        .collect::<Option<Vec<_>>>()?;
    let result = Conditional {
        query: query.clone(),
        facts: facts.to_vec(),
        conditions: atoms_,
        sufficient,
        feasible,
        necessary,
    };
    result.replay().then_some(Answer::Conditional(result))
}

#[cfg(test)]
#[path = "conditions/tests.rs"]
mod tests;
