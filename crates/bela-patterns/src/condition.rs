//! Conditions on matches (`where=`): a symbolic condition whose pattern
//! variables are filled in from the bindings, or a caller callback. Only a
//! definitely true condition lets a match count.

use bela_core::{Compound, Expr, Node, Result, Special};

use crate::pattern::{Bindings, Pattern};
use crate::search::Restrictions;

/// A condition on the bindings of a match.
#[derive(Clone, Debug)]
pub enum Condition {
    /// A symbolic condition over the pattern variables (`0 < u`).
    Symbolic(Expr),
    /// A caller callback ([`Restrictions::condition`]) by number.
    Callback(usize),
}

/// The literal truth of a condition: true, false, and their `And`, `Or`
/// and `Not`; None when any part is undecided.
pub fn literal(e: &Expr) -> Option<bool> {
    match e.node() {
        Node::Special(Special::True) => Some(true),
        Node::Special(Special::False) => Some(false),
        Node::Compound(Compound::Not, args) if args.len() == 1 => literal(&args[0]).map(|b| !b),
        Node::Compound(Compound::And, args) => {
            let mut all = Some(true);
            for a in args.iter() {
                match literal(a) {
                    Some(false) => return Some(false),
                    Some(true) => {}
                    None => all = None,
                }
            }
            all
        }
        Node::Compound(Compound::Or, args) => {
            let mut any = Some(false);
            for a in args.iter() {
                match literal(a) {
                    Some(true) => return Some(true),
                    Some(false) => {}
                    None => any = None,
                }
            }
            any
        }
        _ => None,
    }
}

impl Condition {
    /// Whether the condition is definitely true for this match.
    pub fn holds(
        &self,
        matched: &Expr,
        bindings: &Bindings,
        hooks: &mut dyn Restrictions,
    ) -> Result<bool> {
        match self {
            Condition::Symbolic(c) => {
                let filled = Pattern::instantiate(c, bindings)?;
                Ok(hooks.decide(&filled)? == Some(true))
            }
            Condition::Callback(i) => hooks.condition(*i, matched, bindings),
        }
    }
}
