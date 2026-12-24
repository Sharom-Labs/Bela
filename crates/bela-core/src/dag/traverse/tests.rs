use super::*;
use crate::{Context, Func};

#[test]
fn post_order_is_topological_and_unique() {
    let c = Context::new();
    let x = c.symbol("x");
    let s = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    let e = c
        .add([s.clone(), c.mul([s.clone(), x.clone()]).unwrap()])
        .unwrap();
    let order = post_order(&[e.clone(), s.clone()]);
    assert_eq!(order.len(), 4); // x, sin(x), x*sin(x), sum
    let pos = |n: &Expr| order.iter().position(|o| o == n).unwrap();
    for n in &order {
        for a in n.args() {
            assert!(pos(a) < pos(n));
        }
    }
    assert_eq!(order.last(), Some(&e));
}

#[test]
fn deep_traversal() {
    let c = Context::new();
    let mut e = c.symbol("x");
    for _ in 0..200_000 {
        e = c.func(Func::Exp, &[e]).unwrap();
    }
    assert_eq!(post_order(&[e]).len(), 200_001);
}

#[test]
fn deep_functions_of_symbols_with_assumptions() {
    use crate::assume::{Fact, facts, is_number};
    let c = Context::new();
    let symbol = |fact| c.symbol_with("x", &[(fact, true)]).unwrap();
    for (f, fact) in [
        (Func::Exp, Fact::ExtendedReal),
        (Func::Sin, Fact::ExtendedReal),
        (Func::Log, Fact::Real),
    ] {
        let mut e = symbol(fact);
        // Each level may only look at the answers of the last one.
        for _ in 0..4_000 {
            e = c.func(f, &[e]).unwrap();
            facts(&e).extended_positive();
            assert!(!is_number(&e));
        }
    }
}

#[test]
fn early_exit_matches_materialized_order_and_prefix() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let shared = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    let root = c.tuple(&[shared.clone(), y, shared.clone()]).unwrap();
    let roots = [root, shared];
    let order = post_order(&roots);
    for target in order.iter().cloned().chain([c.symbol("absent")]) {
        let mut visited = Vec::new();
        let found = any_post_order(&roots, |n| {
            visited.push(n.clone());
            *n == target
        });
        let position = order.iter().position(|n| *n == target);
        assert_eq!(found, position.is_some());
        assert_eq!(visited, order[..position.map_or(order.len(), |i| i + 1)]);
    }
    assert!(!any_post_order(&[], |_| panic!("empty roots")));
}

#[test]
fn early_exit_preserves_equal_symbol_representatives() {
    use crate::assume::Fact;
    let c = Context::new();
    let a = c.symbol_with("a", &[(Fact::Positive, true)]).unwrap();
    let b = c
        .symbol_with("a", &[(Fact::Positive, true), (Fact::Real, true)])
        .unwrap();
    assert_eq!(a, b);
    assert_ne!(a.id(), b.id());
    let roots = [a, b];
    let mut visited = Vec::new();
    assert!(!any_post_order(&roots, |n| {
        visited.push(n.id());
        false
    }));
    assert_eq!(
        visited,
        post_order(&roots).iter().map(Expr::id).collect::<Vec<_>>()
    );
}

#[test]
fn early_exit_deep_stack_is_iterative() {
    let c = Context::new();
    let x = c.symbol("x");
    let mut root = x.clone();
    for _ in 0..10_000 {
        root = c.func(Func::Exp, &[root]).unwrap();
    }
    assert!(any_post_order(&[root], |n| *n == x));
}

#[test]
fn parent_counts_share() {
    let c = Context::new();
    let x = c.symbol("x");
    let s = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    let e = c
        .add([
            s.clone(),
            c.func(Func::Cos, std::slice::from_ref(&s)).unwrap(),
        ])
        .unwrap();
    let counts = parent_counts(std::slice::from_ref(&e));
    assert_eq!(counts[&s], 2);
    assert_eq!(counts[&e], 1);
}
