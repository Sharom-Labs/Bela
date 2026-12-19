use super::*;

fn v(xs: &[i64]) -> Vec<BigInt> {
    xs.iter().map(|&x| BigInt::from(x)).collect()
}

#[test]
fn inverts_mod_composite_and_prime() {
    let m = v(&[1, 2, 3, 5]);
    assert_eq!(
        matrix_inv_mod(&m, 2, &BigInt::from(26)),
        Some(v(&[21, 2, 3, 25]))
    );
    assert_eq!(
        matrix_inv_mod(&v(&[1, 2, 3, 4]), 2, &BigInt::from(5)),
        Some(v(&[3, 1, 4, 2]))
    );
    assert_eq!(matrix_inv_mod(&v(&[1, 2, 2, 4]), 2, &BigInt::from(6)), None);
    assert_eq!(matrix_inv_mod(&v(&[2, 0, 0, 1]), 2, &BigInt::from(4)), None);
}

#[test]
fn inverts_integers() {
    assert_eq!(
        invert(&BigInt::from(3), &BigInt::from(7)),
        Some(BigInt::from(5))
    );
    assert_eq!(
        invert(&BigInt::from(-3), &BigInt::from(7)),
        Some(BigInt::from(2))
    );
    assert_eq!(invert(&BigInt::from(2), &BigInt::from(4)), None);
}
