use super::*;
fn original_has_subexpr(e: &Expr, p: &Expr) -> bool {
    let nodes = post_order(std::slice::from_ref(e));
    if nodes.contains(p) {
        return true;
    }
    let same = |n: &Expr| match (n.node(), p.node()) {
        (Node::Add(_), Node::Add(_)) | (Node::Mul(_), Node::Mul(_)) => true,
        (Node::Compound(a, _), Node::Compound(b, _)) => a == b,
        _ => false,
    };
    // AssocOp: sums, products and the lattice operations And and Or.
    if !matches!(
        p.node(),
        Node::Add(_) | Node::Mul(_) | Node::Compound(Compound::And | Compound::Or, _)
    ) {
        return false;
    }
    if p.maybe_nc() {
        // The commutative arguments as a subset, the others as a
        // contiguous run.
        let split = |e: &Expr| -> (Vec<Expr>, Vec<Expr>) {
            sympy_args(e).into_iter().partition(crate::assume::commutes)
        };
        let (c, nc) = split(p);
        return nodes.iter().any(|n| {
            if !same(n) {
                return false;
            }
            let (c2, nc2) = split(n);
            c.iter().all(|a| c2.contains(a))
                && (nc.is_empty()
                    || (nc.len() <= nc2.len() && nc2.windows(nc.len()).any(|w| w == nc)))
        });
    }
    // Commutative arguments: a subset test.
    nodes
        .iter()
        .any(|n| same(n) && p.args().iter().all(|a| n.args().contains(a)))
}
#[test]
fn fast_checks_match_full_dag_traversals() {
    let c = Context::new();
    let x = c.symbol("x");
    let wild = c.wild("w", &[], vec![], vec![]).unwrap();
    let mut rows = vec![
        x.clone(),
        wild.clone(),
        c.zero(),
        c.one(),
        c.str_atom("s"),
        c.intern(Node::Add(vec![].into())),
        c.intern(Node::Mul(vec![].into())),
        c.intern(Node::Compound(Compound::And, vec![].into())),
        c.intern(Node::Compound(Compound::Or, vec![].into())),
        c.add_(vec![x.clone(), wild.clone()]),
        c.func_(Func::Sin, vec![x.clone()]),
    ];
    let mut dag = wild;
    for _ in 0..100 {
        dag = c.intern(Node::Func(Func::Sin, vec![dag.clone(), dag].into()));
    }
    rows.push(dag);
    for e in &rows {
        assert_eq!(
            has_wild(e),
            post_order(std::slice::from_ref(e)).iter().any(is_wild_atom)
        );
        for p in &rows {
            assert_eq!(has_subexpr(e, p), original_has_subexpr(e, p));
        }
    }
}
