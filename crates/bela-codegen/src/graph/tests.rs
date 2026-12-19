use super::*;
use bela_core::Context;

fn assoc_ops(g: &Graph) -> usize {
    g.topo_order()
        .into_iter()
        .map(|n| match g.nodes[n].op {
            Op::Assoc(_) => g.nodes[n].args.len() - 1,
            _ => 0,
        })
        .sum()
}

#[test]
fn extracts_shared_sub_products() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (a, b, x, y, z) = (
        c.symbol("a"),
        c.symbol("b"),
        c.symbol("x"),
        c.symbol("y"),
        c.symbol("z"),
    );
    // a*b*x, a*b*y, a*b*z: 6 multiplications, 4 after extracting a*b.
    let roots = [&a * &b * &x, &a * &b * &y, &a * &b * &z];
    let mut g = Graph::from_exprs(&roots);
    assert_eq!(assoc_ops(&g), 6);
    assert_eq!(g.nary_cse(), 1);
    assert_eq!(assoc_ops(&g), 4);
}

#[test]
fn reuses_an_existing_pair_node() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (a, b, x) = (c.symbol("a"), c.symbol("b"), c.symbol("x"));
    let ab = &a + &b;
    let roots = [ab.clone(), &ab + &x];
    let mut g = Graph::from_exprs(&roots);
    assert_eq!(assoc_ops(&g), 3);
    g.nary_cse();
    assert_eq!(assoc_ops(&g), 2);
}

#[test]
fn leaves_minus_one_alone() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let roots = [-(&x * &y), -(&x * &y.sin())];
    let mut g = Graph::from_exprs(&roots);
    assert_eq!(g.nary_cse(), 0);
}
