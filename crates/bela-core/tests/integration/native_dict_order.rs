//! Ordered views are private metadata, not equality or Basic arguments.
use std::hash::{Hash, Hasher};
use bela_core::{
    Context,
    containers::{dict, dict_ordered_pairs},
};

fn hash(e: &bela_core::Expr) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    e.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn equal_dicts_keep_independent_order_and_canonical_arguments() {
    let c = Context::new();
    let a = c.symbol("a");
    let b = c.symbol("b");
    let first = dict(&c, vec![(b.clone(), c.integer(2)), (a.clone(), c.one())]).unwrap();
    let second = dict(&c, vec![(a.clone(), c.one()), (b.clone(), c.integer(2))]).unwrap();
    assert_eq!(first, second);
    assert_eq!(hash(&first), hash(&second));
    assert_eq!(first.args(), second.args());
    assert_eq!(first.args().len(), 2);
    assert_eq!(first.args()[0].args()[0], a);
    assert_eq!(dict_ordered_pairs(&first)[0].args()[0], b);
    assert_eq!(dict_ordered_pairs(&second)[0].args()[0], a);
    assert_eq!(first.to_string(), "{a: 1, b: 2}");
    let rebuilt = c.rebuild(first.node(), first.args().to_vec()).unwrap();
    assert_eq!(rebuilt, first);
    assert_eq!(rebuilt.args(), first.args());
    let changed = c.subs(&first, &c.integer(2), &c.integer(3)).unwrap();
    assert_eq!(changed.to_string(), "{a: 1, b: 3}");
    assert_eq!(changed.args().len(), 2);
}

#[test]
fn empty_and_duplicate_keys_keep_dict_semantics() {
    let c = Context::new();
    let a = c.symbol("a");
    let b = c.symbol("b");
    let empty = dict(&c, vec![]).unwrap();
    assert!(empty.args().is_empty());
    assert!(dict_ordered_pairs(&empty).is_empty());
    assert_eq!(empty.to_string(), "{}");
    let d = dict(
        &c,
        vec![
            (b.clone(), c.one()),
            (a, c.one()),
            (b.clone(), c.integer(2)),
        ],
    )
    .unwrap();
    assert_eq!(d.args().len(), 2);
    assert_eq!(dict_ordered_pairs(&d)[0].args(), &[b, c.integer(2)]);
}
