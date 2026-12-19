//! `sympy/assumptions/satask.py`: `ask` by satisfiability, over the known
//! facts of every expression the query mentions and the class facts of
//! their subexpressions.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::BTreeSet;

use super::ask::known_cnf;
use super::cnf::{Cnf, Encoded};
use super::facts::Facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Node, Special};
use crate::kind::{Kind, kind};
use crate::predicate::as_applied;

/// `find_symbols(pred)`: the symbols in `pred`.
fn find_symbols(e: &Expr) -> BTreeSet<Expr> {
    crate::traverse::post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(|x| matches!(x.node(), Node::Symbol(_)))
        .collect()
}

fn find_symbols_cnf(c: &Cnf) -> BTreeSet<Expr> {
    c.all_predicates().iter().flat_map(find_symbols).collect()
}

fn is_tf(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True | Special::False))
}

/// `extract_predargs(proposition, assumptions, context)`: the arguments of
/// the predicates of the proposition, and of the assumptions that share
/// symbols with it (transitively).
pub fn extract_predargs(proposition: &Cnf, assumptions: &Cnf, context: &Cnf) -> BTreeSet<Expr> {
    let mut req_keys = find_symbols_cnf(proposition);
    let mut keys = proposition.all_predicates();
    let mut lkeys = assumptions.all_predicates();
    lkeys.extend(context.all_predicates());
    lkeys.retain(|l| !is_tf(l));

    loop {
        let mut tmp = BTreeSet::new();
        for l in &lkeys {
            let syms = find_symbols(l);
            if !syms.is_disjoint(&req_keys) {
                tmp.extend(syms);
            }
        }
        let new: BTreeSet<Expr> = tmp.difference(&req_keys).cloned().collect();
        if new.is_empty() {
            break;
        }
        req_keys.extend(new);
    }
    for l in &lkeys {
        if !find_symbols(l).is_disjoint(&req_keys) {
            keys.insert(l.clone());
        }
    }

    let mut exprs = BTreeSet::new();
    for key in keys {
        match as_applied(&key) {
            Some((_, args)) => exprs.extend(args.iter().cloned()),
            None => {
                exprs.insert(key);
            }
        }
    }
    exprs
}

/// `check_satisfiability(prop, _prop, factbase)`.
pub fn check_satisfiability(prop: &Cnf, nprop: &Cnf, factbase: &Encoded) -> Result<Option<bool>> {
    crate::dialect::decide(factbase.clone(), prop, nprop)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SataskContext {
    /// `get_relevant_clsfacts(exprs, relevant_facts)`.
    fn relevant_clsfacts(
        &self,
        exprs: &BTreeSet<Expr>,
        relevant: &mut Cnf,
    ) -> Result<BTreeSet<Expr>>;
    /// `get_all_relevant_facts(proposition, assumptions, context,
    /// use_known_facts, iterations=oo)`.
    fn all_relevant_facts(
        &self,
        proposition: &Cnf,
        assumptions: &Cnf,
        context: &Cnf,
        use_known_facts: bool,
    ) -> Result<Encoded>;
    /// The same expansion with a post-step iteration limit. Zero still runs
    /// one step, matching the public algorithm; None runs to a fixed point.
    fn all_relevant_facts_bounded(
        &self,
        proposition: &Cnf,
        assumptions: &Cnf,
        context: &Cnf,
        use_known_facts: bool,
        iterations: Option<usize>,
    ) -> Result<Encoded>;
    /// `satask(proposition, assumptions, context, use_known_facts)`.
    fn satask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        use_known_facts: bool,
    ) -> Result<Option<bool>>;
}

/// Prepare both polarities and the dialect's admitted premises. This is
/// translation, not a call to either decision engine.
pub(crate) fn prepare(
    ctx: &Context,
    proposition: &Expr,
    assumptions: &Expr,
    context: &[Expr],
    use_known_facts: bool,
) -> Result<(Cnf, Cnf, Encoded)> {
    let props = ctx.assume_cnf(proposition)?;
    let nprops = ctx.assume_cnf(&ctx.not(proposition)?)?;
    let assumptions = ctx.assume_cnf(assumptions)?;
    let context_cnf = ctx.assume_cnf_all(context)?;
    let mut base = ctx.all_relevant_facts(&props, &assumptions, &context_cnf, use_known_facts)?;
    base.add_cnf(&assumptions);
    base.add_cnf(&context_cnf);
    Ok((props, nprops, base))
}

impl SataskContext for crate::Context {
    fn relevant_clsfacts(
        &self,
        exprs: &BTreeSet<Expr>,
        relevant: &mut Cnf,
    ) -> Result<BTreeSet<Expr>> {
        let mut newexprs = BTreeSet::new();
        for e in exprs {
            let facts = super::memo::clsfacts(self, e, || {
                let (mut cnf, mut args) = (Cnf::default(), BTreeSet::new());
                for fact in self.class_facts(e)? {
                    let newfact = self.assume_cnf(&fact)?;
                    for key in newfact.all_predicates() {
                        if let Some((_, a)) = as_applied(&key) {
                            args.extend(a.iter().cloned());
                        }
                    }
                    cnf.extend(&newfact);
                }
                Ok((cnf, args))
            })?;
            newexprs.extend(facts.1.iter().cloned());
            relevant.extend(&facts.0);
        }
        Ok(newexprs.difference(exprs).cloned().collect())
    }
    fn all_relevant_facts(
        &self,
        proposition: &Cnf,
        assumptions: &Cnf,
        context: &Cnf,
        use_known_facts: bool,
    ) -> Result<Encoded> {
        self.all_relevant_facts_bounded(proposition, assumptions, context, use_known_facts, None)
    }
    fn all_relevant_facts_bounded(
        &self,
        proposition: &Cnf,
        assumptions: &Cnf,
        context: &Cnf,
        use_known_facts: bool,
        iterations: Option<usize>,
    ) -> Result<Encoded> {
        // The relevant facts may introduce new keys (Q.zero(x*y) introduces
        // Q.zero(x) and Q.zero(y)): repeat until there are no new ones.
        let mut relevant = Cnf::default();
        let mut all_exprs: BTreeSet<Expr> = BTreeSet::new();
        let mut exprs = extract_predargs(proposition, assumptions, context);
        let mut steps = 0_usize;
        loop {
            all_exprs.extend(exprs.iter().cloned());
            exprs = self.relevant_clsfacts(&exprs, &mut relevant)?;
            steps = steps.saturating_add(1);
            if iterations.is_some_and(|limit| steps >= limit) || exprs.is_empty() {
                break;
            }
        }

        let mut enc = Encoded::default();
        if use_known_facts {
            let matrix = all_exprs.iter().any(|e| kind(e) == Kind::Matrix);
            let number = all_exprs
                .iter()
                .any(|e| matches!(kind(e), Kind::Number | Kind::Undefined));
            let kf = super::memo::known(self, u8::from(matrix) | u8::from(number) << 1, || {
                let mut known = Cnf::default();
                if matrix {
                    known.extend(&known_cnf(self, Facts::Matrix));
                }
                if number {
                    known.extend(&known_cnf(self, Facts::Number));
                }
                Encoded::from_cnf(&known)
            });
            for e in &all_exprs {
                let base = enc.symbols.len() as i64;
                for p in &kf.symbols {
                    enc.var(&self.applied(p, std::slice::from_ref(e)));
                }
                for clause in &kf.data {
                    let shifted = clause
                        .iter()
                        .map(|&l| if l > 0 { l + base } else { l - base })
                        .collect();
                    enc.data.push(shifted);
                }
            }
        } else {
            // SymPy decomposes composite predicates while building each CNF;
            // bela defines them as theory clauses instead (with the known
            // facts above), so add just the definitions here.
            for e in &all_exprs {
                relevant.extend(&self.assume_cnf(&self.composite_definitions(e)?)?);
            }
        }
        enc.add_cnf(&relevant);
        Ok(enc)
    }
    fn satask(
        &self,
        proposition: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        use_known_facts: bool,
    ) -> Result<Option<bool>> {
        let (props, nprops, base) =
            prepare(self, proposition, assumptions, context, use_known_facts)?;
        #[cfg(any(test, feature = "shadow-reference"))]
        if crate::shadow_reference::active() {
            return crate::shadow_reference::check_satisfiability(&props, &nprops, &base);
        }
        crate::dialect::decide(base, &props, &nprops)
    }
}

#[cfg(test)]
#[path = "satask/expansion_tests.rs"]
mod expansion_tests;
