//! CB1 constructor validation shared by every permutation-group adapter.
use crate::{Error, Result, group::PermGroup, perm::Af};

pub fn construct(gens: Vec<Af>, dups: bool, degree: Option<usize>) -> Result<PermGroup> {
    if let Some(d) = degree
        && gens.iter().any(|g| g.len() > d)
        && gens.iter().any(|g| g.len() != gens[0].len())
    {
        return Err(Error::value(format!(
            "max element should not exceed {}",
            d as i64 - 1
        )));
    }
    Ok(PermGroup::from_gens(PermGroup::normalize_gens(
        gens, dups, degree,
    )))
}
