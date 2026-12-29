//! Built-in set identity, raw construction and argument layout.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).

use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Node, Special};

/// The kind of set `e` is, if it is one.
pub fn set_kind(e: &Expr) -> Option<Compound> {
    match e.node() {
        Node::Compound(k, _) if k.is_set() => Some(*k),
        Node::Opaque(class, _) => class.def().set_kind(),
        _ => None,
    }
}

/// The member of `e` that its host class defines itself, by the first of
/// `names` it has (see `OpaqueDef::set_member`).
pub fn host_member(
    e: &Expr,
    names: &[&'static str],
    args: &[Expr],
) -> Option<Result<Option<Expr>>> {
    match e.node() {
        Node::Opaque(class, _) => class.def().set_member(e, names, args),
        _ => None,
    }
}

/// [`host_member`], as a truth value.
pub fn host_fact(e: &Expr, names: &[&'static str], args: &[Expr]) -> Option<Result<Option<bool>>> {
    Some(host_member(e, names, args)?.map(|value| {
        value.and_then(|v| match v.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            _ => None,
        })
    }))
}

/// `isinstance(e, Set)`.
pub fn is_set(e: &Expr) -> bool {
    set_kind(e).is_some()
}

pub fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(j, _) if *j == k)
}

pub fn is_true(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::True))
}

pub fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

pub fn is_oo(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::Infinity))
}

pub fn is_neg_oo(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NegativeInfinity))
}

/// `isinstance(e, Interval)` (`Reals` is an `Interval` too).
pub fn is_interval(e: &Expr) -> bool {
    is_kind(e, Compound::Interval) || is_kind(e, Compound::Reals)
}

/// `isinstance(e, FiniteSet)`.
pub fn is_finiteset(e: &Expr) -> bool {
    is_kind(e, Compound::FiniteSet)
}

/// `e.is_FiniteSet`: a `FiniteSet` or `EmptySet`.
pub fn is_finiteset_flag(e: &Expr) -> bool {
    is_finiteset(e) || is_kind(e, Compound::EmptySet)
}

/// An interval's `(start, end, left_open, right_open)`.
#[derive(Clone)]
pub struct Iv {
    pub start: Expr,
    pub end: Expr,
    pub lo: bool,
    pub ro: bool,
}

impl Context {
    /// The parts of an `Interval` (or `Reals`).
    pub fn iv(&self, e: &Expr) -> Option<Iv> {
        let a = e.args();
        match set_kind(e) {
            Some(Compound::Interval) => Some(Iv {
                start: a[0].clone(),
                end: a[1].clone(),
                lo: is_true(&a[2]),
                ro: is_true(&a[3]),
            }),
            Some(Compound::Reals) => Some(Iv {
                start: self.special(Special::NegativeInfinity),
                end: self.special(Special::Infinity),
                lo: true,
                ro: true,
            }),
            _ => None,
        }
    }

    /// Whether `e` is `S.Reals` or `Interval(-oo, oo)`, which SymPy's
    /// `Reals.__eq__` makes equal.
    pub fn is_reals(&self, e: &Expr) -> bool {
        match e.node() {
            Node::Compound(Compound::Reals, _) => true,
            Node::Compound(Compound::Interval, a) => is_neg_oo(&a[0]) && is_oo(&a[1]),
            _ => false,
        }
    }

    /// SymPy's `==` between sets: structural, except that `Reals` equals
    /// `Interval(-oo, oo)`.
    pub fn set_eq(&self, a: &Expr, b: &Expr) -> bool {
        // Basic equality sees the Reals/Interval alias recursively, e.g.
        // inside the complements produced by subset's intersection fallback.
        self.hash_eq(a, b)
    }

    /// `e` with each `Reals` replaced by `Interval(-oo, oo)` (unevaluated),
    /// the form in which SymPy's equality and hashing see it.
    pub fn reals_as_interval(&self, e: &Expr) -> Expr {
        let has = crate::traverse::post_order(std::slice::from_ref(e))
            .iter()
            .any(|n| is_kind(n, Compound::Reals));
        if !has {
            return e.clone();
        }
        let iv = self.set_raw(
            Compound::Interval,
            vec![
                self.neg_oo(),
                self.oo(),
                self.boolean(true),
                self.boolean(true),
            ],
        );
        crate::traverse::try_map_post_order(std::slice::from_ref(e), |node, args| {
            Ok::<_, Error>(match node {
                Node::Compound(Compound::Reals, _) => iv.clone(),
                _ => self.rebuild_raw(node, args),
            })
        })
        .map(|mut v| v.pop().unwrap())
        .unwrap_or_else(|_| e.clone())
    }

    /// A singleton set: `S.EmptySet`, `S.Reals`, ...
    pub fn set_singleton(&self, k: Compound) -> Expr {
        debug_assert!(k.is_singleton_set());
        self.intern(Node::Compound(k, Box::new([])))
    }

    pub fn empty_set(&self) -> Expr {
        self.set_singleton(Compound::EmptySet)
    }

    pub fn universal_set(&self) -> Expr {
        self.set_singleton(Compound::UniversalSet)
    }

    pub fn reals(&self) -> Expr {
        self.set_singleton(Compound::Reals)
    }

    /// `S.Complexes`.
    pub fn complexes(&self) -> Expr {
        self.set_singleton(Compound::Complexes)
    }

    /// `Basic.__new__(cls, *args)` for a set class (or `Contains`).
    pub fn set_unevaluated(&self, k: Compound, args: Vec<Expr>) -> Result<Expr> {
        self.check_all(&args)?;
        Ok(self.set_raw(k, args))
    }

    pub fn set_raw(&self, k: Compound, args: Vec<Expr>) -> Expr {
        self.intern(Node::Compound(k, args.into()))
    }

    /// Python's `==` with equal hashes, as `set` and `dict` use it.
    pub fn hash_eq(&self, a: &Expr, b: &Expr) -> bool {
        if a == b || (self.is_reals(a) && self.is_reals(b)) {
            return true;
        }
        // Basic equality compares compound contents recursively. Reals and
        // its equal open Interval must remain equal inside complements,
        // products and finite sets too, not only as direct set arguments.
        match (a.node(), b.node()) {
            (Node::Compound(ka, aa), Node::Compound(kb, ab)) if ka == kb => {
                aa.len() == ab.len() && aa.iter().zip(ab.iter()).all(|(a, b)| self.hash_eq(a, b))
            }
            _ => false,
        }
    }

    /// The elements of a `FiniteSet` (empty for `EmptySet`).
    pub fn elements<'a>(&self, e: &'a Expr) -> &'a [Expr] {
        if set_kind(e) == Some(Compound::FiniteSet) {
            e.args()
        } else {
            &[]
        }
    }
}

/// `isinstance(e, ImageSet)`.
pub fn is_imageset(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::ImageSet, _))
}

pub fn is_setexpr(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(Compound::SetExpr, _))
}
