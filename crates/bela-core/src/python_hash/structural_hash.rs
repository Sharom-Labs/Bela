//! Basic's hashable contents for the structural set dispatchers.
use super::atomic_hash::{atomic_hash, fixed_seed_str_hash, string, tuple};
use crate::hash::MixBuildHasher;
use crate::{Compound, Expr, Node, Special};

/// Hashes by node identity (equal nodes can differ in visible details).
#[derive(Default)]
pub struct HashMemo {
    fixed: bool,
    hashes: std::collections::HashMap<usize, Option<u64>, MixBuildHasher>,
    /// The nodes hashed, kept alive (so that no other node takes their
    /// identity) when the memo outlives the root of one walk.
    alive: Option<Vec<Expr>>,
    /// The hashes of dummies whose numbers differ from process to process.
    dummies: Option<std::collections::HashMap<usize, u64, MixBuildHasher>>,
}

impl HashMemo {
    /// A memo for many calls of [`structural_hash_with`], which then hashes as
    /// [`structural_hash_fixed`] does. A dummy that got its number automatically
    /// hashes by its place among those that the memo has met.
    pub fn retaining_fixed() -> Self {
        HashMemo {
            fixed: true,
            hashes: Default::default(),
            alive: Some(Vec::new()),
            dummies: Some(Default::default()),
        }
    }

    /// Hash `dummy` like the `value` that it stands for.
    pub fn stands_for(&mut self, dummy: &Expr, value: &Expr) {
        if let Some(hash) = from_inside(value, self) {
            self.remember_dummy(dummy, hash);
        }
    }

    fn remember_dummy(&mut self, dummy: &Expr, hash: u64) {
        if let (Some(dummies), Some(alive)) = (&mut self.dummies, &mut self.alive) {
            dummies.insert(dummy.id(), hash);
            alive.push(dummy.clone());
        }
    }

    /// The hash of an automatic dummy, where it is by its place.
    fn dummy(&mut self, e: &Expr) -> Option<u64> {
        let dummies = self.dummies.as_ref()?;
        let Node::Symbol(s) = e.node() else {
            return None;
        };
        if !crate::expr::dummy_numbers::is_automatic(&s.dummy_index()?) {
            return None;
        }
        if let Some(hash) = dummies.get(&e.id()) {
            return Some(*hash);
        }
        let hash = tuple([fixed_seed_str_hash("Dummy"), dummies.len() as u64]);
        self.remember_dummy(e, hash);
        Some(hash)
    }
}

type Memo = HashMemo;

/// SymPy's `hash(expr)`, or `None` when it isn't known natively.
///
/// Each distinct node is hashed once per call, so a shared subexpression
/// costs its DAG size rather than its tree size.
pub fn structural_hash(expr: &Expr) -> Option<u64> {
    from_inside(expr, &mut Memo::default())
}

/// Structural Basic hash using the unsalted CPython string hash, independent
/// of the host. For reproducible algebraic choices where the strict dialect's
/// reference order is the zero-seed table order.
pub fn structural_hash_fixed(expr: &Expr) -> Option<u64> {
    from_inside(
        expr,
        &mut Memo {
            fixed: true,
            ..Memo::default()
        },
    )
}

/// [`structural_hash`] reusing (and extending) a [`HashMemo::retaining`]
/// memo of earlier calls, so that many calls over one shared expression
/// hash each node once.
pub fn structural_hash_with(expr: &Expr, memo: &mut HashMemo) -> Option<u64> {
    debug_assert!(
        memo.alive.is_some(),
        "a memo shared between calls retains its nodes"
    );
    from_inside(expr, memo)
}

/// The hash of a deep expression: its parts come first, so that the memo has
/// what each one needs.
fn from_inside(expr: &Expr, memo: &mut Memo) -> Option<u64> {
    if let Some(hash) = crate::recursion::attempt(|| {
        crate::recursion::light_or(|| None, || structural_hash_in(expr, memo))
    }) {
        return hash;
    }
    let parts = crate::traverse::post_order_objects(std::slice::from_ref(expr));
    parts
        .iter()
        .map(|part| structural_hash_in(part, memo))
        .last()
        .flatten()
}

fn structural_hash_in(expr: &Expr, memo: &mut Memo) -> Option<u64> {
    if let Some(hash) = memo.dummy(expr) {
        return Some(hash);
    }
    if let Some(hash) = atomic_hash(expr, memo.fixed) {
        return Some(hash);
    }
    if let Some(hash) = memo.hashes.get(&expr.id()) {
        return *hash;
    }
    let trips = crate::recursion::trips();
    let hash = crate::recursion::light_or(|| None, || compound_hash(expr, memo));
    if crate::recursion::trips() != trips {
        // Cut short: not the hash.
        return None;
    }
    memo.hashes.insert(expr.id(), hash);
    if let Some(alive) = &mut memo.alive {
        alive.push(expr.clone());
    }
    hash
}

fn compound_hash(expr: &Expr, memo: &mut Memo) -> Option<u64> {
    let fixed = memo.fixed;
    let string = |text: &str| {
        if fixed {
            Some(fixed_seed_str_hash(text))
        } else {
            string(text)
        }
    };
    match expr.node() {
        Node::Special(Special::True) => return Some(1),
        Node::Special(Special::False) => return Some(0),
        Node::Special(_) => return Some(tuple([string(crate::order::class_name(expr))?])),
        Node::Compound(Compound::Reals, _) => {
            // Reals hashes as its equal open interval alias.
            return Some(tuple([
                string("Interval")?,
                tuple([string("NegativeInfinity")?]),
                tuple([string("Infinity")?]),
                1,
                1,
            ]));
        }
        // Predicate subclasses have no arguments; `UndefinedPredicate`
        // hashes its `Str` name.
        Node::Compound(Compound::Predicate(p), _) => return Some(tuple([string(p.class_name())?])),
        Node::Compound(Compound::UndefinedPredicate, a) => {
            let Node::Str(name) = a.first()?.node() else {
                return None;
            };
            return Some(tuple([
                string("UndefinedPredicate")?,
                tuple([string("Str")?, string(name)?]),
            ]));
        }
        Node::Compound(Compound::AppliedPredicate, a) => {
            let mut hashes = vec![string(crate::predicate::class_name(
                Compound::AppliedPredicate,
                a,
            ))?];
            for arg in a.iter() {
                hashes.push(structural_hash_in(arg, memo)?);
            }
            return Some(tuple(hashes));
        }
        Node::Compound(Compound::Equivalent, _) => {
            // Application stores one FiniteSet argument; Equivalent.args
            // exposes its elements instead of that private Basic argument.
            let mut contents = vec![string("FiniteSet")?];
            for arg in crate::order::sympy_args_iter(expr) {
                contents.push(structural_hash_in(arg, memo)?);
            }
            return Some(tuple([string("Equivalent")?, tuple(contents)]));
        }
        Node::Compound(k, _)
            if k.is_relational()
                || matches!(
                    k,
                    Compound::And
                        | Compound::Or
                        | Compound::Not
                        | Compound::Xor
                        | Compound::Implies
                        | Compound::ITE
                ) => {}
        Node::Compound(
            Compound::Interval
            | Compound::Union
            | Compound::Intersection
            | Compound::Complement
            | Compound::SymmetricDifference
            | Compound::ProductSet
            | Compound::FiniteSet
            | Compound::Range
            | Compound::EmptySet
            | Compound::UniversalSet
            | Compound::Integers
            | Compound::Rationals
            | Compound::Naturals
            | Compound::Naturals0
            | Compound::Complexes,
            _,
        ) => {}
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) | Node::Func(..) => {}
        // Tuple.__hash__ (ExprCondPair, a Piecewise's argument, too):
        // `hash(self.args)`, without the class name.
        Node::Compound(Compound::Tuple | Compound::ExprCondPair, _) => {
            let mut hashes = vec![];
            for arg in crate::order::sympy_args_iter(expr) {
                hashes.push(structural_hash_in(arg, memo)?);
            }
            return Some(tuple(hashes));
        }
        Node::Apply(h, _) if h.is_undefined() => {}
        _ => return None,
    }
    let mut hashes = vec![string(crate::order::class_name(expr))?];
    for arg in crate::order::sympy_args_iter(expr) {
        hashes.push(structural_hash_in(arg, memo)?);
    }
    Some(tuple(hashes))
}
