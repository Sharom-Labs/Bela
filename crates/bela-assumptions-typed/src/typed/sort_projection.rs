//! Read-only projection of legacy scalar symbol facts into typed views.

use super::{EmptyRefinement, OrderedRefinement, OrderedSort, symbol_sign_refinement};
use bela_core::assume::{Fact, ask, facts};
use bela_core::expr::{Expr, Node};

/// This projection supplies the known sort and the real sign restriction.
/// It does not yet project parity, prime or other tags, and never applies a
/// compatible or native default to an undeclared symbol.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SymbolProjection {
    Ordered(OrderedRefinement),
    Complex,
    ExtendedReal,
    Unknown,
    NotScalar,
}

/// Read the symbol's closed old-style fact bits. This does not create facts,
/// attach a context or infer a sort for a compound expression.
pub fn project_symbol(symbol: &Expr) -> Result<SymbolProjection, EmptyRefinement> {
    if !matches!(symbol.node(), Node::Symbol(_))
        || ask(symbol, Fact::Commutative) == Some(false)
        || ask(symbol, Fact::Polar) == Some(true)
    {
        return Ok(SymbolProjection::NotScalar);
    }
    let f = facts(symbol);
    let ordered = if f.integer() == Some(true) {
        Some(if f.nonnegative() == Some(true) {
            OrderedSort::Nat
        } else {
            OrderedSort::Int
        })
    } else if f.rational() == Some(true) {
        Some(OrderedSort::Rat)
    } else if f.real() == Some(true) {
        Some(OrderedSort::Real)
    } else {
        None
    };
    if let Some(sort) = ordered {
        let sign = symbol_sign_refinement(symbol).ok_or(EmptyRefinement)?;
        let set = if let Node::Symbol(atom) = symbol.node()
            && let Some(domain) = atom.declared_domain()
            && let Some(bounds) = super::declaration::ordered_projection(&symbol.context(), domain)
        {
            sign.meet(&bounds).ok_or(EmptyRefinement)?
        } else {
            sign
        };
        return OrderedRefinement::from_constraint(sort, set).map(SymbolProjection::Ordered);
    }
    // Real/imaginary scalars may imply Hermitian/anti-Hermitian. Those
    // predicates alone, however, do not certify a scalar domain.
    if f.complex() == Some(true) || f.imaginary() == Some(true) || f.finite() == Some(true) {
        Ok(SymbolProjection::Complex)
    } else if f.extended_real() == Some(true) {
        Ok(SymbolProjection::ExtendedReal)
    } else if ask(symbol, Fact::Hermitian) == Some(true)
        || ask(symbol, Fact::Antihermitian) == Some(true)
    {
        Ok(SymbolProjection::NotScalar)
    } else {
        Ok(SymbolProjection::Unknown)
    }
}

#[cfg(test)]
mod tests;
