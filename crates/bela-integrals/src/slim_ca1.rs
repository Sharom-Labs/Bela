//! Runtime-independent validation moved from the Python adapters.
use crate::Conds;
use bela_core::{Error, Func, Result};

pub fn conds(name: &str) -> Result<Conds> {
    Conds::from_name(name).ok_or_else(|| {
        Error::InvalidArgument(format!(
            "conds must be one of \"separate\", \"piecewise\", \"none\", got: {name}"
        ))
    })
}
pub fn transform(class: &str) -> Result<Func> {
    Func::from_name(class)
        .filter(|f| f.is_transform())
        .ok_or_else(|| Error::InvalidArgument(format!("not a transform: {class}")))
}
