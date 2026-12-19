use super::*;

fn reference(n: &BigInt, bases: &[BigInt]) -> bool {
    if *n < big(2) || (*n > big(2) && n.is_even()) {
        return false;
    }
    bases.iter().all(|base| {
        let b = if base >= n { base % n } else { base.clone() };
        b < big(2) || is_strong_prp_raw(n, &b)
    })
}

#[test]
fn word_dispatch_matches_bigint_for_signed_and_oversized_bases() {
    let huge = (BigInt::one() << 129) + 325;
    let bases = vec![
        big(-17),
        big(0),
        big(1),
        big(2),
        big(3),
        big(325),
        BigInt::from(u64::MAX),
        huge,
        -(BigInt::one() << 130_usize),
    ];
    let mut candidates: Vec<BigInt> = (-3..2049).map(big).collect();
    candidates.extend(
        [
            1373653_u64,
            3215031751,
            (1 << 61) - 1,
            u64::MAX - 58,
            u64::MAX,
        ]
        .map(BigInt::from),
    );
    candidates.extend([(BigInt::one() << 64) + 13, (BigInt::one() << 127) - 1]);
    for n in candidates {
        for base in &bases {
            let singleton = std::slice::from_ref(base);
            assert_eq!(
                mr(&n, singleton),
                reference(&n, singleton),
                "n={n}, base={base}"
            );
        }
        assert_eq!(mr(&n, &bases), reference(&n, &bases), "n={n}");
        assert_eq!(mr(&n, &[]), reference(&n, &[]), "empty bases, n={n}");
    }
}
