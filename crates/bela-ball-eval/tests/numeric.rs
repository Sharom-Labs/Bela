//! `numeric`: printed digits are certified, zeros are exact, and values that
//! cannot be separated from zero are bounds.
use num_rational::BigRational as Q;
use proptest::prelude::*;
use bela_ball_eval::{Numeric, decimal_text, numeric};
use bela_core::Context;

fn parse(text: &str) -> Q {
    let (mantissa, exponent) = text.split_once('e').unwrap_or((text, "0"));
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let point = mantissa.find('.').map_or(0, |i| mantissa.len() - i - 1) as i32;
    let scale = exponent.parse::<i32>().unwrap() - point;
    let ten = Q::from_integer(10.into());
    Q::from_integer(digits.parse().unwrap()) * num_traits_pow(ten, scale)
}

fn num_traits_pow(base: Q, exponent: i32) -> Q {
    let mut out = Q::from_integer(1.into());
    for _ in 0..exponent.unsigned_abs() {
        out *= &base;
    }
    if exponent < 0 { out.recip() } else { out }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn printed_digits_round_the_exact_value(
        n in -1_000_000_000_000i64..1_000_000_000_000,
        d in 1i64..1_000_000,
        scale in -40i32..40,
        digits in 1u32..40,
    ) {
        let c = Context::global();
        let exact = Q::new(n.into(), d.into()) * num_traits_pow(Q::from_integer(10.into()), scale);
        let e = c.rational(exact.numer().clone(), exact.denom().clone()).unwrap();
        match numeric(&e, digits).unwrap() {
            Numeric::Zero => prop_assert_eq!(n, 0),
            Numeric::Digits { decimal, .. } => {
                let text = decimal_text(&decimal);
                let printed = parse(&text);
                let ulp = num_traits_pow(Q::from_integer(10.into()), decimal.exponent as i32);
                let error = (printed - &exact) * Q::from_integer(2.into());
                prop_assert!(error.clone() <= ulp.clone() && -error <= ulp, "{text} vs {exact}");
                let mantissa = text.split('e').next().unwrap();
                let shown = mantissa.chars().filter(char::is_ascii_digit).count() as u32;
                prop_assert_eq!(shown - leading_zeros(&text), digits);
            }
            Numeric::Bound { .. } => prop_assert!(false, "an exact nonzero rational is never a bound"),
        }
    }
}

fn leading_zeros(text: &str) -> u32 {
    let mantissa = text.split('e').next().unwrap();
    mantissa
        .chars()
        .filter(|c| c.is_ascii_digit())
        .take_while(|c| *c == '0')
        .count() as u32
}

#[test]
fn square_root_of_two_has_fifteen_certified_digits() {
    let c = Context::global();
    let e = c.pow_(&c.integer(2), &c.rational(1, 2).unwrap());
    assert_eq!(numeric(&e, 15).unwrap().text(), "1.41421356237310");
}

#[test]
fn an_unprovable_zero_is_a_bound_not_digits() {
    // sqrt(2 + sqrt(3)) = (sqrt(6) + sqrt(2))/2, a denesting identity.
    let c = Context::global();
    let half = c.rational(1, 2).unwrap();
    let sqrt = |e| c.pow_(&e, &half);
    let left = sqrt(c.add([c.integer(2), sqrt(c.integer(3))]).unwrap());
    let right = c
        .mul([
            half.clone(),
            c.add([sqrt(c.integer(6)), sqrt(c.integer(2))]).unwrap(),
        ])
        .unwrap();
    let result = numeric(&c.sub(&left, &right).unwrap(), 15).unwrap();
    assert!(matches!(result, Numeric::Bound { exponent, .. } if exponent < -1000));
    assert!(result.text().starts_with("|value| < 10⁻"));
}

/// The powers of ten in `10^j < value < 10^k`.
fn powers(text: &str) -> (i32, i32) {
    let plain: String = text
        .chars()
        .map(|c| match "\u{207b}\u{2070}\u{b9}\u{b2}\u{b3}\u{2074}\u{2075}\u{2076}\u{2077}\u{2078}\u{2079}"
            .chars()
            .position(|d| d == c)
        {
            Some(i) => "-0123456789".as_bytes()[i] as char,
            None => c,
        })
        .collect();
    let power = |s: &str| s.strip_prefix("10").unwrap().parse().unwrap();
    let parts: Vec<&str> = plain.split(" < ").collect();
    (power(parts[0]), power(parts[2]))
}

#[test]
fn a_size_is_bounded_from_both_sides() {
    for e in (-900i64..900).step_by(7).chain(-12..12) {
        for c in [1i64, 3, 1023, -1, -7] {
            let x = bela_ball_eval::Dyadic::new(bela_ball_eval::Int::from(c), e).unwrap();
            let text = bela_ball_eval::bound_text(&bela_ball_eval::Ball::exact(x)).unwrap();
            assert_eq!(text.contains("-value"), c < 0, "{text}");
            let (low, high) = powers(&text);
            let size = Q::from_integer(c.abs().into())
                * num_traits_pow(Q::from_integer(2.into()), e as i32);
            let ten = |k: i32| num_traits_pow(Q::from_integer(10.into()), k);
            assert!(ten(low) < size && size < ten(high), "{c} 2^{e}: {text}");
            assert!(high - low <= 2, "{text}");
        }
    }
}
