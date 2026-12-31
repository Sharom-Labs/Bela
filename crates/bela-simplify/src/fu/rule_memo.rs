//! A rule of `fu` applied bottom-up, remembering its results from one call to
//! the next.
//!
//! `trigsimp` tries every rule at each subexpression, and a rule walks down
//! all of it. In a deep expression most of what a rule meets was there one
//! level below. Small walks don't look anything up.

use super::FuContextInternal;
use crate::Result;
use crate::build::memo::{Memo, clear, memoized_if};
use crate::expr::{Context, Expr, dummy_count};
use crate::order::sympy_args;
use crate::per_node::PerNode;

/// A rule and the parameters that its results depend on.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) struct Rule(pub(crate) &'static str, pub(crate) i64, pub(crate) bool);

thread_local! {
    static RESULTS: Memo<Rule, Result<Expr>> = Memo::default();
}

/// Results kept before the memo is emptied.
const LIMIT: usize = 1 << 14;

/// The nodes a walk visits before it looks up results.
const FREE_VISITS: u32 = 16;

/// Empty the memo.
pub(crate) fn clear_memo() {
    clear(&RESULTS);
}

struct Walk<'a> {
    c: &'a Context,
    rule: Rule,
    f: &'a mut dyn FnMut(&Expr) -> Result<Expr>,
    visits: u32,
    known: PerNode<Expr>,
}

impl Walk<'_> {
    fn go(&mut self, e: &Expr) -> Result<Expr> {
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        crate::recursion::go_on()?;
        if self.visits < FREE_VISITS {
            self.visits += 1;
            return self.apply(e);
        }
        if let Some(done) = self.known.get(e) {
            return Ok(done);
        }
        let dummies = dummy_count();
        let (c, rule) = (self.c, self.rule);
        let result = memoized_if(
            &RESULTS,
            LIMIT,
            c,
            e,
            rule,
            || self.apply(e),
            |r| r.is_ok() && dummy_count() == dummies,
        )?;
        self.known.keep_pure(e, &result, dummies);
        Ok(result)
    }

    fn apply(&mut self, e: &Expr) -> Result<Expr> {
        let args = sympy_args(e);
        let mut new = Vec::with_capacity(args.len());
        for a in &args {
            new.push(self.go(a)?);
        }
        if new == args {
            (self.f)(e)
        } else {
            let e = self.c.rebuild(e.node(), new)?;
            (self.f)(&e)
        }
    }
}

pub(crate) trait RuleMemoContext {
    /// `bottom_up(e, f)` for the rule `f`, whose value depends on nothing but
    /// `rule` and the node it is given.
    fn bu_rule(
        &self,
        rule: Rule,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr>;
}

impl RuleMemoContext for Context {
    fn bu_rule(
        &self,
        rule: Rule,
        e: &Expr,
        f: &mut dyn FnMut(&Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        if crate::pure::verifying() {
            return self.bu(e, f);
        }
        let mut walk = Walk {
            c: self,
            rule,
            f,
            visits: 0,
            known: PerNode::default(),
        };
        walk.go(e)
    }
}
