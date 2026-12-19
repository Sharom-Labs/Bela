//! `Basic.subs(pairs, simultaneous=True)`: protect bound derivative variables
//! with multiplicative placeholders before replacing all points at once.

use super::super::binder::Replacements;
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// The second half of a simultaneous substitution: the placeholder a step
/// put in for each `old` replaced by its value, free occurrences of `old`
/// having become it. Scopes are kept apart here, as only now the values'
/// symbols enter them.
#[derive(Default)]
pub struct Placeholders(Replacements);

impl Placeholders {
    /// `placeholder` stands for `new` in the place of `old` (None when that
    /// is not an expression).
    pub fn insert(&mut self, placeholder: Expr, new: Expr, old: Option<&Expr>) {
        self.0.insert_for(placeholder, new, old);
    }

    /// `e` with the values put in. With `user`, a function class held as an
    /// argument raises, as from `Basic.subs`.
    pub fn release(self, e: &Expr, user: bool) -> Result<Expr> {
        crate::subs::replace_scoped(e, self.0, user)
    }
}

impl Context {
    pub fn subs_simultaneous_pairs(&self, e: &Expr, pairs: &[(Expr, Expr)]) -> Result<Expr> {
        self.check(e)?;
        self.check_all(pairs.iter().flat_map(|(old, new)| [old, new]))?;
        let pairs: Vec<_> = pairs.iter().filter(|(old, new)| old != new).collect();
        if pairs.is_empty() {
            return Ok(e.clone());
        }
        let m = self.dummy(Some("subs_m"), &[], None)?;
        let mut placeholders = Placeholders::default();
        let mut result = e.clone();
        let was_pending = crate::build::deferred_error_pending();
        for (old, new) in pairs {
            let commutative = ask(new, Fact::Commutative).unwrap_or(true);
            let d = self.dummy(Some("subs_d"), &[(Fact::Commutative, commutative)], None)?;
            result = self.subs_hack2(&result, old, &self.mul_(vec![d.clone(), m.clone()]))?;
            // A step that raised (a Piecewise whose canonical conditions
            // keep changing recurses until RecursionError) ends `subs`
            // there, before the final xreplace.
            if !was_pending
                && crate::build::deferred_error_pending()
                && let Some(error) = crate::build::take_deferred_error()
            {
                return Err(error);
            }
            placeholders.insert(d, new.clone(), Some(old));
        }
        placeholders.insert(m, self.one(), None);
        placeholders.release(&result, false)
    }
}
