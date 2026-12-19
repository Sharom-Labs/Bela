use super::*;

#[test]
fn bernoulli_signs_and_polynomial_coefficients() {
    let half = BigRational::new(BigInt::one(), BigInt::from(2));
    let sixth = BigRational::new(BigInt::one(), BigInt::from(6));
    assert_eq!(
        bernoulli_numbers(2),
        vec![BigRational::one(), half.clone(), sixth.clone()],
    );
    assert_eq!(super::super::seq::bernoulli_number(1), half.clone());
    assert_eq!(bernoulli_poly_coeffs(1), vec![-half, BigRational::one()]);
    assert_eq!(
        bernoulli_poly_coeffs(2),
        vec![sixth, -BigRational::one(), BigRational::one()],
    );
}

#[test]
fn exact_factorials_and_signed_harmonic_orders() {
    assert_eq!(int_factorial(0), BigInt::one());
    assert_eq!(int_factorial(6), BigInt::from(720));
    assert_eq!(int_factorial2(0), BigInt::one());
    assert_eq!(int_factorial2(7), BigInt::from(105));
    assert_eq!(harmonic_rational(0, 2), BigRational::zero());
    assert_eq!(
        harmonic_rational(3, 1),
        BigRational::new(11.into(), 6.into())
    );
    assert_eq!(harmonic_rational(3, 0), BigRational::from_integer(3.into()));
    assert_eq!(
        harmonic_rational(3, -2),
        BigRational::from_integer(14.into())
    );
}
