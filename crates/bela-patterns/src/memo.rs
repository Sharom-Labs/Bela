//! Pure callbacks: a caller's replacement functions and conditions are
//! called once per distinct match (the matched node and its bindings), not
//! once per occurrence, so shared subexpressions stay fast. The functions
//! must be pure. Design: docs/design/native-api-and-dialects.md,
//! "Replacement functions are pure".

use std::collections::HashMap;

use bela_core::hash::ExprMap;
use bela_core::{Expr, Result, WildProperty};

use crate::checked::{Assumptions, Verdict};
use crate::pattern::Bindings;
use crate::search::Restrictions;

type Key = (usize, Expr, Bindings);

/// Restrictions that remember callback results and decisions.
pub struct Memo<'a, R: Restrictions + ?Sized> {
    inner: &'a mut R,
    calls: HashMap<Key, Expr>,
    conditions: HashMap<Key, bool>,
    decisions: ExprMap<Option<bool>>,
}

impl<'a, R: Restrictions + ?Sized> Memo<'a, R> {
    pub fn new(inner: &'a mut R) -> Self {
        Memo {
            inner,
            calls: HashMap::new(),
            conditions: HashMap::new(),
            decisions: ExprMap::default(),
        }
    }
}

impl<R: Restrictions + ?Sized> Restrictions for Memo<'_, R> {
    fn admits(
        &mut self,
        variable: &Expr,
        property: &dyn WildProperty,
        value: &Expr,
    ) -> Result<bool> {
        self.inner.admits(variable, property, value)
    }

    fn call(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<Expr> {
        let key = (callback, matched.clone(), bindings.clone());
        if let Some(done) = self.calls.get(&key) {
            return Ok(done.clone());
        }
        let value = self.inner.call(callback, matched, bindings)?;
        self.calls.insert(key, value.clone());
        Ok(value)
    }

    fn condition(&mut self, callback: usize, matched: &Expr, bindings: &Bindings) -> Result<bool> {
        let key = (callback, matched.clone(), bindings.clone());
        if let Some(&done) = self.conditions.get(&key) {
            return Ok(done);
        }
        let value = self.inner.condition(callback, matched, bindings)?;
        self.conditions.insert(key, value);
        Ok(value)
    }

    fn decide(&mut self, condition: &Expr) -> Result<Option<bool>> {
        if let Some(&done) = self.decisions.get(condition) {
            return Ok(done);
        }
        let value = self.inner.decide(condition)?;
        self.decisions.insert(condition.clone(), value);
        Ok(value)
    }

    fn prove(&mut self, subject: &Expr, rewritten: &Expr, given: &Assumptions) -> Result<Verdict> {
        self.inner.prove(subject, rewritten, given)
    }
}
