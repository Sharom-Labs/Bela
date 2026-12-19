use super::*;

fn f(s: &str) -> Option<(i64, i64)> {
    decimal_fraction(s).map(|(n, d)| (n.try_into().unwrap(), d.try_into().unwrap()))
}

#[test]
fn reads_python_decimals() {
    assert_eq!(f("1.5"), Some((3, 2)));
    assert_eq!(f("-0.25"), Some((-1, 4)));
    assert_eq!(f("+2"), Some((2, 1)));
    assert_eq!(f(".5"), Some((1, 2)));
    assert_eq!(f("1."), Some((1, 1)));
    assert_eq!(f("1e3"), Some((1000, 1)));
    assert_eq!(f("15E-1"), Some((3, 2)));
    assert_eq!(f("0.0"), Some((0, 1)));
    assert_eq!(f("-0"), Some((0, 1)));
}

#[test]
fn reads_floats_exactly() {
    assert_eq!(f2(1.5), Some((3, 2)));
    assert_eq!(f2(-0.25), Some((-1, 4)));
    assert_eq!(f2(0.0), Some((0, 1)));
    assert_eq!(f2(-0.0), Some((0, 1)));
    assert_eq!(f2(3.0e10), Some((30_000_000_000, 1)));
    assert_eq!(f2(0.1), Some((3602879701896397, 36028797018963968)));
    assert_eq!(float_fraction(f64::INFINITY), None);
    assert_eq!(float_fraction(f64::NAN), None);
    let (n, d) = float_fraction(f64::MIN_POSITIVE / 4.0).unwrap();
    assert_eq!(
        (n, d),
        (BigInt::from(1u32), BigInt::from(1u32) << 1024usize)
    );
}

fn f2(x: f64) -> Option<(i64, i64)> {
    float_fraction(x).map(|(n, d)| (n.try_into().unwrap(), d.try_into().unwrap()))
}

#[test]
fn leaves_other_forms_to_fraction() {
    for s in [
        "",
        ".",
        "-",
        "1_0",
        "1/2",
        "e5",
        "1e",
        "1e+",
        " 1",
        "1.5.",
        "١",
        "inf",
        "1e9999999",
    ] {
        assert_eq!(f(s), None, "{s:?}");
    }
}

// Compare the precision-bounded path to a literal BigInt power and an exact
// rational conversion at scales large enough to exercise both directed bounds.
proptest::proptest! {
    #[test]
    fn decimal_float_rounds_the_exact_scaled_rational(
        mantissa in -9_999_999i64..=9_999_999,
        magnitude in 0u32..=6000,
        tiny in proptest::bool::ANY,
        prec in 1i64..=192,
    ) {
        let n = BigInt::from(mantissa);
        let scale = BigInt::from(10).pow(magnitude);
        let (p, q, exp) = if tiny { (n.clone(), scale, -BigInt::from(magnitude)) }
            else { (&n * scale, BigInt::from(1), BigInt::from(magnitude)) };
        for rnd in [Rnd::Nearest, Rnd::Floor, Rnd::Ceiling] {
            let exact = mpf::from_rational(&p, &q, prec, rnd).unwrap();
            let actual = mpf::from_decimal_parts(n.clone(), exp.clone(), prec, rnd).unwrap();
            proptest::prop_assert_eq!(actual, exact);
        }
    }
}
