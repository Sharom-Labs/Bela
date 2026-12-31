use super::*;

#[test]
fn the_number_of_monomials_is_a_binomial_coefficient() {
    assert_eq!(monomials(3, 22), Some(2300));
    assert_eq!(monomials(0, 5), Some(1));
    assert_eq!(monomials(5, 0), Some(1));
    assert_eq!(monomials(60, u64::MAX), None);
    assert_eq!(monomials(200, 200), None);
}

#[test]
fn a_numerator_with_too_many_terms_is_not_expanded() {
    let c = Context::new();
    let sum = |name: &str| {
        let terms = (0..10).map(|i| c.symbol(&format!("{name}{i}")));
        c.add_(terms.collect())
    };
    let sums: Vec<Expr> = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"]
        .map(sum)
        .to_vec();
    assert!(can_expand(&c.mul_(sums[..4].to_vec())));
    assert!(!can_expand(&c.mul_(sums.clone())));
    // A power of a sum has far fewer terms than the product of as many sums.
    let short = c.add_(vec![c.symbol("x"), c.one()]);
    assert!(can_expand(&c.pow_(&short, &c.int(100))));
    assert!(!can_expand(&c.pow_(&sums[0], &c.int(100))));
}
