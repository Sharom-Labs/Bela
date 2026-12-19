//! Propositional decision for the SymPy dialect's admitted clauses.
//!
//! These are policy outcomes, not native theorem certificates. In particular,
//! the policy may return before constructor facts and context facts ever enter
//! the same decision. The native proof path must still reject explosion.
use crate::cnf::{Cnf, Encoded};
use crate::{Error, Result};

use super::decision::{self, Decision};

pub(crate) fn consistent(base: &Encoded) -> bool {
    decision::consistent(&base.data)
}

pub(crate) fn decide(mut base: Encoded, yes: &Cnf, no: &Cnf) -> Result<Option<bool>> {
    // Both polarities share one encoding. Keep new atom IDs but discard the
    // first polarity's clauses before deciding the second.
    let premise_count = base.data.len();
    match decision::classify(|positive| {
        base.data.truncate(premise_count);
        base.add_cnf(if positive { yes } else { no });
        consistent(&base)
    }) {
        Decision::Underdetermined => Ok(None),
        Decision::Entails(value) => Ok(Some(value)),
        Decision::Inconsistent => Err(Error::InvalidArgument("Inconsistent assumptions".into())),
    }
}
