use super::*;

#[test]
fn zero_heuristic_operands_return_errors_without_integer_division_panics() {
    for n in 1..=3 {
        let ring = PolyRing::new(
            (0..n).map(|i| Gen::named(&format!("x{i}"))).collect(),
            Dom::ZZ,
        );
        let zero = SPoly::zero(&ring);
        let one = SPoly::one(&ring);
        for (f, g) in [(&zero, &one), (&one, &zero), (&zero, &zero)] {
            assert!(matches!(heugcd(f, g), Err(PolyError::ZeroDivision)));
        }
    }
}

#[test]
fn heuristic_gcd_without_generators_is_an_index_error() {
    let ring = PolyRing::new(vec![], Dom::ZZ);
    let one = SPoly::one(&ring);
    assert!(
        matches!(heugcd(&one, &one), Err(PolyError::Other(message)) if message == "IndexError: tuple index out of range")
    );
}

#[test]
fn the_heuristic_ends_at_the_work_limit() {
    let ring = PolyRing::new(vec![Gen::named("x"), Gen::named("y")], Dom::ZZ);
    let poly = |shift: usize| {
        let terms = (0..30).map(|i| {
            let long = (BigInt::from(1) << (900 + shift * i)) + i + 1;
            (vec![i, 40 * (i % 3)], Coef::Int(long))
        });
        SPoly::from_terms(&ring, terms.collect::<Vec<_>>())
    };
    let (f, g) = (poly(1), poly(2));
    let mut result = None;
    let found = bela_par::work::limited(1000, || result = Some(heugcd_heuristic(&f, &g)));
    assert!(found.is_none() && matches!(result, Some(Err(PolyError::NotImplemented(_)))));
}
