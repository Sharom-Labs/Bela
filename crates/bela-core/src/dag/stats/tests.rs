use super::*;
use crate::Context;

#[test]
fn dag_and_tree_counts() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    // s = sin(x + y) is shared by both factors of s * (s + 1).
    let s = (&x + &y).sin();
    let e = &s * (&s + 1);
    let st = stats(&[e]);
    assert_eq!(st.ops[&(Op::Add, 2)], Count { dag: 2, tree: 3 });
    assert_eq!(st.ops[&(Op::Func(Func::Sin), 1)], Count { dag: 1, tree: 2 });
    assert_eq!(st.ops[&(Op::Mul, 2)], Count { dag: 1, tree: 1 });
    assert_eq!(st.dag_ops(), 4);
    assert_eq!(st.tree_ops(), 6);
    // DAG: x, y, x+y, sin, 1, s+1, product.
    assert_eq!(st.dag_nodes, 7);
    assert_eq!(st.tree_nodes, 11);
}

#[test]
fn exponential_tree_saturates_safely() {
    let c = Context::new();
    let mut e = c.symbol("x");
    // Each level doubles the tree: e -> e * (e + 1).
    for _ in 0..200 {
        e = &e * (&e + 1);
    }
    let st = stats(&[e]);
    assert!(st.dag_nodes < 1000);
    assert_eq!(st.tree_nodes, u128::MAX);
}
