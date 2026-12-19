use super::*;
use crate::Context;
use proptest::prelude::*;

proptest! {
    #[test]
    fn printing_order_matches_dense_laurent_monomial_order(
        monomials in proptest::collection::btree_set(any::<[i8; 4]>().prop_map(|p| p.map(|x| x % 4)), 3..18),
    ) {
        let c = Context::new();
        let generators = ["a", "b", "x", "y"].map(|name| c.symbol(name));
        let mut terms: Vec<_> = monomials.into_iter().map(|powers| {
            let factors = generators.iter().zip(powers).map(|(g, p)| c.pow_(g, &c.int(i64::from(p))));
            (powers, c.mul_(factors.collect()))
        }).collect();
        let sum = c.add_(terms.iter().map(|(_, term)| term.clone()).collect());
        use MonomialOrder::*;
        for order in [Lex, Grlex, Grevlex, Ilex, Igrlex, Igrevlex] {
            let key = |p: &[i8; 4]| {
                let total: i8 = p.iter().sum();
                let [a, b, x, y] = *p;
                match order {
                    Lex => [0, -a, -b, -x, -y],
                    Grlex => [-total, -a, -b, -x, -y],
                    Grevlex => [-total, y, x, b, a],
                    Ilex => [0, a, b, x, y],
                    Igrlex => [total, a, b, x, y],
                    Igrevlex => [total, -y, -x, -b, -a],
                }
            };
            terms.sort_by_key(|(powers, _)| key(powers));
            let expected: Vec<_> = terms.iter().map(|(_, term)| term.clone()).collect();
            prop_assert_eq!(&ordered_terms_with(&sum, Some((order, false)))[..], &expected[..]);
            prop_assert_eq!(ordered_terms_with(&sum, Some((order, true))), expected.into_iter().rev().collect::<Vec<_>>());
        }
    }
}

#[test]
fn unknown_piecewise_commutativity_is_not_a_polynomial_generator() {
    let c = Context::new();
    let truth = c.special(Special::True);
    let pw = c.piecewise(
        vec![(c.zero(), c.symbol("p")), (truth.clone(), truth)],
        true,
    );
    let e = c.sub_(&c.int(-1), &pw);
    let (_, generators) = as_terms(&e);
    assert!(generators.is_empty());
    assert_eq!(ordered_terms(&e)[0], c.int(-1));
}

#[test]
fn nan_coefficient_has_two_nan_components() {
    let c = Context::new();
    for special in [Special::NaN, Special::ComplexInfinity] {
        let (terms, _) = as_terms(&c.special(special));
        assert!(terms[0].coeff.re.is_nan());
        assert!(terms[0].coeff.im.is_nan());
    }
}
