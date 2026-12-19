//! Membership in a subgroup of a finitely presented group
//! (`FpSubgroup.__contains__`), by tracing the word through the coset
//! table of the subgroup.

use crate::coset_table::{CosetTable, col};
use crate::free_groups::Word;
use crate::{Error, Result};

/// Whether the word `g` takes coset 0 to itself in the table `c`.
pub fn contains(c: &CosetTable, g: &Word) -> Result<bool> {
    let mut i = 0;
    for l in g.letters() {
        i = c.table[i][col(l)]
            .ok_or_else(|| Error::type_("list indices must be integers or slices, not NoneType"))?;
    }
    Ok(i == 0)
}

/// The permutations of the cosets by the generators, from a complete
/// coset table (`_to_perm_group`'s images).
pub fn generator_permutations(c: &CosetTable) -> Vec<Vec<usize>> {
    (0..c.ngens)
        .map(|g| c.table.iter().map(|row| row[2 * g].unwrap_or(0)).collect())
        .collect()
}
