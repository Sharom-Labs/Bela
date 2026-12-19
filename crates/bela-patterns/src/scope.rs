//! Bound variables. A symbol written in a query, rule or replacement means
//! the free symbol of that name, so it must not be confused with the
//! variable of an integral, sum, product, limit, derivative, lambda or
//! set-builder that has the same name.
//!
//! A traversal *opens* each binder it enters: the bound variables become
//! fresh dummies, so nothing written by the caller can equal them. It then
//! works on the parts of the binder that are expressions (never on the
//! variables themselves) and *closes* the binder again, giving the
//! variables their names back. Where a replacement brought in a free
//! symbol of the same name, the variable keeps the dummy instead, as
//! `substitute` does for a lambda.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use bela_core::hash::ExprMap;
use bela_core::traverse::post_order;
use bela_core::{Error, Expr, Result, WildProperty};

use crate::checked::{Assumptions, Verdict};
use crate::pattern::Bindings;
use crate::search::Restrictions;

use bela_core::build::binder::replace;
pub(crate) use bela_core::build::binder::{
    binders_of, bound_names, fresh, rename_bound, rename_free,
};

pub use bela_core::build::binder::Opened;

/// The dummies that stand for bound variables during a traversal, and the
/// names the caller knows them by.
#[derive(Debug, Default)]
pub struct Scopes {
    names: RefCell<ExprMap<Expr>>,
}

/// The dummies shown by name in one callback.
pub struct Shown(ExprMap<Expr>);

impl Scopes {
    /// `e` opened, or None when its node binds nothing.
    pub fn open(&self, e: &Expr) -> Result<Option<Opened>> {
        let Some(opened) = Opened::open(e)? else {
            return Ok(None);
        };
        let mut names = self.names.borrow_mut();
        for (name, dummy) in opened.variables() {
            // The variable of a binder inside an opened one can itself be a
            // dummy (both were named x): show the name.
            let shown = names.get(name).unwrap_or(name).clone();
            names.insert(dummy.clone(), shown);
        }
        Ok(Some(opened))
    }

    /// `opened` with its parts replaced.
    pub fn close(&self, opened: Opened, parts: Vec<Expr>) -> Result<Expr> {
        let dummies: Vec<Expr> = opened.variables().map(|(_, d)| d.clone()).collect();
        let closed = opened.close(parts, &self.names.borrow())?;
        let mut names = self.names.borrow_mut();
        for d in &dummies {
            names.remove(d);
        }
        Ok(closed)
    }

    /// Whether `e` is a bound variable of a binder being worked on.
    pub fn is_bound(&self, e: &Expr) -> bool {
        self.names.borrow().contains_key(e)
    }

    /// The name of a bound variable.
    pub(crate) fn name(&self, e: &Expr) -> Option<Expr> {
        self.names.borrow().get(e).cloned()
    }

    /// How to show `e` to a callback: bound variables by name, except one
    /// whose name `e` also contains with another meaning.
    pub fn shown(&self, e: &Expr) -> Shown {
        let names = self.names.borrow();
        let mut map = ExprMap::default();
        if !names.is_empty() {
            let nodes = post_order(std::slice::from_ref(e));
            let meanings = |name: &Expr| {
                nodes
                    .iter()
                    .filter(|n| *n == name || names.get(*n) == Some(name))
                    .count()
            };
            for n in &nodes {
                if let Some(name) = names.get(n)
                    && meanings(name) == 1
                {
                    map.insert(n.clone(), name.clone());
                }
            }
        }
        Shown(map)
    }

    /// `e` as a callback sees it.
    pub fn show(&self, e: &Expr) -> Result<Expr> {
        self.shown(e).show(e)
    }
}

impl Shown {
    pub fn show(&self, e: &Expr) -> Result<Expr> {
        replace(e, &self.0)
    }

    /// A callback's answer, the names it was shown meaning the bound
    /// variables again.
    pub fn hide(&self, e: &Expr) -> Result<Expr> {
        let back = self
            .0
            .iter()
            .map(|(dummy, name)| (name.clone(), dummy.clone()))
            .collect();
        rename_free(e, &back)
    }
}

/// Where a pass tries its rewrite: on a node after its arguments
/// (`Postorder`, the default) or before them (`Preorder`, where a replaced
/// node is not descended into).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Preorder,
    Postorder,
}

/// What a pass does at each distinct subexpression.
pub trait Rewriter<E> {
    /// Whether to go into `e` at all (its binder, if any, being opened).
    fn enter(&mut self, e: &Expr, binds: bool) -> std::result::Result<bool, E>;
    /// The replacement of `e`, if any.
    fn rewrite(&mut self, e: &Expr) -> std::result::Result<Option<Expr>, E>;
    /// `e` with new arguments.
    fn rebuild(&mut self, e: &Expr, args: Vec<Expr>) -> std::result::Result<Expr, E>;
}

/// One pass of `rewriter` over the distinct subexpressions of `root`, the
/// variables of binders excepted.
pub fn pass<E: From<Error>>(
    root: &Expr,
    order: Order,
    scopes: &Scopes,
    rewriter: &mut dyn Rewriter<E>,
) -> std::result::Result<Expr, E> {
    // A variable (`f(t)` in `Derivative(L, f(t))`) is gone into but not
    // itself replaced, so its result is kept apart: the key's flag.
    enum Step {
        Enter((Expr, bool)),
        Leave((Expr, bool), Option<Opened>),
    }
    fn places(e: &Expr, opened: Option<&Opened>) -> Vec<(Expr, bool)> {
        match opened {
            Some(opened) => opened.places().collect(),
            None => e.args().iter().map(|x| (x.clone(), false)).collect(),
        }
    }
    let mut done = HashMap::<(Expr, bool), Expr>::new();
    let mut stack = vec![Step::Enter((root.clone(), false))];
    while let Some(step) = stack.pop() {
        let key = match step {
            Step::Enter(key) => key,
            Step::Leave(key, opened) => {
                let (e, variable) = &key;
                let parts: Vec<Expr> = places(e, opened.as_ref())
                    .iter()
                    .map(|x| done[x].clone())
                    .collect();
                let rebuilt = match opened {
                    Some(opened) => scopes.close(opened, parts)?,
                    None if parts.as_slice() == e.args() => e.clone(),
                    None => rewriter.rebuild(e, parts)?,
                };
                let result = if order == Order::Postorder && !variable {
                    rewriter.rewrite(&rebuilt)?.unwrap_or(rebuilt)
                } else {
                    rebuilt
                };
                done.insert(key, result);
                continue;
            }
        };
        if done.contains_key(&key) {
            continue;
        }
        let (e, variable) = &key;
        if order == Order::Preorder
            && !variable
            && let Some(result) = rewriter.rewrite(e)?
        {
            done.insert(key, result);
            continue;
        }
        let opened = scopes.open(e)?;
        if !rewriter.enter(e, opened.is_some())? {
            let same = e.clone();
            done.insert(key, same);
            continue;
        }
        let below = places(e, opened.as_ref());
        stack.push(Step::Leave(key, opened));
        for x in below.into_iter().rev() {
            if !done.contains_key(&x) {
                stack.push(Step::Enter(x));
            }
        }
    }
    Ok(done[&(root.clone(), false)].clone())
}

/// The places of `root` where a pattern can match: its distinct
/// subexpressions in preorder of first occurrence, the variables of binders
/// excepted.
pub fn places(root: &Expr, scopes: &Scopes) -> Result<Vec<Expr>> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let mut stack = vec![(root.clone(), false)];
    while let Some(key) = stack.pop() {
        if !seen.insert(key.clone()) {
            continue;
        }
        let (e, variable) = key;
        match scopes.open(&e)? {
            Some(opened) => stack.extend(opened.places().rev()),
            None => stack.extend(e.args().iter().rev().map(|x| (x.clone(), false))),
        }
        if !variable {
            out.push(e);
        }
    }
    Ok(out)
}

/// A caller's hooks during a traversal: callbacks see bound variables by
/// name, and the names in their answers mean the bound variables again.
/// Conditions and proofs of the engine see the dummies, which are not the
/// free symbols of the same name.
pub struct ScopedHooks<'a> {
    inner: &'a mut dyn Restrictions,
    scopes: &'a Scopes,
}

impl<'a> ScopedHooks<'a> {
    pub fn new(inner: &'a mut dyn Restrictions, scopes: &'a Scopes) -> Self {
        ScopedHooks { inner, scopes }
    }
}

impl Shown {
    /// The bindings of a match as a callback sees them.
    pub fn bindings(&self, bindings: &Bindings) -> Result<Bindings> {
        let mut out = bindings.clone();
        for b in out.iter_mut() {
            b.value = self.show(&b.value)?;
        }
        Ok(out)
    }
}

impl Restrictions for ScopedHooks<'_> {
    fn admits(
        &mut self,
        variable: &Expr,
        property: &dyn WildProperty,
        value: &Expr,
    ) -> Result<bool> {
        let shown = self.scopes.show(value)?;
        self.inner.admits(variable, property, &shown)
    }

    fn call(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<Expr> {
        let shown = self.scopes.shown(matched);
        let (node, bindings) = (shown.show(matched)?, shown.bindings(bindings)?);
        shown.hide(&self.inner.call(callback, &node, &bindings)?)
    }

    fn condition(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<bool> {
        let shown = self.scopes.shown(matched);
        let (node, bindings) = (shown.show(matched)?, shown.bindings(bindings)?);
        self.inner.condition(callback, &node, &bindings)
    }

    fn decide(&mut self, condition: &Expr) -> Result<Option<bool>> {
        self.inner.decide(condition)
    }

    fn prove(&mut self, subject: &Expr, rewritten: &Expr, given: &Assumptions) -> Result<Verdict> {
        self.inner.prove(subject, rewritten, given)
    }
}
