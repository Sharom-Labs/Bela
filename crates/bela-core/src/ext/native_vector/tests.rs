use super::*;

#[test]
fn ordinary_scalars_never_require_the_vector_owner() {
    let c = Context::new();
    let x = c.symbol("x");
    let y = c.symbol("y");
    let sum = c.add_(vec![x.clone(), y]);
    assert_eq!(post_add(&c, sum.clone()), sum);
    assert_eq!(conjugate(&c, &sum), None);
    assert_eq!(derivative(&c, &sum, &x).unwrap(), None);
    assert_eq!(ordered_terms(&sum), None);
    assert_eq!(ordered_factors(&sum), None);
    assert!(map_components(&c, &sum, &|_| panic!("scalar callback")).is_err());
}
