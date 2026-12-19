use super::*;

#[test]
fn cloned_iterators_preserve_order_and_independent_positions() {
    let c = crate::Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let nc = c
        .symbol_with("nc", &[(crate::assume::Fact::Commutative, false)])
        .unwrap();
    let nodes = [
        x.clone(),
        c.add_(vec![y.clone(), x.clone(), c.int(2)]),
        c.raw_add(vec![y.clone(), c.int(2), x.clone(), x.clone()]),
        c.raw_mul(vec![y.clone(), c.int(2), x.clone()]),
        c.raw_mul(vec![nc.clone(), y.clone(), nc, x]),
    ];
    for e in nodes {
        let expected = sympy_args(&e);
        let mut iter = sympy_args_iter(&e);
        for i in 0..=expected.len() {
            assert_eq!(iter.len(), expected.len() - i);
            assert_eq!(iter.clone().cloned().collect::<Vec<_>>(), expected[i..]);
            if i < expected.len() {
                assert_eq!(iter.next(), Some(&expected[i]));
            }
        }
        assert_eq!(iter.next(), None);
    }
}

#[test]
fn listed_rank_is_the_position_in_the_list() {
    for (i, n) in ORDERING_OF_CLASSES.iter().enumerate() {
        assert_eq!(listed_rank(n), Some(i), "{n}");
    }
    for n in ["exp", "f", "Dummy", "Subs", "zero", "", "LessThan2"] {
        assert_eq!(listed_rank(n), None, "{n}");
    }
}

#[test]
fn class_rank_fast_paths_match_the_listed_names() {
    let c = crate::Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let rows = [
        c.int(0),
        c.int(1),
        c.int(-1),
        c.int(7),
        c.rational(1, 2).unwrap(),
        c.rational(2, 3).unwrap(),
        c.number(Number::float(0.5).unwrap()),
        c.symbol_with("p", &[(crate::assume::Fact::Positive, true)])
            .unwrap(),
        x.clone(),
        c.pow_(&x, &y),
        c.raw_mul(vec![x.clone(), y.clone()]),
        c.add_(vec![x.clone(), y.clone()]),
        c.func_(Func::Sin, vec![x]),
    ];
    for e in &rows {
        let by_name = ORDERING_OF_CLASSES.iter().position(|n| *n == class_name(e));
        assert_eq!(class_rank(e).ok(), by_name, "{e:?}");
        assert_eq!(class_rank(e).ok(), by_name, "{e:?} (cached)");
    }
}
