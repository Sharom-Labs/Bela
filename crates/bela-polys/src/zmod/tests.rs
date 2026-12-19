use super::*;

#[test]
fn crt_and_reconstruction() {
    let x = BigRational::new(BigInt::from(-1234567), BigInt::from(890123));
    let mut crt = Crt::new();
    for p in Primes::new().take(3) {
        let num = residue(x.numer(), p);
        let den = residue(x.denom(), p);
        crt.add_image(&[mul(num, inv(den, p), p)], p);
    }
    assert_eq!(ratrecon(&crt.values[0], &crt.modulus), Some(x));
    let mut crt = Crt::new();
    for p in Primes::new().take(2) {
        crt.add_image(&[residue(&BigInt::from(-5), p)], p);
    }
    assert_eq!(symmetric(&crt.values[0], &crt.modulus), BigInt::from(-5));
}
