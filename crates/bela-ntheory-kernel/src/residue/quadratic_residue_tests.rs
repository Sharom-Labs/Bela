use super::*;
#[test]
fn signed_moduli_and_zero_are_checked() {
    for p in [-5, -2, -1] {
        assert!(quadratic_residues(&BigInt::from(p)).unwrap().is_empty());
    }
    assert_eq!(
        quadratic_residues(&BigInt::zero()).unwrap_err(),
        "pow() 3rd argument cannot be 0"
    );
    assert_eq!(
        quadratic_residues(&BigInt::from(7)).unwrap(),
        [0, 1, 2, 4].map(BigInt::from)
    );
}
