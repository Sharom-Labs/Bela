use super::*;
use crate::expr::Compound;

// The original recursive predicate is deliberately retained only here as
// an independent semantic reference on bounded expressions.
fn original(c: &Context, e: &Expr, coeffs: &[Expr], vs: &[Expr]) -> bool {
    if matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    ) || coeffs.contains(e)
        || vs.contains(e)
    {
        return true;
    }
    let fs = c.free_symbols(e);
    if !coeffs.iter().chain(vs).any(|s| fs.contains(s)) {
        return true;
    }
    match e.node() {
        Node::Add(_) | Node::Mul(_) | Node::Pow(_) => {
            e.args().iter().all(|a| original(c, a, coeffs, vs))
        }
        _ => false,
    }
}

#[test]
fn polynomial_predicate_preserves_original_free_symbol_and_binding_rules() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let (x, y, a) = (c.symbol("x"), c.symbol("y"), c.symbol("a"));
    let sin = c.mf(Func::Sin, &x);
    let lambda = |var: &Expr| {
        c.intern(Node::Compound(
            Compound::Lambda,
            vec![c.tuple_(vec![var.clone()]), sin.clone()].into(),
        ))
    };
    let subs = c.intern(Node::Compound(
        Compound::Subs,
        vec![
            sin.clone(),
            c.tuple_(vec![x.clone()]),
            c.tuple_(vec![y.clone()]),
        ]
        .into(),
    ));
    let mut expressions = vec![
        x.clone(),
        y.clone(),
        sin.clone(),
        lambda(&x),
        lambda(&y),
        subs,
        c.int(3),
        c.rational(1, 3).unwrap(),
        c.float(0.5),
        c.imaginary_unit(),
        c.special(Special::Pi),
        c.pow_(&x, &y),
        c.pow_(&x, &c.int(-1)),
    ];
    let originals = expressions.clone();
    for e in &originals {
        expressions.push(c.add_(vec![e.clone(), a.clone()]));
        expressions.push(c.mul_(vec![e.clone(), a.clone()]));
        expressions.push(c.pow_(e, &c.int(2)));
    }
    for coeffs in [vec![], vec![a.clone()], vec![sin.clone()]] {
        for vs in [
            vec![],
            vec![x.clone()],
            vec![y.clone()],
            vec![x.clone(), y.clone()],
        ] {
            for e in &expressions {
                assert_eq!(
                    c.heurisch_polynomial_like(e, &coeffs, &vs),
                    original(&c, e, &coeffs, &vs),
                    "expression={e}, coeffs={coeffs:?}, vs={vs:?}"
                );
            }
        }
    }
    // In particular, x bound inside a coefficient is not an obstruction.
    assert!(c.heurisch_polynomial_like(&lambda(&x), &[], std::slice::from_ref(&x)));
    assert!(!c.heurisch_polynomial_like(&lambda(&y), &[], std::slice::from_ref(&x)));
}

#[test]
fn polynomial_predicate_visits_shared_dag_once_without_recursive_stack_growth() {
    let c = Context::new();
    crate::test_support::install_subsystems();
    let x = c.symbol("x");
    let mut shared = x.clone();
    for _ in 0..crate::recursion::MAX_DEPTH + 20 {
        // Unevaluated repeated sums share each child. A recursive tree
        // walk would do exponentially much work on this linear-size DAG.
        shared = c.intern(Node::Add(vec![shared.clone(), shared].into()));
    }
    assert!(c.heurisch_polynomial_like(&shared, &[], std::slice::from_ref(&x)));
    let invalid = c.intern(Node::Mul(vec![shared, c.mf(Func::Sin, &x)].into()));
    assert!(!c.heurisch_polynomial_like(&invalid, &[], &[x]));
}

#[test]
fn monomials_are_counted_before_they_are_made() {
    let c = Context::new();
    let variables: Vec<Expr> = (0..12).map(|i| c.symbol(&format!("v{i}"))).collect();
    for n in 0..5 {
        for degree in 0..5 {
            let made = itermonomials(&c, &variables[..n], degree, |_| true).unwrap();
            assert_eq!(monomials(n, degree as u64), Some(made.len()));
        }
    }
    // Billions of them, outside of any limit on the work.
    assert!(itermonomials(&c, &variables, 40, |_| true).is_none());
    assert!(itermonomials(&c, &variables, i64::MAX, |_| true).is_none());
}
