//! `monomial_order=`: a convention keyword (the shared rule in
//! `crate::convention`: case-insensitive, documented synonyms, unknown
//! values raise and list the accepted spellings).
use bela_polys::orderings::MonomialOrder;

use crate::convention::{Choice, Convention, choice};
use crate::{Args, Ctx, Result};

pub(crate) static MONOMIAL_ORDER: Convention = Convention {
    keyword: "monomial_order",
    choices: &[
        Choice {
            canonical: "lex",
            synonyms: &["lexicographic"],
            meaning: "lexicographic order",
        },
        Choice {
            canonical: "grlex",
            synonyms: &["graded_lexicographic"],
            meaning: "graded lexicographic order",
        },
        Choice {
            canonical: "grevlex",
            synonyms: &["graded_reverse_lexicographic"],
            meaning: "graded reverse lexicographic order",
        },
    ],
};

/// The order passed as parameter `index`.
pub(crate) fn parse(c: &Ctx<'_>, a: &Args, index: usize) -> Result<MonomialOrder> {
    Ok(match choice(c, a, index)?.canonical {
        "lex" => MonomialOrder::Lex,
        "grlex" => MonomialOrder::Grlex,
        _ => MonomialOrder::Grevlex,
    })
}

/// The canonical spelling of `order`.
pub(crate) fn canonical(order: MonomialOrder) -> &'static str {
    match order {
        MonomialOrder::Lex => "lex",
        MonomialOrder::Grlex => "grlex",
        MonomialOrder::Grevlex => "grevlex",
        other => other.name(),
    }
}
