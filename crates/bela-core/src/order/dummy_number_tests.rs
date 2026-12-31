//! The number of a dummy can be another one in the next process. Where
//! something else tells two expressions apart, it must not decide their order.
use super::*;
use crate::Context;

/// `Subs(gamma(xi), xi, x - 1)` and `Subs(gamma(xi), xi, x + 1)`, each with a dummy of
/// its own.
fn values(c: &Context, numbers: [i64; 2]) -> [Expr; 2] {
    let x = c.symbol("x");
    [(-1, numbers[0]), (1, numbers[1])].map(|(shift, number)| {
        let xi = c
            .dummy_indexed(Some("xi"), &[], Some(number.into()))
            .unwrap();
        let point = c.add_(vec![x.clone(), c.int(shift)]);
        let value = c.func_(Func::Gamma, vec![xi.clone()]);
        c.subs_new(&value, vec![xi], vec![point]).unwrap()
    })
}

#[test]
fn the_order_and_the_sign_are_the_same_with_other_numbers() {
    let c = Context::new();
    let results = [[5, 9], [9, 5]].map(|numbers| {
        let [a, b] = values(&c, numbers);
        let (key_a, key_b) = (sort_key(&a), sort_key(&b));
        let difference = c.add_(vec![a, c.neg_(&b)]);
        (key_a.cmp(&key_b), c.could_extract_minus_sign(&difference))
    });
    assert_eq!(results[0], results[1]);
    assert_ne!(results[0].0, Ordering::Equal);
}

#[test]
fn the_number_decides_between_dummies_that_are_equal_otherwise() {
    let c = Context::new();
    let [a, b] = [3, 4].map(|n| c.dummy_indexed(Some("t"), &[], Some(n.into())).unwrap());
    let sine = |e: &Expr| c.func_(Func::Sin, vec![e.clone()]);
    assert_eq!(sort_key(&a).cmp(&sort_key(&b)), Ordering::Less);
    assert_eq!(
        sort_key(&sine(&b)).cmp(&sort_key(&sine(&a))),
        Ordering::Greater
    );
}
