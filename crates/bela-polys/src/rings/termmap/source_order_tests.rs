use super::*;

#[test]
fn exact_items_retain_order_without_disabling_exact_arithmetic() {
    let mut terms = TermMap::for_dom(&Dom::QQ);
    for exponent in [2usize, 0, 1] {
        terms.insert(vec![exponent], Dom::QQ.one());
    }
    assert!(!terms.tracks_order());
    assert_eq!(
        terms.in_order().map(|(m, _)| m[0]).collect::<Vec<_>>(),
        vec![2, 0, 1]
    );
    assert_eq!(
        terms.as_map().keys().map(|m| m[0]).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    terms.remove(&vec![0]);
    terms.insert(vec![0], Dom::QQ.one());
    assert_eq!(
        terms.in_order().map(|(m, _)| m[0]).collect::<Vec<_>>(),
        vec![2, 1, 0]
    );
}

#[test]
fn changing_domains_keeps_storage_order_and_updates_rounding_requirement() {
    let mut terms = TermMap::for_dom(&Dom::QQ);
    terms.insert(vec![2usize], Dom::QQ.one());
    terms.insert(vec![0], Dom::QQ.one());
    let terms = terms.retracked(&Dom::RR(53));
    assert!(terms.tracks_order());
    let terms = terms.retracked(&Dom::QQ);
    assert!(!terms.tracks_order());
    assert_eq!(
        terms
            .into_ordered_vec()
            .into_iter()
            .map(|(m, _)| m[0])
            .collect::<Vec<_>>(),
        vec![2, 0]
    );
}
