use super::*;
use bela_par::work::limited;

/// `f(x0) + f(x1) + ...` with `n` terms, which are no monomials.
fn sum(c: &Context, f: Func, n: usize) -> Expr {
    let term = |i| c.func_(f, vec![c.symbol(&format!("x{i}"))]);
    c.add_((0..n).map(term).collect())
}

fn terms(e: &Expr) -> usize {
    match e.node() {
        Node::Add(terms) => terms.len(),
        _ => 1,
    }
}

#[test]
fn the_work_of_a_product_grows_with_what_is_built() {
    let c = Context::new();
    let used = |n: usize| {
        let product = c.mul_(vec![sum(&c, Func::Sin, n), sum(&c, Func::Cos, n)]);
        let (expanded, used) = limited(1 << 40, || c.expand_mul_method(&product));
        assert_eq!(terms(&expanded), n * n);
        used.unwrap() as usize
    };
    for n in [2, 5, 20] {
        assert!(used(n) >= (TERM + 2 * FACTOR) * n * n);
    }
}

#[test]
fn a_product_too_large_to_hold_is_refused_only_where_work_is_limited() {
    let c = Context::new();
    let (a, b) = (sum(&c, Func::Sin, 1001), sum(&c, Func::Cos, 1001));
    let product = c.mul_(vec![a, b]);
    let (same, used) = limited(u64::MAX - 1, || c.expand_mul_method(&product));
    assert!(used.is_none());
    assert!(same == product);
    // Without a limit nothing is refused.
    let (a, b) = (sum(&c, Func::Sin, 40), sum(&c, Func::Cos, 40));
    let small = c.mul_(vec![a, b]);
    let (same, used) = limited(100, || c.expand_mul_method(&small));
    assert!(used.is_none());
    assert!(same == small);
    assert_eq!(terms(&c.expand_mul_method(&small)), 1600);
}
