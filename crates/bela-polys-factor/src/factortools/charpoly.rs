//! Irreducible factors of the characteristic polynomial of a domain matrix.

use super::dup_factor_list;
use crate::matrices::charpoly::{Factors, collect_factors};
use crate::matrices::{DMResult, Rep};

/// `charpoly_factor_list`: factor the polynomials of the diagonal blocks.
pub fn charpoly_factor_list(m: &Rep) -> DMResult<Factors> {
    let k = m.dom();
    let mut out = vec![];
    for (fi, mi) in m.charpoly_factor_blocks()? {
        let (_, fl) = dup_factor_list(&fi, k)?;
        for (fj, mj) in fl {
            out.push((fj, mi * mj));
        }
    }
    collect_factors(out, k)
}
