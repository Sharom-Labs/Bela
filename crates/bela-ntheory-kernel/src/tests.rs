use super::*;

fn b(n: i64) -> BigInt {
    BigInt::from(n)
}

#[test]
fn factorint_matches_known() {
    let n = b(1009) * b(10007) * b(1000003) * b(32) * b(999983) * b(999983);
    let f: Vec<_> = factorint(&n)
        .into_iter()
        .map(|(p, e)| (p.to_string(), e))
        .collect();
    assert_eq!(
        f,
        vec![
            ("2".into(), 5),
            ("1009".into(), 1),
            ("10007".into(), 1),
            ("999983".into(), 2),
            ("1000003".into(), 1)
        ]
    );
    let big: BigInt = (BigInt::from(1) << 64) + 1;
    let f: Vec<_> = factorint(&big)
        .into_iter()
        .map(|(p, _)| p.to_string())
        .collect();
    assert_eq!(f, vec!["274177", "67280421310721"]);
    assert_eq!(factorint(&b(-12)), vec![(b(2), 2), (b(3), 1), (b(-1), 1)]);
}

#[test]
fn counting() {
    assert_eq!(primepi(&b(100)).unwrap(), b(25));
    assert_eq!(primepi(&b(1_000_000)).unwrap(), b(78498));
    assert_eq!(prime(10).unwrap(), b(29));
    assert_eq!(totient(&b(12)), b(4));
    assert_eq!(divisors(&b(12), false), [1, 2, 3, 4, 6, 12].map(b));
    assert_eq!(perfect_power(&b(64)), Some((b(2), 6)));
    assert_eq!(perfect_power(&b(-64)), Some((b(-4), 3)));
    assert_eq!(n_order(&b(3), &b(7)).unwrap(), b(6));
    assert_eq!(primitive_root(&b(19)).unwrap(), Some(b(2)));
    assert_eq!(crt(&[b(3), b(5)], &[b(2), b(3)]), Some((b(8), b(15))));
}
