//! SymPy's (old-style) assumptions: three-valued facts such as `is_zero`,
//! `is_positive` or `is_integer`, deduced from per-class handlers and
//! SymPy's implication rules.
//!
//! [`ask`] is SymPy's `_ask`: it seeds the node's facts with its class
//! defaults, calls the handler for the requested fact (`_eval_is_<fact>`),
//! deduces everything that follows (`FactKB.deduce_all_facts`), and, if the
//! fact is still unknown, tries the handlers of related facts. Results are
//! cached on the node, so each fact is computed at most once per node.
//!
//! The rule tables in `rules.rs` are generated from SymPy. The handlers in
//! `handlers.rs` are ported from SymPy 1.14, Copyright (c) SymPy Development
//! Team, BSD-3-Clause.

mod closures;
mod commutativity;
mod fuzzy;
mod knowledge_base;
mod numeric_predicates;

pub(crate) use closures::closure_shared;
pub use closures::{class_closure, closure};
#[cfg(test)]
use closures::{closure_of, closure_unchecked};
use commutativity::commutative;
pub use commutativity::commutes;
pub use fuzzy::{fuzzy_and, fuzzy_group, fuzzy_not, fuzzy_or};
pub use numeric_predicates::{is_number, is_number_deep};

mod handlers;
mod monotonic;
pub mod rule_tables;
pub(crate) use monotonic::monotonic_sign;
mod rules;
mod structural;
#[cfg(test)]
mod structural_reference;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use rules::{BETA_RULES, BETA_TRIGGERS, IMPLICATIONS};
pub use rules::{Fact, NUM_FACTS, class_defaults};

use crate::expr::Expr;

// Each fact takes 2 bits of the node's cache: 0 = not computed yet,
// 1 = computed and unknown (None), 2 = false, 3 = true. Bit 63 marks that
// the class defaults have been loaded.
const SEEDED: u64 = 1 << 63;

fn get(bits: u64, f: Fact) -> Option<Option<bool>> {
    match (bits >> (2 * f as u32)) & 3 {
        0 => None,
        1 => Some(None),
        2 => Some(Some(false)),
        _ => Some(Some(true)),
    }
}

fn encode(v: Option<bool>) -> u64 {
    match v {
        None => 1,
        Some(false) => 2,
        Some(true) => 3,
    }
}

/// The per-node fact table of the SymPy dialect.
struct Kb<'a>(&'a AtomicU64);

type ClosedFacts = crate::Result<Vec<(Fact, bool)>>;
type SharedClosedFacts = crate::Result<Arc<[(Fact, bool)]>>;

/// The prefix of the error a contradiction among told facts raises (the
/// rest is SymPy's `InconsistentAssumptions` text).
pub const INCONSISTENT: &str = "inconsistent assumptions: ";

/// The class whose default assumptions apply to `e`.
fn class_of(e: &Expr) -> &str {
    crate::order::class_name(e)
}

/// `e.is_<fact>`.
/// The class's own `_eval_is_<fact>` of `e`: `None` when its class has
/// none, else its answer (possibly unknown).
pub fn eval_handler(e: &Expr, fact: Fact) -> Option<Option<bool>> {
    handlers::handler(e, fact)
}

#[inline]
pub fn ask(e: &Expr, fact: Fact) -> Option<bool> {
    if matches!(fact, Fact::Commutative | Fact::Rational | Fact::Irrational) {
        return ask_override(e, fact);
    }
    if let Some(value) = cached(e, fact) {
        return value;
    }
    ask_cold(e, fact)
}

#[inline]
fn cached(e: &Expr, fact: Fact) -> Option<Option<bool>> {
    // A seeded, computed fact is a nonrecursive leaf, including a cached
    // unknown. Avoid the stack-growth machinery, but never bypass an active
    // abort or the recursion-budget boundary. Misses retain the full guard.
    let bits = e.fact_cell().load(Ordering::Acquire);
    let encoded = (bits >> (2 * fact as u32)) & 3;
    if bits & SEEDED != 0 && encoded != 0 && crate::recursion::can_enter() {
        return Some((encoded & 2 != 0).then_some(encoded & 1 != 0));
    }
    None
}

// These facts can be shadowed by a class attribute. Resolve that override
// before consulting the cache; keep the extra checks off ordinary cache hits.
#[inline(never)]
fn ask_override(e: &Expr, fact: Fact) -> Option<bool> {
    // ExprCondPair shadows Tuple's unknown commutativity with a property
    // of its expression. This is not a fact in the pair's knowledge base.
    if fact == Fact::Commutative {
        if let Some(value) = e.assoc_commutative() {
            return value;
        }
        if let crate::expr::Node::Compound(crate::expr::Compound::ExprCondPair, args) = e.node() {
            return crate::recursion::nested_or(|| None, || ask(&args[0], fact));
        }
        // The instance slot of `AssocOp` and `Pow` (see `Kb::seed`).
        if matches!(
            e.node(),
            crate::expr::Node::Add(_) | crate::expr::Node::Mul(_) | crate::expr::Node::Pow(_)
        ) {
            if !e.maybe_nc() {
                return Some(true);
            }
            return crate::recursion::nested_or(|| None, || commutative(e).0);
        }
    }
    // Float explicitly shadows these two attributes with None. That class
    // attribute takes precedence over deductions in its instance knowledge
    // base, even for Float(0), whose integer/zero facts imply rationality.
    if matches!(fact, Fact::Rational | Fact::Irrational)
        && matches!(e.as_number(), Some(crate::Number::Float(_)))
    {
        return None;
    }
    if let Some(value) = cached(e, fact) {
        return value;
    }
    ask_cold(e, fact)
}

// Keep recursion machinery and its captured arguments out of the hot path.
#[inline(never)]
fn ask_cold(e: &Expr, fact: Fact) -> Option<bool> {
    // The answer is cached on the node, which both views share: deduce it
    // under SymPy's construction rules whichever profile asked.
    let _profile = crate::build::memo::profile::sympy();
    #[cfg(test)]
    if structural_reference::active() {
        return crate::recursion::light_or(|| None, || structural_reference::cold(e, fact));
    }
    let ask = |e: &Expr| {
        crate::ext::certified_sign::for_a_fact(|| {
            crate::recursion::light_or(|| None, || structural::cold(e, fact))
        })
    };
    if let Some(answer) = crate::recursion::attempt(|| ask(e)) {
        return answer;
    }
    // Too deep: from the inside out, each part finds the facts of its own
    // parts in the cache.
    for part in crate::traverse::post_order_objects(std::slice::from_ref(e)) {
        crate::recursion::attempt(|| ask(&part))?;
    }
    crate::recursion::attempt(|| ask(e)).flatten()
}

/// Compound nodes kept alive after their first fact query.
const RETAINED_LIMIT: usize = 4096;

/// A ring of the most recently first-queried compound nodes.
struct Retained {
    next: usize,
    ring: Vec<Expr>,
}

impl Drop for Retained {
    fn drop(&mut self) {
        crate::expr::drop_at_thread_exit(std::mem::take(&mut self.ring));
    }
}

thread_local! {
    /// SymPy's `cacheit` on `Add`/`Mul`/`Pow` construction keeps recent
    /// expressions, and with them their assumption caches, alive. Nodes
    /// die as soon as nothing holds them, and rebuilding one (as the sign
    /// handlers and pattern matching do many times over) would otherwise
    /// derive all of its facts again.
    static RETAINED: std::cell::RefCell<Retained> =
        const { std::cell::RefCell::new(Retained { next: 0, ring: Vec::new() }) };
}

fn retain_queried(e: &Expr) {
    if matches!(
        e.node(),
        crate::expr::Node::Symbol(_) | crate::expr::Node::Number(_)
    ) {
        return;
    }
    // The evicted node is dropped after the ring's borrow ends.
    let evicted = RETAINED.try_with(|r| {
        let r = &mut *r.borrow_mut();
        if r.ring.len() < RETAINED_LIMIT {
            r.ring.push(e.clone());
            None
        } else {
            let old = std::mem::replace(&mut r.ring[r.next], e.clone());
            r.next = (r.next + 1) % RETAINED_LIMIT;
            Some(old)
        }
    });
    drop(evicted);
}

/// Forget the retained nodes (part of `clear_cache`).
pub(crate) fn clear_retained() {
    let ring = RETAINED.with_borrow_mut(|r| {
        r.next = 0;
        std::mem::take(&mut r.ring)
    });
    drop(ring);
    monotonic::clear_dummies();
    handlers::clear_memo();
    crate::ext::certified_sign::clear_memo();
}

/// A view for querying the facts of an expression, one method per fact.
#[derive(Clone, Copy)]
pub struct Facts<'a>(&'a Expr);

/// The facts of `e`, computed on demand.
pub fn facts(e: &Expr) -> Facts<'_> {
    Facts(e)
}

macro_rules! fact_methods {
    ($($name:ident => $fact:ident),* $(,)?) => {
        impl Facts<'_> {
            $(
                pub fn $name(&self) -> Option<bool> {
                    ask(self.0, Fact::$fact)
                }
            )*
        }
    };
}

fact_methods!(
    algebraic => Algebraic,
    complex => Complex,
    composite => Composite,
    even => Even,
    extended_negative => ExtendedNegative,
    extended_nonnegative => ExtendedNonnegative,
    extended_nonpositive => ExtendedNonpositive,
    extended_nonzero => ExtendedNonzero,
    extended_positive => ExtendedPositive,
    extended_real => ExtendedReal,
    finite => Finite,
    imaginary => Imaginary,
    infinite => Infinite,
    integer => Integer,
    irrational => Irrational,
    negative => Negative,
    noninteger => Noninteger,
    nonnegative => Nonnegative,
    nonpositive => Nonpositive,
    nonzero => Nonzero,
    odd => Odd,
    positive => Positive,
    prime => Prime,
    rational => Rational,
    real => Real,
    transcendental => Transcendental,
    zero => Zero,
);

#[cfg(test)]
mod closure_cache_tests;

#[cfg(test)]
mod worklist_tests;

#[cfg(test)]
mod function_commutative_dispatch_tests;
