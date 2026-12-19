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
