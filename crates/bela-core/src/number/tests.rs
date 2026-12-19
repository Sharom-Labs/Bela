use super::*;

fn r(n: i64, d: i64) -> Number {
    Number::rational(n.into(), d.into()).unwrap()
}

#[test]
fn big_integer_hash_reads_little_endian_bytes() {
    for v in [
        BigInt::from(1u8) << 64usize,
        (BigInt::from(1u8) << 64usize) + 255,
        -(BigInt::from(255u8) << 70usize),
        BigInt::from(3u8).pow(400),
        -(BigInt::from(7u8).pow(123)) - 1,
    ] {
        let (sign, bytes) = v.to_bytes_le();
        let expected = crate::hash::hash_bytes(0x12 + sign as u64, &bytes);
        assert_eq!(Integer::Big(Box::new(v)).hash64(), expected);
    }
}

#[test]
fn small_overflow_promotes_and_demotes() {
    let big = Integer::Small(i64::MAX).add(&Integer::ONE);
    assert!(matches!(big, Integer::Big(_)));
    assert_eq!(big.add(&Integer::Small(-1)), Integer::Small(i64::MAX));
    assert!(matches!(Integer::Small(i64::MIN).neg(), Integer::Big(_)));
}

#[test]
fn rationals_normalize() {
    assert_eq!(r(2, 4), r(1, 2));
    assert_eq!(r(3, -6), r(-1, 2));
    assert_eq!(r(4, 2), Number::int(2));
    assert_eq!(Number::rational(1.into(), 0.into()), None);
    assert_eq!(r(1, 2).add(&r(1, 2)).unwrap(), Number::one());
    assert_eq!(r(2, 3).mul(&Number::int(3)).unwrap(), Number::int(2));
}

#[test]
fn inline_rational_matches_arbitrary_precision() {
    let check = |n: i64, d: i64| {
        let actual = Number::rational(n.into(), d.into());
        if d == 0 {
            assert_eq!(actual, None);
        } else {
            let expected = Number::from_big_rational(BigRational::new(n.into(), d.into()));
            let actual = actual.unwrap();
            assert_eq!(actual, expected, "{n}/{d}");
            assert_eq!(actual.hash64(), expected.hash64(), "{n}/{d}");
        }
    };
    let edges = [
        i64::MIN,
        i64::MIN + 1,
        -2,
        -1,
        0,
        1,
        2,
        i64::MAX - 1,
        i64::MAX,
    ];
    for n in edges {
        for d in edges {
            check(n, d);
        }
    }
    let mut state = 0x1285_f79a_b325_67cdu64;
    for _ in 0..10_000 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let n = state as i64;
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        check(n, state as i64);
    }
}

#[test]
fn integer_powers() {
    assert_eq!(
        Number::int(2).pow_integer(&10.into()),
        Some(Number::int(1024))
    );
    assert_eq!(Number::int(2).pow_integer(&(-2).into()), Some(r(1, 4)));
    assert_eq!(Number::zero().pow_integer(&(-1).into()), None);
    assert_eq!(
        Number::int(-1).pow_integer(&Integer::from_big(BigInt::from(10).pow(30))),
        Some(Number::one())
    );
    assert_eq!(Number::int(3).pow_integer(&1_000_000.into()), None);
}

#[test]
fn floats() {
    assert!(Number::float(f64::NAN).is_none());
    assert_eq!(Number::float(-0.0), Number::float(0.0));
    assert_eq!(
        Number::int(1).add(&Number::float(0.5).unwrap()),
        Number::float(1.5)
    );
    assert!(!Number::float(1.0).unwrap().is_one());
}

#[test]
fn display() {
    assert_eq!(r(-3, 4).to_string(), "-3/4");
    // str(Float(2.0)), as SymPy prints it.
    assert_eq!(Number::float(2.0).unwrap().to_string(), "2.00000000000000");
    assert_eq!(
        Number::float(0.25).unwrap().to_string(),
        "0.250000000000000"
    );
}

#[test]
fn fraction_addition_agrees_with_big_rationals_across_word_limits() {
    let values = [
        r(4, 5),
        r(-3, 5),
        r(3, 7),
        r(-3, 7),
        r(i64::MIN, 3),
        r(i64::MAX, 2),
        r(1, i64::MAX),
        r(1, i64::MAX - 1),
    ];
    for a in &values {
        for b in &values {
            let expected = a.to_big_rational().unwrap() + b.to_big_rational().unwrap();
            assert_eq!(a.add(b), Some(Number::from_big_rational(expected)));
        }
    }
}
