//! The old-style facts of the stats classes, as the knowledge base seeds
//! and asks them.

use super::{StatsClass, class_of};
use crate::expr::Expr;

/// The class assumptions of a stats node (its `default_assumptions` and
/// the commutativity SymPy gives it).
pub(crate) fn class_facts(c: StatsClass, args: &[Expr]) -> Vec<(crate::assume::Fact, bool)> {
    use crate::assume::{Fact, ask, class_closure};
    let mut facts = vec![];
    if c.is_random_symbol() {
        facts = class_closure(&[(Fact::Finite, true)]).unwrap_or_default();
        if c.is_matrix() {
            facts.push((Fact::Commutative, false));
        } else if let Some(v) = ask(&args[0], Fact::Commutative) {
            facts.push((Fact::Commutative, v));
        }
    } else if c.is_matrix() {
        facts.push((Fact::Commutative, false));
    } else if c == StatsClass::Probability {
        facts.push((Fact::Commutative, true));
    } else if matches!(
        c,
        StatsClass::Expectation | StatsClass::Variance | StatsClass::Covariance
    ) {
        if let Some(v) = ask(&args[0], Fact::Commutative) {
            facts.push((Fact::Commutative, v));
        }
    }
    facts
}

/// The `_eval_is_<fact>` handlers of the stats classes: a random symbol is
/// positive or an integer as its symbol is, and real when its symbol or
/// its space is.
pub(crate) fn fact_handler(
    c: StatsClass,
    args: &[Expr],
    f: crate::assume::Fact,
) -> Option<Option<bool>> {
    use crate::assume::{Fact, ask};
    if !c.is_random_symbol() {
        return None;
    }
    let sym = &args[0];
    match f {
        Fact::Positive => Some(ask(sym, Fact::Positive)),
        Fact::Integer => Some(ask(sym, Fact::Integer)),
        Fact::Real => {
            let ps = args.last()?;
            let ps_real = class_of(ps)
                .is_some_and(|p| p.is_continuous_pspace() || p.is_discrete_pspace())
                .then_some(true);
            Some(match ask(sym, Fact::Real) {
                Some(true) => Some(true),
                _ => ps_real,
            })
        }
        _ => None,
    }
}
