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

#[test]
fn reconstruction_keeps_to_its_bounds() {
    for m in 3..120_i64 {
        for x in 0..m {
            let found = ratrecon(&BigInt::from(x), &BigInt::from(m));
            let small = |v: i64| 2 * v * v < m;
            let expected = (1..m)
                .take_while(|&b| small(b))
                .flat_map(|b| (-m..m).map(move |a| (a, b)))
                .find(|&(a, b)| small(a) && (b * x - a) % m == 0 && num_integer::gcd(a, b) == 1);
            let expected = expected.map(|(a, b)| BigRational::new(a.into(), b.into()));
            assert_eq!(found, expected, "{x} modulo {m}");
        }
    }
    let m = BigInt::from(1) << 200;
    assert_eq!(ratrecon_while(&(&m / 3), &m, || false), None);
}
