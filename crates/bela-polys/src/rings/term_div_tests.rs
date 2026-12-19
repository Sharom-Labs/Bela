use super::*;

#[test]
fn fused_integer_term_division_matches_separate_remainder_and_quotient() {
    let ring = PolyRing::new(vec![Gen::named("term_div")], Dom::ZZ);
    let owner = SPoly::zero(&ring);
    let numerator_monomial = vec![3];
    let denominator_monomial = vec![1];
    let wide = BigInt::from(1) << 160usize;
    for n in [
        BigInt::from(0),
        17.into(),
        (-18).into(),
        wide.clone(),
        -wide,
    ] {
        for d in [-17, -3, -1, 0, 1, 2, 17] {
            let numerator = Coef::Int(n.clone());
            let denominator = Coef::Int(d.into());
            let actual = owner.term_div(
                (&numerator_monomial, &numerator),
                (&denominator_monomial, &denominator),
            );
            let exact = Dom::ZZ.exquo(&numerator, &denominator);
            let polynomial = owner.new_like([(numerator_monomial.clone(), numerator.clone())]);
            let ground = polynomial.quo_ground(&denominator);
            if d == 0 {
                assert!(matches!(actual, Err(PolyError::ZeroDivision)));
                assert!(matches!(exact, Err(PolyError::ZeroDivision)));
                assert!(matches!(ground, Err(PolyError::ZeroDivision)));
            } else {
                let expected = if Dom::ZZ.rem(&numerator, &denominator).unwrap().is_zero() {
                    Some((vec![2], Dom::ZZ.quo(&numerator, &denominator).unwrap()))
                } else {
                    None
                };
                assert_eq!(actual.unwrap(), expected, "n={n}, d={d}");
                if let Some((_, quotient)) = expected {
                    assert_eq!(exact.unwrap(), quotient, "n={n}, d={d}");
                    assert_eq!(
                        ground.unwrap(),
                        owner.new_like([(numerator_monomial.clone(), quotient),])
                    );
                } else {
                    assert!(matches!(exact, Err(PolyError::ExactQuotientFailed)));
                    assert!(ground.unwrap().is_zero());
                }
            }
        }
    }
    // Monomial rejection still precedes coefficient division by zero.
    assert!(
        owner
            .term_div(
                (&vec![0], &Coef::Int(1.into())),
                (&vec![1], &Coef::Int(0.into()))
            )
            .unwrap()
            .is_none()
    );
}
