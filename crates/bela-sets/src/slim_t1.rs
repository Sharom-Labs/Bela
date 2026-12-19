//! Constructor and selector policy shared by the language adapters.
use crate::ordinals::{OrdinalOp, is_ordinal};
use crate::prelude::*;
use crate::setexpr::SetOp;
use bela_core::{Compound, Context, Error, Expr, Node, Result};

pub fn class(name: &str) -> Result<Compound> {
    crate::set_class(name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown set class {name}")))
}

pub fn singleton(c: &Context, name: &str) -> Result<Expr> {
    let kind = class(name)?;
    if !kind.is_singleton_set() {
        return Err(Error::InvalidArgument(format!("{name} is not a singleton")));
    }
    Ok(c.set_singleton(kind))
}

pub type RegionList = fn(&Context, &Expr) -> Result<Vec<Expr>>;

/// Separate selector validation from evaluation so adapters can retain their
/// existing error-priority boundary without repeating selector policy.
pub fn complex_region_operation(op: &str) -> Result<RegionList> {
    match op {
        "psets" => Ok(|c, value| c.complex_region_psets(value)),
        "variables" => Ok(|c, value| c.complex_region_variables(value).map(|v| v.to_vec())),
        _ => Err(Error::InvalidArgument(format!(
            "unknown ComplexRegion operation {op}"
        ))),
    }
}

// Unknown selectors deliberately retain the legacy trailing/limit defaults.
pub fn ordinal_term(c: &Context, which: &str, value: &Expr) -> Result<Expr> {
    match which {
        "leading_term" => c.ordinal_leading_term(value),
        _ => c.ordinal_trailing_term(value),
    }
}

pub fn ordinal_is(c: &Context, which: &str, value: &Expr) -> bool {
    match which {
        "is_successor_ordinal" => c.ordinal_is_successor(value),
        _ => c.ordinal_is_limit(value),
    }
}

pub fn set_operation(name: &str) -> Result<SetOp> {
    SetOp::from_name(name)
        .ok_or_else(|| Error::InvalidArgument(format!("unknown set operation {name}")))
}

pub fn uniquely_named_symbol(c: &Context, symbol: &Expr, expression: &Expr) -> Result<Expr> {
    let Node::Symbol(symbol) = symbol.node() else {
        return Err(Error::InvalidArgument("expecting a Symbol".into()));
    };
    Ok(c.uniquely_named_symbol_pub(symbol.name(), expression))
}

/// Reflected conversion and the add/mul TypeError fallthrough are ordinal
/// policy, not host-language arithmetic. Pow must continue to propagate it.
pub fn ordinal_arithmetic(
    c: &Context,
    op: OrdinalOp,
    x: &Expr,
    y: &Expr,
    reflected: bool,
) -> Result<Option<Expr>> {
    let result = if reflected {
        let y = if is_ordinal(y) {
            Ok(y.clone())
        } else {
            c.ordinal_convert(y)
        };
        y.and_then(|y| c.ordinal_arith(op, &y, x))
    } else {
        c.ordinal_arith(op, x, y)
    };
    match result {
        Err(Error::Type(_) | Error::RelationalTruth(_)) if op != OrdinalOp::Pow => Ok(None),
        other => other,
    }
}

#[cfg(test)]
#[path = "slim_t1/tests.rs"]
mod tests;
