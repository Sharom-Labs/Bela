//! Policies shared by limits-object adapters.
use bela_core::{Error, Expr, Result};

pub fn limits_property(e: &Expr, name: &str) -> Result<Option<bool>> {
    let c = e.context();
    match name {
        "has_finite_limits" => Ok(c.limits_has_finite(e)),
        "has_reversed_limits" => Ok(c.limits_has_reversed(e)),
        "has_empty_sequence" => Ok(c.limits_has_empty(e)),
        _ => Err(Error::InvalidArgument(format!("unknown property {name}"))),
    }
}
