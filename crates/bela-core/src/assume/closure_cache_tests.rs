use super::*;

#[test]
fn singleton_closures_match_live_deduction_and_own_their_results() {
    assert_eq!(closure(&[]), closure_unchecked(&[]));
    assert!(class_closure(&[]).unwrap().is_empty());
    for fact in Fact::ALL {
        for value in [false, true] {
            let given = [(fact, value)];
            let symbol = closure_unchecked(&given);
            let class = closure_of(given.to_vec());
            for _ in 0..2 {
                assert_eq!(closure(&given), symbol);
                assert_eq!(class_closure(&given), class);
            }
            if let Ok(mut result) = closure(&given) {
                result.clear();
            }
            if let Ok(mut result) = class_closure(&given) {
                result.clear();
            }
            assert_eq!(closure(&given), symbol);
            assert_eq!(class_closure(&given), class);
        }
    }
    assert_ne!(closure(&[]), class_closure(&[]));
}

#[test]
fn symbol_kinds_share_only_immutable_closure_data() {
    let first = crate::Context::new();
    let second = crate::Context::new();
    let given = [(Fact::Positive, true)];
    let symbols = [
        first.symbol_with("x", &given).unwrap(),
        second.symbol_with("y", &given).unwrap(),
        first.dummy(Some("d"), &given, None).unwrap(),
        first.wild("w", &given, vec![], vec![]).unwrap(),
    ];
    let crate::Node::Symbol(initial) = symbols[0].node() else {
        panic!("symbol")
    };
    for e in &symbols {
        let crate::Node::Symbol(s) = e.node() else {
            panic!("symbol")
        };
        assert!(std::ptr::eq(initial.assumptions(), s.assumptions()));
        assert_eq!(s.given(), &given);
        assert_eq!(ask(e, Fact::Positive), Some(true));
    }
    let with_explicit_default = first
        .symbol_with("x", &[(Fact::Positive, true), (Fact::Commutative, true)])
        .unwrap();
    assert_eq!(symbols[0], with_explicit_default);
    assert_ne!(symbols[0], symbols[2]);
    assert_ne!(symbols[0], symbols[3]);
}

#[test]
fn cached_answers_keep_recursion_boundary_and_abort_behavior() {
    let c = crate::Context::new();
    let e = c
        .symbol_with("positive", &[(Fact::Positive, true)])
        .unwrap();
    assert_eq!(ask(&e, Fact::Positive), Some(true));
    let unknown = c.symbol("unknown");
    assert_eq!(ask(&unknown, Fact::Positive), None);
    for query in [&e, &unknown] {
        let result =
            crate::recursion::nested_n(crate::recursion::MAX_DEPTH, || ask(query, Fact::Positive))
                .unwrap();
        assert_eq!(result, None);
        assert!(
            crate::take_deferred_error().is_some_and(|e| crate::recursion::is_recursion_error(&e))
        );
    }
    crate::recursion::nested(|| {
        assert!(crate::recursion::nested_n(crate::recursion::MAX_DEPTH, || ()).is_err());
        assert_eq!(ask(&e, Fact::Positive), None);
        assert_eq!(ask(&unknown, Fact::Positive), None);
    })
    .unwrap();
    assert!(crate::take_deferred_error().is_some_and(|e| crate::recursion::is_recursion_error(&e)));
    assert_eq!(ask(&e, Fact::Positive), Some(true));
    assert_eq!(ask(&unknown, Fact::Positive), None);
    assert!(crate::take_deferred_error().is_none());
}

#[test]
fn multiple_facts_keep_consistency_checks_and_order() {
    for a in Fact::ALL {
        for b in Fact::ALL {
            for av in [false, true] {
                for bv in [false, true] {
                    let given = [(a, av), (b, bv)];
                    assert_eq!(closure(&given), closure_unchecked(&given));
                    assert_eq!(class_closure(&given), closure_of(given.to_vec()));
                }
            }
        }
    }
    assert!(closure(&[(Fact::Positive, true), (Fact::Negative, true)]).is_err());
}
