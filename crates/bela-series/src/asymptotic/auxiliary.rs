//! The auxiliary variables of the limit and series algorithms.
//!
//! A step such as Gruntz's `w` needs a variable that its expression doesn't
//! have. Numbering a new Dummy for each step makes the same subproblem look
//! different every time it comes up, so that nothing is found in the memo and
//! the work doubles with each level of nesting. A step gives its variable back
//! here when it is done, and the next one that needs such a variable takes it.

use crate::assume::Fact;
use crate::expr::{Context, Expr};
use std::cell::RefCell;
use std::ops::Deref;

struct Entry {
    symbol: Expr,
    name: Option<&'static str>,
    given: Vec<(Fact, bool)>,
    taken: bool,
}

thread_local! {
    static KNOWN: RefCell<Vec<Entry>> = const { RefCell::new(vec![]) };
}

/// A Dummy that no other step uses until this one is dropped.
#[derive(Debug)]
pub(crate) struct Auxiliary(Expr);

impl Auxiliary {
    /// Never use this variable again: something outside of the step has it.
    pub(crate) fn retire(&self) {
        KNOWN.with_borrow_mut(|known| known.retain(|k| k.symbol != self.0));
    }
}

impl Deref for Auxiliary {
    type Target = Expr;
    fn deref(&self) -> &Expr {
        &self.0
    }
}

impl Drop for Auxiliary {
    fn drop(&mut self) {
        KNOWN.with_borrow_mut(|known| {
            if let Some(entry) = known.iter_mut().find(|k| k.symbol == self.0) {
                entry.taken = false;
            }
        });
    }
}

/// A Dummy that doesn't occur in `within`.
pub(crate) fn auxiliary(
    c: &Context,
    name: Option<&'static str>,
    given: &[(Fact, bool)],
    within: &[&Expr],
) -> Auxiliary {
    let fits = |k: &Entry| {
        !k.taken
            && k.name == name
            && k.given == given
            && k.symbol.context().ptr_eq(c)
            && !within.iter().any(|e| c.free_symbols(e).contains(&k.symbol))
    };
    let known = KNOWN.with_borrow_mut(|known| {
        let entry = known.iter_mut().find(|k| fits(k))?;
        entry.taken = true;
        Some(entry.symbol.clone())
    });
    Auxiliary(known.unwrap_or_else(|| {
        let symbol = c.new_dummy(name, given);
        KNOWN.with_borrow_mut(|known| {
            known.push(Entry {
                symbol: symbol.clone(),
                name,
                given: given.to_vec(),
                taken: true,
            });
        });
        symbol
    }))
}

/// A Dummy that doesn't occur in `within`. An outer step may be using the same
/// one, so that the result of this step mustn't have it.
pub(crate) fn inner_variable(
    c: &Context,
    name: Option<&'static str>,
    given: &[(Fact, bool)],
    within: &[&Expr],
) -> Expr {
    let known = KNOWN.with_borrow(|known| {
        let fits = |k: &&Entry| {
            k.name == name
                && k.given == given
                && k.symbol.context().ptr_eq(c)
                && !within.iter().any(|e| c.free_symbols(e).contains(&k.symbol))
        };
        known.iter().find(fits).map(|k| k.symbol.clone())
    });
    // Never taken: only this function gives out variables of this name.
    known.unwrap_or_else(|| auxiliary(c, name, given, within).clone())
}

/// The first variable like the auxiliary `z` that isn't in `within`, or `z`
/// itself. It stands for `z` in the memo: a nested step has another variable
/// at each depth, and its result doesn't have the variable.
pub(crate) fn representative(within: &[&Expr], z: &Expr) -> Option<Expr> {
    KNOWN.with_borrow(|known| {
        let own = known.iter().find(|k| k.symbol == *z)?;
        let alike = known
            .iter()
            .filter(|k| k.name == own.name && k.given == own.given && k.symbol.same_context(z));
        let mut alike = alike.map(|k| &k.symbol);
        let c = z.context();
        let occurs = |s| within.iter().any(|e| c.free_symbols(e).contains(s));
        alike.find(|s| *s == z || !occurs(*s)).cloned()
    })
}

/// Forget the variables that no step uses.
pub(crate) fn clear() {
    KNOWN.with_borrow_mut(|known| known.retain(|k| k.taken));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variable_is_used_again_after_its_step_only() {
        let c = Context::new();
        let given = [(Fact::Positive, true)];
        let x = c.symbol("x");
        let take = |within: &Expr| auxiliary(&c, Some("t"), &given, &[within]);
        let first = take(&x);
        let second = take(&x);
        assert_ne!(*first, *second);
        let again = (*first).clone();
        drop(first);
        assert_eq!(*take(&x), again);
        // Not where the expression has it, nor after it left the step.
        assert_ne!(*take(&again), again);
        let kept = take(&x);
        kept.retire();
        drop(kept);
        assert_ne!(*take(&x), again);
    }

    #[test]
    fn nested_steps_have_one_representative() {
        let c = Context::new();
        let x = c.symbol("x");
        let [a, b] = [(); 2].map(|()| auxiliary(&c, Some("z"), &[], &[&x]));
        assert_eq!(representative(&[&x], &b), Some((*a).clone()));
        assert_eq!(representative(&[&a], &b), Some((*b).clone()));
        assert_eq!(representative(&[&x], &x), None);
    }
}
