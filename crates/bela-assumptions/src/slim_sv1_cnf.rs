//! SV1 clause composition, independent of either foreign-function adapter.
use crate::cnf::Cnf;
use bela_core::{Error, Result};

pub fn compose(operation: &str, clauses: &[Cnf]) -> Result<Cnf> {
    Ok(match operation {
        "and" => Cnf::all_and(clauses),
        "or" => Cnf::all_or(clauses),
        "not" if clauses.len() == 1 => clauses[0].negate(),
        _ => return Err(Error::InvalidArgument("invalid CNF operation".into())),
    })
}

#[cfg(test)]
#[path = "slim_sv1_cnf/tests.rs"]
mod tests;
