use super::*;

fn polynomial(coefficients: &[i64]) -> Dup {
    coefficients
        .iter()
        .map(|c| Coef::Int(BigInt::from(*c)))
        .collect()
}

#[test]
fn cyclotomic_polynomials_are_recognized() {
    for n in 2..400 {
        let f = dup_zz_cyclotomic_poly(n).unwrap();
        assert!(dup_zz_is_cyclotomic(&f).unwrap(), "{n}");
    }
}

#[test]
fn other_symmetric_polynomials_are_not() {
    for f in [
        // (x + 1)**2, (x**2 + 1)*(x**2 + x + 1), (x**2 + x + 1)*(x**2 - x + 1)
        polynomial(&[1, 2, 1]),
        polynomial(&[1, 1, 2, 1, 1]),
        polynomial(&[1, 0, 1, 0, 1]),
        // Roots off the unit circle.
        polynomial(&[1, 3, 1]),
        polynomial(&[1, -1, -1, -1, 1]),
        // Phi_5(x**3) = Phi_5*Phi_15
        polynomial(&[1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]),
        polynomial(&[1, 0, -1]),
    ] {
        assert!(!dup_zz_is_cyclotomic(&f).unwrap());
    }
}
