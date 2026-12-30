//! `ask` (`sympy/assumptions/ask.py`): whether a proposition holds under
//! assumptions, by the known facts about a single predicate, the
//! predicate's handler, and the SAT solver.
//!
//! The global assumptions (`global_assumptions`) are passed in by the
//! caller; nested queries made by the handlers use them as their context,
//! as SymPy's nested `ask` calls do.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;
use std::sync::{OnceLock, RwLock};

use super::cnf::{Cnf, Encoded};
use super::facts::{Facts, known_clauses, lookup};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};
use crate::kind::{Kind, kind};
use crate::predicate::{Pred, PredRef, as_applied, as_applied_builtin, as_predicate};

/// The evaluation of user predicates and of user handlers of built-in
/// predicates: `hook(predicate, args, assumptions)` is `None` when no
/// user handler applies, else the handler's answer.
pub type UserHook = dyn Fn(&Expr, &[Expr], &Expr) -> Result<Option<Option<bool>>> + Send + Sync;

static USER_HOOK: OnceLock<Box<UserHook>> = OnceLock::new();
static USER_PREDS: RwLock<BTreeSet<Pred>> = RwLock::new(BTreeSet::new());

/// Install the user handler hook (once, by the bindings).
pub fn set_user_hook(hook: Box<UserHook>) {
    let _ = USER_HOOK.set(hook);
}

/// Note that the built-in predicate `p` has handlers registered by user
/// code, which the hook is asked first.
pub fn mark_user_handlers(p: Pred) {
    USER_PREDS.write().expect("lock").insert(p);
}

pub(crate) fn has_user_handlers() -> bool {
    !USER_PREDS.read().expect("lock").is_empty()
}

fn user(pred: &Expr, args: &[Expr], assumptions: &Expr) -> Result<Option<Option<bool>>> {
    match USER_HOOK.get() {
        Some(h) => h(pred, args, assumptions),
        None => Ok(None),
    }
}

/// An `ask` in progress: the context, the assumptions of the query and
/// the global assumptions.
pub struct Asker<'a> {
    pub ctx: &'a Context,
    pub assumptions: Expr,
    pub global: &'a [Expr],
    /// What `refine` made of the parts of its expression.
    pub refined: std::cell::RefCell<crate::per_node::PerNode<Expr>>,
}

impl<'a> Asker<'a> {
    /// `ask(prop, self.assumptions)`.
    pub fn ask(&self, prop: &Expr) -> Result<Option<bool>> {
        self.ctx
            .ask_in(prop, &self.assumptions, self.global, self.global)
    }

    /// `ask(prop)`, without the query's assumptions (as some of SymPy's
    /// handlers call it).
    pub fn ask_plain(&self, prop: &Expr) -> Result<Option<bool>> {
        let t = self.ctx.boolean(true);
        self.ctx.ask_in(prop, &t, self.global, self.global)
    }

    /// `ask(p(e), self.assumptions)`.
    pub fn askp(&self, p: Pred, e: &Expr) -> Result<Option<bool>> {
        self.ask(&self.ctx.q(p, std::slice::from_ref(e)))
    }

    /// `ask(~p(e), self.assumptions)`.
    pub fn ask_not(&self, p: Pred, e: &Expr) -> Result<Option<bool>> {
        let n = self.ctx.not(&self.ctx.q(p, std::slice::from_ref(e)))?;
        self.ask(&n)
    }

    /// `p(e)`.
    pub fn q(&self, p: Pred, e: &Expr) -> Expr {
        self.ctx.q(p, std::slice::from_ref(e))
    }

    /// `ask(And(*props), self.assumptions)`.
    pub fn ask_and(&self, props: Vec<Expr>) -> Result<Option<bool>> {
        let a = self.ctx.and_or(true, props)?;
        self.ask(&a)
    }

    /// `ask(Or(*props), self.assumptions)`.
    pub fn ask_or(&self, props: Vec<Expr>) -> Result<Option<bool>> {
        let a = self.ctx.and_or(false, props)?;
        self.ask(&a)
    }

    /// `pred.eval(args, assumptions)`: the handlers alone.
    pub fn eval(&self, pred: &Expr, args: &[Expr]) -> Result<Option<bool>> {
        self.eval_with_carrier(pred, args).map(|(value, _)| value)
    }

    /// For direct predicate evaluation, preserve the numeric relation's
    /// symbolic boolean. Public `ask` still produces a fuzzy host truth.
    pub fn eval_with_carrier(&self, pred: &Expr, args: &[Expr]) -> Result<(Option<bool>, bool)> {
        match as_predicate(pred) {
            Some(PredRef::Builtin(p)) => {
                if USER_PREDS.read().expect("lock").contains(&p) {
                    if let Some(v) = user(pred, args, &self.assumptions)? {
                        return Ok((v, false));
                    }
                }
                if p.is_binary() {
                    return self.eval_binrel_with_carrier(p, args);
                }
                Ok((self.dispatch(p, args)?, false))
            }
            Some(_) => Ok((user(pred, args, &self.assumptions)?.flatten(), false)),
            None => Ok((None, false)),
        }
    }

    /// `AppliedPredicate._eval_ask(assumptions)` (and
    /// `AppliedBinaryRelation._eval_ask`).
    pub fn eval_ask(&self, applied: &Expr) -> Result<Option<bool>> {
        let (pred, args) = as_applied(applied).expect("an applied predicate");
        if let Some(PredRef::Builtin(p)) = as_predicate(pred) {
            if p.is_binary() && args.len() == 2 {
                return self.binrel_eval_ask(p, applied, args);
            }
        }
        self.eval(pred, args)
    }
}

/// The known facts as a CNF over bare predicate atoms.
pub(crate) fn known_cnf(ctx: &Context, which: Facts) -> Cnf {
    use Pred::{Invertible, Orthogonal, PositiveDefinite, RealElements, Unitary};
    let mut clauses: BTreeSet<_> = known_clauses(which)
        .iter()
        // Keep the public reference table intact, but do not use its two
        // invalid implications for inference. A complex orthogonal matrix
        // need not be unitary, and even a real reflection need not be PD.
        .filter(|c| {
            !(c.len() == 2
                && c.contains(&(Orthogonal, true))
                && (c.contains(&(Unitary, false)) || c.contains(&(PositiveDefinite, false))))
        })
        .map(|c| c.iter().map(|&(p, n)| (ctx.predicate(p), n)).collect())
        .collect();
    if which != Facts::Number {
        clauses.insert(
            [
                (ctx.predicate(Orthogonal), true),
                (ctx.predicate(Invertible), false),
            ]
            .into(),
        );
        clauses.insert(
            [
                (ctx.predicate(Orthogonal), true),
                (ctx.predicate(RealElements), true),
                (ctx.predicate(Unitary), false),
            ]
            .into(),
        );
    }
    Cnf { clauses }
}

/// `_extract_all_facts(assump, exprs)`: the clauses of unary predicates
/// applied to one of `exprs`, over the bare predicates.
pub fn extract_all_facts(assump: &Cnf, exprs: &[Expr]) -> Cnf {
    let mut facts = Cnf::default();
    'clauses: for clause in &assump.clauses {
        let mut args = BTreeSet::new();
        for (lit, neg) in clause {
            match as_applied(lit) {
                Some((f, a)) if a.len() == 1 && exprs.contains(&a[0]) => {
                    args.insert((f.clone(), *neg));
                }
                _ => continue 'clauses,
            }
        }
        if !args.is_empty() {
            facts.clauses.insert(args);
        }
    }
    facts
}

/// Project atomic clauses to the 1.14 shortcut's composite-expanded view.
/// Keep the SAT theory atomic (#27492): only this early-return policy needs
/// the expanded representation. Decline the shortcut on large distributions.
fn shortcut_facts(ctx: &Context, facts: &Cnf) -> Option<Cnf> {
    const LIMIT: usize = 256;
    let mut out = Cnf::default();
    let mut work = 0;
    for clause in &facts.clauses {
        let mut rows = vec![BTreeSet::new()];
        for (atom, negated) in clause {
            match as_predicate(atom) {
                Some(PredRef::Builtin(p)) if crate::predicate::composite(p).is_some() => {
                    let parts = crate::predicate::composite(p).unwrap();
                    if *negated {
                        work += rows.len() * parts.len();
                        if work > LIMIT {
                            return None;
                        }
                        rows = rows
                            .into_iter()
                            .flat_map(|row| {
                                parts.iter().map(move |&part| {
                                    let mut row = row.clone();
                                    row.insert((ctx.predicate(part), true));
                                    row
                                })
                            })
                            .collect();
                    } else {
                        for row in &mut rows {
                            row.extend(parts.iter().map(|&part| (ctx.predicate(part), false)));
                        }
                    }
                }
                _ => {
                    for row in &mut rows {
                        row.insert((atom.clone(), *negated));
                    }
                }
            }
        }
        out.clauses.extend(rows);
    }
    Some(out)
}

/// `_ask_single_fact(key, local_facts)`.
pub fn ask_single_fact(key: &Expr, local_facts: &Cnf) -> Option<bool> {
    if local_facts.clauses.is_empty() {
        return None;
    }
    let builtin = |e: &Expr| match as_predicate(e) {
        Some(PredRef::Builtin(p)) => Some(p),
        _ => None,
    };
    let key_p = builtin(key);
    // Queries involving orthogonality must use the corrected SAT theory,
    // not the precomputed implications of the compatibility table.
    if key_p == Some(Pred::Orthogonal)
        || local_facts.clauses.iter().any(|clause| {
            clause
                .iter()
                .any(|(atom, _)| builtin(atom) == Some(Pred::Orthogonal))
        })
    {
        return None;
    }
    if local_facts.clauses.len() == 1 {
        let cl = local_facts.clauses.iter().next().expect("one clause");
        if cl.len() == 1 {
            let (f, neg) = cl.iter().next().expect("one literal");
            let req: &[Pred] = key_p.and_then(lookup).map_or(&[], |(i, _)| i);
            if *neg && builtin(f).is_some_and(|p| req.contains(&p)) {
                // the prerequisite of proposition is rejected
                return Some(false);
            }
        }
    }
    for clause in &local_facts.clauses {
        if clause.len() == 1 {
            let (f, neg) = clause.iter().next().expect("one literal");
            if *neg {
                continue;
            }
            let Some((req, rej)) = builtin(f).and_then(lookup) else {
                continue;
            };
            let Some(k) = key_p else { continue };
            if req.contains(&k) {
                // assumption implies the proposition
                return Some(true);
            } else if rej.contains(&k) {
                // proposition rejects the assumption
                return Some(false);
            }
        }
    }
    None
}

/// Whether `e` is `true`.
pub(crate) fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait AskContext {
    /// `ask(proposition, assumptions, context)`, with `global` the global
    /// assumptions that nested queries use.
    fn ask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>>;
}

impl AskContext for crate::Context {
    fn ask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>> {
        self.check_all([proposition, assumptions])?;
        self.ask_in(proposition, assumptions, context, global)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait AskContextInternal {
    fn ask_in(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>>;
    /// `ask_in` without the memo: the predicate's known facts, its
    /// handlers, then the SAT solvers.
    fn ask_unmemoized(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>>;
}

impl AskContextInternal for crate::Context {
    fn ask_in(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>> {
        if as_predicate(proposition).is_some() || kind(proposition) != Kind::Boolean {
            return Err(Error::Type(
                "proposition must be a valid logical expression".into(),
            ));
        }
        if as_predicate(assumptions).is_some() || kind(assumptions) != Kind::Boolean {
            return Err(Error::Type(
                "assumptions must be a valid logical expression".into(),
            ));
        }

        // A built-in question (no user handler) is pure: see `memo`.
        let memoize = (as_applied_builtin(proposition).is_some()
            || matches!(proposition.node(), Node::Compound(k, _) if k.is_relational()))
            && !has_user_handlers();
        let level = || {
            crate::recursion::nested(|| {
                self.ask_unmemoized(proposition, assumptions, context, global)
            })?
        };
        // A question that nests too deep has no answer.
        crate::recursion::attempt(|| {
            if memoize {
                super::memo::memoized(self, proposition, assumptions, context, global, level)
            } else {
                level()
            }
        })
        .unwrap_or(Ok(None))
    }
    fn ask_unmemoized(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        global: &[Expr],
    ) -> Result<Option<bool>> {
        let (key, args): (Expr, Vec<Expr>) = match proposition.node() {
            Node::Compound(Compound::AppliedPredicate, a) => (a[0].clone(), a[1..].to_vec()),
            Node::Compound(k, a) if k.is_relational() => (
                self.predicate(Pred::of_relational(*k).expect("relational")),
                a.to_vec(),
            ),
            _ => (self.predicate(Pred::IsTrue), vec![proposition.clone()]),
        };

        // convert local and global assumptions to CNF
        let mut assump_cnf = self.assume_cnf(assumptions)?;
        assump_cnf.extend(&self.assume_cnf_all(context)?);

        // extract the relevant facts from assumptions with respect to args
        let local_facts = extract_all_facts(&assump_cnf, &args);

        // check the satisfiability of given assumptions
        if !local_facts.clauses.is_empty() {
            let consistent =
                super::memo::consistent(self, &local_facts, reference_active(), || {
                    let mut enc = (*super::memo::known(self, 4, || {
                        Encoded::from_cnf(&known_cnf(self, Facts::All))
                    }))
                    .clone();
                    enc.add_cnf(&local_facts);
                    #[cfg(any(test, feature = "shadow-reference"))]
                    if reference_active() {
                        return enc.satisfiable();
                    }
                    crate::dialect::consistent(&enc)
                });
            if !consistent {
                return Err(Error::InvalidArgument(format!(
                    "inconsistent assumptions {}",
                    crate::display::to_str(assumptions)
                )));
            }
        }

        // quick computation for single fact
        if let Some(r) =
            shortcut_facts(self, &local_facts).and_then(|facts| ask_single_fact(&key, &facts))
        {
            return Ok(Some(r));
        }

        // direct resolution method, no logic
        let asker = Asker {
            ctx: self,
            assumptions: assumptions.clone(),
            global,
            refined: Default::default(),
        };
        let applied = self.applied(&key, &args);
        if let Some(r) = asker.eval_ask(&applied)? {
            return Ok(Some(r));
        }

        // The public satask entry consumes the same dialect decision layer.
        if let Some(r) = self.satask(proposition, assumptions, context, true)? {
            return Ok(Some(r));
        }
        match self.lra_satask(proposition, assumptions, context) {
            Ok(r) => Ok(r),
            Err(bela_logic::lra::LraError::Unhandled(_)) => Ok(None),
            Err(bela_logic::lra::LraError::Other(e)) => Err(e),
        }
    }
}

/// Partition the consistency and recursive-answer caches in shadow tests.
#[cfg(any(test, feature = "shadow-reference"))]
pub(crate) use crate::shadow_reference::active as reference_active;

#[cfg(not(any(test, feature = "shadow-reference")))]
pub(crate) const fn reference_active() -> bool {
    false
}
