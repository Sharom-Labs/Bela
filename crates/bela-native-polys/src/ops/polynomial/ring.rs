//! Coefficient rings of native polynomials.
//!
//! The ring is inferred from the coefficients and widened by declarations
//! and operations (`Polynomial(x/2, x)` is over ℚ, `P / 2` and `P.monic()`
//! widen ℤ to ℚ). Only `Integers` and `Rationals` have a native spelling so
//! far; other inferred rings (parameters, algebraic numbers, floats) work
//! but are not yet nameable through `coefficient_ring`.
use bela_core::{Compound, Context, Error, Expr, Node, Number};
use bela_polys::domain::Dom;
use bela_polytools::poly::Poly;
use bela_polytools::prelude::*;

use crate::{Ctx, Result, Value};

/// The smallest ring the coefficients are promised to live in, beyond what
/// they need themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Floor {
    Integers,
    Rationals,
}

impl Floor {
    pub fn join(self, other: Floor) -> Floor {
        self.max(other)
    }
}

/// The native set naming `floor`.
pub fn set(c: &Context, floor: Floor) -> Expr {
    c.set_singleton(match floor {
        Floor::Integers => Compound::Integers,
        Floor::Rationals => Compound::Rationals,
    })
}

/// The ring of `p`, if it has a native name.
pub fn named(p: &Poly) -> Option<Floor> {
    match p.dom {
        Dom::ZZ => Some(Floor::Integers),
        Dom::QQ => Some(Floor::Rationals),
        _ => None,
    }
}

/// `coefficient_ring=`: `None`, `Integers` or `Rationals`.
pub fn declared(c: &Ctx<'_>, value: &Value) -> Result<Option<Floor>> {
    if value.is_none() {
        return Ok(None);
    }
    let set = c.convert(value).ok();
    match set.as_ref().map(Expr::node) {
        Some(Node::Compound(Compound::Integers, _)) => Ok(Some(Floor::Integers)),
        Some(Node::Compound(Compound::Rationals, _)) => Ok(Some(Floor::Rationals)),
        _ => Err(Error::InvalidArgument(
            "coefficient_ring must be Integers or Rationals (other rings are not supported yet)"
                .into(),
        )
        .into()),
    }
}

/// Check that every coefficient of `p` lies in the declared ring.
pub fn check_declared(c: &Context, p: &Poly, floor: Floor) -> Result<()> {
    if matches!((&p.dom, floor), (Dom::ZZ, _) | (Dom::QQ, Floor::Rationals)) {
        return Ok(());
    }
    let ring = match floor {
        Floor::Integers => "Integers",
        Floor::Rationals => "Rationals",
    };
    let outside = c.poly_terms(p).into_iter().find_map(|(_, k)| {
        let inside = match (k.as_number(), floor) {
            (Some(Number::Integer(_)), _) => true,
            (Some(Number::Rational(_)), Floor::Rationals) => true,
            _ => false,
        };
        (!inside).then_some(k)
    });
    let shown = outside.map_or_else(String::new, |k| bela_core::display::to_str(&k));
    Err(Error::InvalidArgument(format!("coefficient {shown} is not in {ring}")).into())
}
