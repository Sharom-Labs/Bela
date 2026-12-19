//! A dense polynomial from its terms keeps exactly the nonzero terms, the
//! last of each degree winning as in a dict, however sparse and high the
//! degrees are.
use num_traits::ToPrimitive;
use proptest::prelude::*;
use std::collections::{BTreeMap, HashMap};
use bela_polys::densebasic::{dmp_from_dict, dmp_to_dict, dup_from_raw_dict, dup_to_raw_dict};
use bela_polys::domain::{Coef, Dom};

/// The nonzero terms of a dict built from `terms` in order, by degree.
fn expected(terms: &[(usize, i64)]) -> Vec<(usize, i64)> {
    let mut last = BTreeMap::new();
    for &(e, c) in terms {
        last.insert(e, c);
    }
    last.into_iter().filter(|&(_, c)| c != 0).collect()
}

fn ints(terms: Vec<(usize, Coef)>) -> Vec<(usize, i64)> {
    terms
        .into_iter()
        .map(|(e, c)| match c {
            Coef::Int(n) => (e, n.to_i64().expect("small integer")),
            other => panic!("not an integer: {other:?}"),
        })
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn terms_survive_the_dense_form(
        terms in prop::collection::vec((0usize..2000, -3i64..4), 0..12),
        high in prop::option::of(20_000usize..60_000),
    ) {
        let k = Dom::ZZ;
        let mut terms = terms;
        if let Some(e) = high {
            terms.push((e, 1));
        }
        let want = expected(&terms);
        let listed: Vec<_> = terms.iter().map(|&(e, c)| (vec![e], k.from_int(c))).collect();
        let dense = dmp_from_dict(&listed, 0, &k);
        let mut got: Vec<_> = dmp_to_dict(&dense, 0)
            .into_iter()
            .map(|(m, c)| (m[0], c))
            .collect();
        got.sort_by_key(|(e, _)| *e);
        prop_assert_eq!(ints(got), want.clone());
        // The leading coefficient is never zero.
        prop_assert!(dense.leaf().first().is_none_or(|c| !c.is_zero()));

        let dict: HashMap<usize, Coef> = want.iter().map(|&(e, c)| (e, k.from_int(c))).collect();
        let mut raw = dup_to_raw_dict(&dup_from_raw_dict(&dict, &k));
        raw.sort_by_key(|(e, _)| *e);
        prop_assert_eq!(ints(raw), want);
    }
}
