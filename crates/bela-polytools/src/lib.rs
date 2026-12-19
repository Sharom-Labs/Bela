//! Polynomial classes that are expressions (`sympy/polys/rootoftools.py`):
//! [`rootof`] (`CRootOf`, an indexed root of a polynomial) and
//! [`rootsum`] (`RootSum`, a function summed over the roots).

// The kernel's items keep their `crate::` paths in the moved code.
#[allow(unused_imports)]
use bela_core::*;
pub mod prelude;

pub mod bridge;
pub mod coefficient_domain;
mod decompogen;
mod delta_expand;
mod dispersion;
mod display_value;
pub mod domains;
pub mod eigen;
pub mod finext;
mod gosper;
pub mod groebner;
pub mod groebner_basis;
pub mod inequalities;
mod install;
pub mod isolate_api;
mod kernel_services;
pub mod minpoly;
mod named_orthopoly;
mod nthroot;
pub mod numberfields;
pub mod options;
pub mod options_schema;
#[cfg(test)]
mod options_schema_tests;
pub mod partfrac;
pub mod poly;
pub mod poly_api;
mod poly_more;
pub mod polyfuncs;
pub mod polymatrix;
pub mod polytools;
mod quintic;
mod ratsimpmodprime;
mod real_roots;
pub mod ring_series;
pub mod rootof;
pub mod roots;
pub mod roots_api;
mod roots_cyclotomic;
pub mod rootsum;
mod sqrtdenest;
pub mod torational;

pub use install::install;

use crate::expr::{Compound, Expr, Node};

/// A `CRootOf` or `RootSum` with its polynomial's generator renamed to a
/// fixed symbol: equal for equal `PurePoly`s, as SymPy's
/// `_hashable_content` compares them. An expression containing them has
/// each renamed (`None` for one without them).
pub fn pure_canonical(e: &Expr) -> Option<Expr> {
    if let Some(c) = pure_canonical_node(e) {
        return Some(c);
    }
    if !e.has_pure() {
        return None;
    }
    let mut map = crate::hash::ExprMap::default();
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        if let Some(c) = pure_canonical_node(&n) {
            map.insert(n, c);
        }
    }
    crate::subs::xreplace(std::slice::from_ref(e), &map)
        .ok()
        .and_then(|mut v| v.pop())
}

fn pure_canonical_node(e: &Expr) -> Option<Expr> {
    match e.node() {
        Node::Compound(Compound::CRootOf, a) => {
            let c = e.context();
            let x = c.symbol("_x");
            let g = rootof::rootof_gen(&a[0])?;
            let p = c.xreplace1(&a[0], &g, &x);
            Some(c.intern(Node::Compound(
                Compound::CRootOf,
                vec![p, a[1].clone()].into(),
            )))
        }
        Node::Compound(Compound::RootSum, a) => {
            let c = e.context();
            let x = c.symbol("_x");
            let p = c.xreplace1(&a[0], &a[2], &x);
            let args = vec![p, a[1].clone(), x];
            Some(c.intern(Node::Compound(Compound::RootSum, args.into())))
        }
        _ => None,
    }
}

/// `a == b` for a `CRootOf` or `RootSum` (or expressions containing
/// them), by `PurePoly`.
pub fn pure_eq(a: &Expr, b: &Expr) -> bool {
    if !(a.has_pure() && b.has_pure()) {
        return false;
    }
    let Some(x) = pure_canonical(a) else {
        return false;
    };
    pure_canonical(b).is_some_and(|y| x == y)
}

#[cfg(test)]
mod test_support;
