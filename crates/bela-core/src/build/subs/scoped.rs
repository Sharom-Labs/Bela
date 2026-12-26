//! `subs` where a node binds variables: what is in the scope of a variable
//! is left alone when the variable hides it, and a replacement is never
//! captured.

use std::rc::Rc;

use super::binder::{self, Binder, Replaced};
use super::{State, Symbols};
use crate::Result;
use crate::expr::{Compound, Context, Expr, Node, Special};

impl State {
    /// `old -> new` as binders see it. A product substitutes the opposites
    /// in between, so the pair can change.
    fn replaced(&mut self, old: &Expr, new: &Expr) -> Rc<Replaced> {
        match &self.replaced {
            Some(known) if known.is(old, new) => known.clone(),
            _ => {
                let replaced = Rc::new(Replaced::new(old, new));
                self.replaced = Some(replaced.clone());
                replaced
            }
        }
    }
}

impl Context {
    /// `e` with the variables of its own node renamed that `new` would be
    /// captured by, and their new names, or None when it can stay as it is.
    pub(super) fn subs_apart(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<(Expr, Vec<Expr>)>> {
        if !binder::may_bind(e) || st.symbols == Symbols::InPlace {
            return Ok(None);
        }
        // A class with its own `_eval_subs` takes care of its variables.
        if matches!(e.node(), Node::Opaque(c, _) if c.has(crate::opaque::hooks::SUBS)) {
            return Ok(None);
        }
        st.replaced(old, new).apart(e, &st.around)
    }

    /// `subs` in the parts of a binder that its variables don't hide `old`
    /// from, or None when `e`'s node binds nothing.
    pub(super) fn scoped_subs(
        &self,
        e: &Expr,
        old: &Expr,
        new: &Expr,
        st: &mut State,
    ) -> Result<Option<Expr>> {
        let Some(binder) = Binder::of(e)? else {
            return Ok(None);
        };
        let replaced = st.replaced(old, new);
        let hides: Vec<bool> = (binder.names.iter())
            .map(|n| replaced.hidden_by(&n.symbol))
            .collect();
        let mut changes = Vec::new();
        for part in &binder.parts {
            if part.scope.iter().any(|&i| hides[i]) {
                continue;
            }
            let before = binder.at(e.args(), part.place);
            let after = self.subs_rec(before, old, new, st)?;
            // The condition is visited before the base. A false predicate
            // makes the set empty regardless of how the base specializes.
            if matches!(e.node(), Node::Compound(Compound::ConditionSet, _))
                && matches!(part.place, binder::Place::Arg(1))
                && matches!(after.node(), Node::Special(Special::False))
            {
                return Ok(Some(self.empty_set()));
            }
            if !crate::build::same_form(&after, before) {
                changes.push((part.place, after));
            }
        }
        if changes.is_empty() {
            return Ok(Some(e.clone()));
        }
        let args = binder::put(e.args(), changes.into_iter())?;
        self.rebuild_substituted(e, args).map(Some)
    }
}
