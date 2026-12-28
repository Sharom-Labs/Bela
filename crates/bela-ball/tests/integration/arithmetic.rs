use bela_ball::{Ball, Dyadic, Error, Int, MAX_BITS, Precision, Truth};
use num_rational::BigRational as Q;
use proptest::prelude::*;

fn p(bits: u32) -> Precision {
    Precision::new(bits).unwrap()
}
fn dy(c: i64, e: i64) -> Dyadic {
    Dyadic::new(Int::from(c), e).unwrap()
}
fn ball(m: i64, r: i64, e: i64) -> Ball {
    Ball::new(dy(m, e), dy(r, e)).unwrap()
}
fn q(d: &Dyadic) -> Q {
    if d.exponent() >= 0 {
        Q::from_integer(d.coefficient() << d.exponent() as usize)
    } else {
        Q::new(
            d.coefficient().clone(),
            Int::from(1) << (-d.exponent()) as usize,
        )
    }
}
fn endpoints(b: &Ball) -> (Q, Q) {
    let (l, u) = b.bounds().unwrap();
    (q(&l), q(&u))
}
fn includes(b: &Ball, value: &Q) -> bool {
    let (l, u) = endpoints(b);
    l <= *value && *value <= u
}

#[test]
fn normalization_and_exactness() {
    assert_eq!(dy(-24, -4), dy(-3, -1));
    assert_eq!(dy(0, i64::MAX), dy(0, 0));
    let x = Ball::integer(12).unwrap();
    assert!(
        x.add(&Ball::integer(-12).unwrap(), p(1))
            .unwrap()
            .is_exact()
    );
    assert!(
        Ball::rational(Int::from(3), Int::from(8), p(20))
            .unwrap()
            .is_exact()
    );
    assert!(
        !Ball::rational(Int::from(1), Int::from(3), p(80))
            .unwrap()
            .is_exact()
    );
    assert!(includes(
        &Ball::rational(Int::from(-1), Int::from(3), p(1)).unwrap(),
        &Q::new(Int::from(-1), Int::from(3))
    ));
    assert!(
        !Ball::integer(257)
            .unwrap()
            .add(&Ball::integer(0).unwrap(), p(3))
            .unwrap()
            .is_exact()
    );
    let uncertain = ball(10, 2, 0);
    assert!(!uncertain.sub(&uncertain, p(100)).unwrap().is_exact());
}

#[test]
fn square_roots_and_domains() {
    for (c, e) in [(0, 0), (1, 0), (9, -2), (81, 100), (16, -100)] {
        let value = Ball::exact(dy(c, e));
        let result = value.sqrt(p(100)).unwrap();
        assert!(result.is_exact());
        assert_eq!(
            q(result.midpoint()) * q(result.midpoint()),
            q(value.midpoint())
        );
    }
    assert!(ball(2, 0, 0).sqrt(p(100)).unwrap().radius().coefficient() > &Int::from(0));
    assert_eq!(
        ball(0, 1, 0).sqrt(p(100)).unwrap_err(),
        Error::NegativeSquareRoot
    );
    for (m, r) in [(0, 0), (1, 1), (-1, 1), (0, 5)] {
        assert_eq!(
            ball(1, 0, 0).div(&ball(m, r, 0), p(20)).unwrap_err(),
            Error::DivisionByZero
        );
    }
    assert_eq!(
        Ball::new(dy(1, 0), dy(-1, 0)).unwrap_err(),
        Error::NegativeRadius
    );
}

/// The hull of all products is attained at the ends, whatever their signs.
#[test]
fn products_and_quotients_are_exact_hulls() {
    let intervals: Vec<_> = (-3i64..=3)
        .flat_map(|a| (a..=3).map(move |b| (a, b)))
        .collect();
    let hull = |a: i64, b: i64| Ball::from_bounds(dy(a, 0), dy(b, 0)).unwrap();
    for &(a, b) in &intervals {
        for &(c, d) in &intervals {
            let ends = [a * c, a * d, b * c, b * d];
            let expected = (*ends.iter().min().unwrap(), *ends.iter().max().unwrap());
            let product = hull(a, b).mul(&hull(c, d), p(20)).unwrap();
            let (low, high) = product.bounds().unwrap();
            assert_eq!((low, high), (dy(expected.0, 0), dy(expected.1, 0)));
            if c > 0 || d < 0 {
                // Twelfths, so that the ends divide by 1, 2, and 3.
                let quotient = hull(12 * a, 12 * b).div(&hull(c, d), p(20)).unwrap();
                let ends = [12 * a / c, 12 * a / d, 12 * b / c, 12 * b / d];
                let (low, high) = quotient.bounds().unwrap();
                assert_eq!(low, dy(*ends.iter().min().unwrap(), 0));
                assert_eq!(high, dy(*ends.iter().max().unwrap(), 0));
            }
        }
    }
}

#[test]
fn comparisons_and_touching() {
    let a = ball(0, 1, 0); // [-1,1]
    let b = ball(2, 1, 0); // [1,3]
    assert!(a.overlaps(&b).unwrap());
    assert_eq!(a.less_than(&b).unwrap(), Truth::Unknown);
    assert_eq!(a.less_equal(&b).unwrap(), Truth::True);
    assert_eq!(a.equal(&a).unwrap(), Truth::Unknown);
    assert_eq!(a.equal(&ball(4, 1, 0)).unwrap(), Truth::False);
    assert_eq!(a.less_than(&ball(4, 1, 0)).unwrap(), Truth::True);
    assert_eq!(ball(4, 1, 0).less_equal(&a).unwrap(), Truth::False);
    let one = Ball::integer(1).unwrap();
    assert_eq!(one.less_than(&one).unwrap(), Truth::False);
    assert_eq!(one.less_equal(&one).unwrap(), Truth::True);
    assert_eq!(one.equal(&one).unwrap(), Truth::True);
    assert!(a.contains(&one).unwrap());
    assert_eq!(ball(1, 0, 0).equal(&ball(2, 0, 0)).unwrap(), Truth::False);
}

#[test]
fn checked_limits() {
    assert_eq!(Precision::new(0).unwrap_err(), Error::InvalidPrecision);
    assert_eq!(
        Precision::new(u32::MAX).unwrap_err(),
        Error::InvalidPrecision
    );
    assert_eq!(
        Dyadic::new(Int::from(2), i64::MAX).unwrap_err(),
        Error::ExponentOverflow
    );
    let huge = Ball::exact(dy(1, i64::MAX));
    assert_eq!(
        huge.mul(&ball(1, 0, 1), p(20)).unwrap_err(),
        Error::ExponentOverflow
    );
    assert_eq!(
        huge.div(&ball(1, 0, -1), p(20)).unwrap_err(),
        Error::ExponentOverflow
    );
    assert_eq!(
        huge.add(&ball(1, 0, 0), p(20)).unwrap_err(),
        Error::ResourceLimit
    );
    assert_eq!(
        Dyadic::new(Int::from(1) << MAX_BITS as usize, 0).unwrap_err(),
        Error::ResourceLimit
    );
    assert!(ball(1, 0, i64::MIN).sqrt(p(1)).is_ok());
    assert!(ball(1, 0, i64::MIN + 1).sqrt(p(2)).is_ok());
    assert!(ball(3, 0, i64::MAX).sqrt(p(20)).is_ok());
    // An intermediate exponent subtraction can overflow i64 while the
    // normalized quotient's exponent remains representable.
    assert!(ball(1, 0, i64::MAX).div(&ball(3, 0, -1), p(20)).is_ok());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn arithmetic_contains_exact_rational_ranges(
        m in -1000i64..1000, r in 0i64..80, e in -20i64..20,
        n in -1000i64..1000, s in 0i64..80, f in -20i64..20,
        bits in 1u32..180,
    ) {
        let x=ball(m,r,e); let y=ball(n,s,f); let precision=p(bits);
        let (a,b)=endpoints(&x); let (c,d)=endpoints(&y);
        let sum=x.add(&y,precision).unwrap();
        let difference=x.sub(&y,precision).unwrap();
        let product=x.mul(&y,precision).unwrap();
        let division=if c > Q::from_integer(Int::from(0)) || d < Q::from_integer(Int::from(0)) {
            Some(x.div(&y,precision).unwrap())
        } else { None };
        for i in 0..=4 {
            let u=&a+(&b-&a)*Q::new(Int::from(i),Int::from(4));
            for j in 0..=4 {
                let v=&c+(&d-&c)*Q::new(Int::from(j),Int::from(4));
                prop_assert!(includes(&sum,&(&u+&v)));
                prop_assert!(includes(&difference,&(&u-&v)));
                prop_assert!(includes(&product,&(&u*&v)));
                if let Some(ref result)=division { prop_assert!(includes(result,&(&u/&v))); }
            }
        }
        prop_assert!(sum.contains(&x.add(&y,p(bits+20)).unwrap()).unwrap());
        prop_assert!(product.contains(&x.mul(&y,p(bits+20)).unwrap()).unwrap());
        if let Some(result)=division {
            prop_assert!(result.contains(&x.div(&y,p(bits+20)).unwrap()).unwrap());
        }
        prop_assert!(x.neg().neg().contains(&x).unwrap());
    }
    #[test]
    fn square_root_bounds_are_proved_by_squaring(
        a in 0i64..10000, r in 0i64..10000, e in -100i64..100, bits in 1u32..200,
    ) {
        let x=ball(a+r,r,e);
        let result=x.sqrt(p(bits)).unwrap();
        let (a,b)=endpoints(&x); let (l,u)=endpoints(&result);
        prop_assert!(l >= Q::from_integer(Int::from(0)));
        prop_assert!(&l*&l <= a);
        prop_assert!(&u*&u >= b);
        prop_assert!(result.contains(&x.sqrt(p(bits+20)).unwrap()).unwrap());
    }
    #[test]
    fn certified_comparisons_never_lie(
        m in -50i64..50,r in 0i64..20,n in -50i64..50,s in 0i64..20,
    ) {
        let x=ball(m,r,-3); let y=ball(n,s,-3);
        let (a,b)=endpoints(&x); let (c,d)=endpoints(&y);
        match x.less_than(&y).unwrap() {
            Truth::True => prop_assert!(b<c),
            Truth::False => prop_assert!(a>=d),
            Truth::Unknown => prop_assert!(b>=c && a<d),
        }
        match x.less_equal(&y).unwrap() {
            Truth::True => prop_assert!(b<=c),
            Truth::False => prop_assert!(a>d),
            Truth::Unknown => prop_assert!(b>c && a<=d),
        }
    }
}

#[test]
fn thousands_of_bits_have_certified_bounds() {
    let third = Ball::rational(Int::from(1), Int::from(3), p(4096)).unwrap();
    assert!(includes(&third, &Q::new(Int::from(1), Int::from(3))));
    let root = Ball::integer(2).unwrap().sqrt(p(8192)).unwrap();
    let (lower, upper) = endpoints(&root);
    let two = Q::from_integer(Int::from(2));
    assert!(&lower * &lower < two);
    assert!(&upper * &upper > two);
    assert!(
        root.mul(&root, p(8192))
            .unwrap()
            .contains(&Ball::integer(2).unwrap())
            .unwrap()
    );
}

#[test]
fn exponent_boundaries_do_not_create_spurious_comparison_or_reconstruction_errors() {
    let tiny = ball(1, 0, i64::MIN);
    let huge = ball(1, 0, i64::MAX);
    assert_eq!(tiny.less_than(&huge).unwrap(), Truth::True);
    assert_eq!(tiny.neg().less_than(&huge.neg()).unwrap(), Truth::False);
    let zero = Ball::integer(0).unwrap();
    for x in [tiny, huge, ball(0, 1, i64::MAX), ball(1, 1, i64::MIN)] {
        assert!(x.add(&zero, p(10)).unwrap().contains(&x).unwrap());
    }
}

#[test]
fn extreme_exponent_root_enclosures_are_proved_after_exact_rescaling() {
    // Rescaling avoids constructing integers with 2^63 bits just to prove
    // the extreme-exponent results. All exponent differences are small.
    for exponent in [i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX] {
        for coefficient in [1, 3, 5] {
            for bits in [1, 20] {
                let root = ball(coefficient, 0, exponent).sqrt(p(bits)).unwrap();
                let (lo, hi) = root.bounds().unwrap();
                let scaled_square = |d: &Dyadic| {
                    let scale = 2 * i128::from(d.exponent()) - i128::from(exponent);
                    let numerator = d.coefficient() * d.coefficient();
                    assert!(scale.abs() < 100);
                    if scale >= 0 {
                        Q::from_integer(numerator << scale as usize)
                    } else {
                        Q::new(numerator, Int::from(1) << (-scale) as usize)
                    }
                };
                let exact = Q::from_integer(Int::from(coefficient));
                assert!(scaled_square(&lo) <= exact);
                assert!(scaled_square(&hi) >= exact);
            }
        }
    }
}

#[test]
fn dyadic_binary64_rounding_and_exact_input() {
    for x in [
        0.,
        -0.,
        f64::from_bits(1),
        -f64::from_bits(1),
        f64::MIN_POSITIVE,
        1.0,
        f64::MAX,
    ] {
        assert_eq!(Dyadic::from_f64(x).unwrap().round_f64(), x);
    }
    assert!(Dyadic::from_f64(f64::NAN).is_none());
    assert!(Dyadic::from_f64(f64::INFINITY).is_none());
    let round = |c: i64, e| Dyadic::new(c.into(), e).unwrap().round_f64();
    assert_eq!(round(1, -1075).to_bits(), 0);
    assert_eq!(round(-1, -1075).to_bits(), (-0.0_f64).to_bits());
    assert_eq!(round(3, -1075).to_bits(), 2);
    assert_eq!(round((1_i64 << 53) + 1, -53), 1.0);
    // Just above the subnormal midpoint: pre-rounding to 53 significant
    // bits would turn this into a tie and incorrectly select zero.
    assert_eq!(round((1_i64 << 54) + 1, -1129).to_bits(), 1);
    assert_eq!(round((1_i64 << 54) - 1, 970), f64::INFINITY);
}
