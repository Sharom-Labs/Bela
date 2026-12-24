use super::*;

#[test]
fn transform_targets_are_free_and_do_not_capture_bound_names() {
    let c = Context::new();
    let x = c.symbol("x");
    let s = c.symbol("s");
    let a = c.symbol("a");
    let function = c.mul_(vec![a.clone(), c.func_(Func::Sin, vec![x.clone()])]);
    for kind in [
        Func::MellinTransform,
        Func::LaplaceTransform,
        Func::FourierTransform,
    ] {
        for (target, wanted) in [
            (c.add_(vec![s.clone(), c.one()]), vec![a.clone(), s.clone()]),
            (c.add_(vec![x.clone(), c.one()]), vec![a.clone(), x.clone()]),
            (c.one(), vec![a.clone()]),
        ] {
            let transform = c.func_(kind, vec![function.clone(), x.clone(), target.clone()]);
            let wanted = wanted.into_iter().collect();
            assert_eq!(c.free_symbols(&transform), wanted);
            assert_eq!(c.transform_free_symbols(&function, &x, &target), wanted);
        }
    }
}

#[test]
fn defined_function_symbol_hooks_override_argument_traversal() {
    struct Symbols(Vec<Expr>);
    impl crate::function::FunctionDef for Symbols {
        fn is_native(&self) -> bool {
            true
        }

        fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
            Some(self.0.clone())
        }
    }
    let c = Context::new();
    let x = c.symbol("x");
    let z = c.symbol("z");
    let foreign = Context::new().symbol("foreign");
    let head = crate::function::FunctionHead::subclassing(
        "ScopedFunction",
        None,
        &[],
        Box::new(Symbols(vec![z.clone(), foreign])),
        None,
    )
    .unwrap();
    let expression = c.apply(&head, &[x]).unwrap();
    assert_eq!(c.free_symbols(&expression), [z].into_iter().collect());
}

#[test]
fn symbol_memo_is_shared_only_within_one_derivative_scope() {
    let c = Context::new();
    let x = c.symbol("x");
    let e = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    let weak = e.downgrade();
    {
        let _outer = DerivativeSymbolsScope::enter();
        assert_eq!(c.free_symbols(&e), [x.clone()].into_iter().collect());
        {
            let _inner = DerivativeSymbolsScope::enter();
            DERIVATIVE_SYMBOLS.with(|memo| {
                let memo = memo.borrow();
                let memo = memo.as_ref().unwrap();
                assert!(memo.contains_key(&e));
                assert!(memo.contains_key(&x));
            });
            // Identical-looking nodes from another Context stay distinct.
            let other = Context::new();
            let other_x = other.symbol("x");
            assert_eq!(
                other.free_symbols(&other_x),
                [other_x].into_iter().collect()
            );
        }
        assert_eq!(c.free_symbols(&e), [x].into_iter().collect());
        drop(e);
        assert!(weak.is_alive());
    }
    DERIVATIVE_SYMBOLS.with(|memo| assert!(memo.borrow().is_none()));
    // The constructor memo (cacheit) holds `sin(x)` until emptied.
    crate::build::clear_memos();
    assert!(
        !weak.is_alive(),
        "scope retained expressions after returning"
    );
}

#[test]
fn symbol_memo_is_discarded_after_recursion_errors_and_panics() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut e = x.clone();
    for _ in 0..21_000 {
        e = c.func(Func::Sin, &[e]).unwrap();
    }
    let error = c.diff1(&e, &x).unwrap_err();
    assert!(crate::recursion::is_recursion_error(&error));
    crate::take_deferred_error();
    DERIVATIVE_SYMBOLS.with(|memo| assert!(memo.borrow().is_none()));
    assert_eq!(c.diff1(&x, &x).unwrap(), c.one());
    let result = std::panic::catch_unwind(|| {
        let _scope = DerivativeSymbolsScope::enter();
        panic!("test scope cleanup on unwind");
    });
    assert!(result.is_err());
    DERIVATIVE_SYMBOLS.with(|memo| assert!(memo.borrow().is_none()));
}
