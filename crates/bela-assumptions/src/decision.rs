//! Common propositional decision for both dialects, over front-end-admitted
//! clauses. A decision is not a native certificate; the native producer must
//! still recover a model and replay its refutation against the typed snapshot.
use bela_logic::sat::decide::satisfiable;

#[derive(Clone, Copy)]
pub enum Decision {
    Entails(bool),
    Underdetermined,
    Inconsistent,
}

pub fn consistent(clauses: &[Vec<i64>]) -> bool {
    satisfiable(clauses)
}

/// The callback installs exactly one query polarity alongside the premises.
pub fn classify(mut possible: impl FnMut(bool) -> bool) -> Decision {
    match (possible(true), possible(false)) {
        (true, true) => Decision::Underdetermined,
        (true, false) => Decision::Entails(true),
        (false, true) => Decision::Entails(false),
        (false, false) => Decision::Inconsistent,
    }
}
