use num_rational::BigRational as Q;
use proptest::prelude::*;
use bela_ball::{Ball, Dyadic, Error, Int, Precision};

fn p(n: u32) -> Precision {
    Precision::new(n).unwrap()
}
fn point(c: i64, e: i64) -> Ball {
    Ball::exact(Dyadic::new(Int::from(c), e).unwrap())
}
fn q(x: &Dyadic) -> Q {
    if x.exponent() >= 0 {
        Q::from_integer(x.coefficient() << x.exponent() as usize)
    } else {
        Q::new(
            x.coefficient().clone(),
            Int::from(1) << (-x.exponent()) as usize,
        )
    }
}
fn bounds(x: &Ball) -> (Q, Q) {
    let (a, b) = x.bounds().unwrap();
    (q(&a), q(&b))
}
fn overlaps_reference(x: &Ball, lo: Q, hi: Q) {
    let (a, b) = bounds(x);
    assert!(
        a <= hi && lo <= b,
        "native [{a},{b}] versus reference [{lo},{hi}]"
    );
}
fn rational(n: i64, d: i64) -> Q {
    Q::new(Int::from(n), Int::from(d))
}
fn abs(x: Q) -> Q {
    if x < rational(0, 1) { -x } else { x }
}
// Independent exact rational partial sums; |x|<=1/4 and 80 terms.
// The deliberately generous 2*first-omitted bound covers every remainder.
fn reference(x: Q, kind: &str) -> (Q, Q) {
    let mut term = if kind == "cos" || kind == "exp" {
        rational(1, 1)
    } else {
        x.clone()
    };
    let mut sum = term.clone();
    let square = &x * &x;
    let mut power = x.clone();
    for j in 1..=80i64 {
        term = match kind {
            "exp" => &term * &x / rational(j, 1),
            "sin" => -&term * &square / rational((2 * j) * (2 * j + 1), 1),
            "cos" => -&term * &square / rational((2 * j - 1) * (2 * j), 1),
            "atan" | "log" => {
                power = &power * &square;
                let t = &power / rational(2 * j + 1, 1);
                if kind == "atan" && j % 2 == 1 { -t } else { t }
            }
            _ => unreachable!(),
        };
        if j == 80 {
            let radius = abs(term) * rational(if kind == "log" { 3 } else { 2 }, 1);
            if kind == "log" {
                sum *= rational(2, 1);
            }
            return (&sum - &radius, &sum + &radius);
        }
        sum += &term;
    }
    unreachable!()
}

#[test]
fn exact_cases_domains_and_resource_limits() {
    let zero = Ball::integer(0).unwrap();
    let one = Ball::integer(1).unwrap();
    for result in [zero.exp(p(50)).unwrap(), zero.cos(p(50)).unwrap()] {
        assert!(result.is_exact());
        assert!(result.contains(&one).unwrap());
    }
    for result in [
        zero.sin(p(50)).unwrap(),
        zero.atan(p(50)).unwrap(),
        one.log(p(50)).unwrap(),
    ] {
        assert!(result.is_exact());
        assert!(result.contains(&zero).unwrap());
    }
    for x in [
        zero.clone(),
        point(-1, 0),
        Ball::new(Dyadic::integer(1).unwrap(), Dyadic::integer(1).unwrap()).unwrap(),
    ] {
        assert_eq!(x.log(p(50)).unwrap_err(), Error::NonPositiveLogarithm);
    }
    assert_eq!(
        point(1, 100).exp(p(50)).unwrap_err(),
        Error::ExponentOverflow
    );
    assert_eq!(
        point(1, 300000).sin(p(50)).unwrap_err(),
        Error::ResourceLimit
    );
    assert_eq!(Ball::pi(p(250000)).unwrap_err(), Error::ResourceLimit);
}

#[test]
fn independent_rational_series_and_machin_identity() {
    for c in [-3, -1, 0, 1, 3] {
        let x = point(c, -4);
        let value = q(x.midpoint());
        for (kind, result) in [
            ("exp", x.exp(p(100)).unwrap()),
            ("sin", x.sin(p(100)).unwrap()),
            ("cos", x.cos(p(100)).unwrap()),
            ("atan", x.atan(p(100)).unwrap()),
        ] {
            let (lo, hi) = reference(value.clone(), kind);
            overlaps_reference(&result, lo, hi);
        }
        // log((1+t)/(1-t)) = 2*atanh(t), independently summed exactly.
        let t = point(c, -4);
        let one = Ball::integer(1).unwrap();
        let arg = one
            .add(&t, p(180))
            .unwrap()
            .div(&one.sub(&t, p(180)).unwrap(), p(180))
            .unwrap();
        let (lo, hi) = reference(value, "log");
        overlaps_reference(&arg.log(p(100)).unwrap(), lo, hi);
    }
    let (a, b) = reference(rational(1, 5), "atan");
    let (c, d) = reference(rational(1, 239), "atan");
    overlaps_reference(
        &Ball::pi(p(100)).unwrap(),
        a * rational(16, 1) - d * rational(4, 1),
        b * rational(16, 1) - c * rational(4, 1),
    );
}

#[test]
fn interior_extrema_wide_intervals_and_large_phase() {
    let zero = Ball::integer(0).unwrap();
    let one = Ball::integer(1).unwrap();
    let pi = Ball::pi(p(180)).unwrap();
    let halfpi = pi.div(&Ball::integer(2).unwrap(), p(180)).unwrap();
    assert!(halfpi.sin(p(100)).unwrap().contains(&one).unwrap());
    assert!(pi.cos(p(100)).unwrap().contains(&one.neg()).unwrap());
    let wide = Ball::new(Dyadic::integer(0).unwrap(), Dyadic::integer(4).unwrap()).unwrap();
    assert!(wide.sin(p(100)).unwrap().contains(&one).unwrap());
    assert!(wide.cos(p(100)).unwrap().contains(&one.neg()).unwrap());
    // Reduction uncertainty is retained, including a huge integer multiple.
    let shift = pi
        .mul(&Ball::integer(Int::from(1) << 150usize).unwrap(), p(350))
        .unwrap();
    assert!(shift.sin(p(100)).unwrap().contains(&zero).unwrap());
    let near_one = Ball::exact(Dyadic::new((Int::from(1) << 300usize) - 1, -300).unwrap());
    let logged = near_one.log(p(100)).unwrap();
    assert!(logged.exp(p(120)).unwrap().overlaps(&near_one).unwrap());
    assert!(logged.radius().exponent() < -350);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn identities_sign_symmetries_and_accuracy(c in -64i64..64,e in -8i64..-3,bits in 16u32..70) {
        let x=point(c,e); let precision=p(bits);
        let one=Ball::integer(1).unwrap();
        let sin=x.sin(precision).unwrap(); let cos=x.cos(precision).unwrap();
        prop_assert!(sin.mul(&sin,p(bits+20)).unwrap().add(&cos.mul(&cos,p(bits+20)).unwrap(),p(bits+20)).unwrap().contains(&one).unwrap());
        prop_assert!(sin.neg().overlaps(&x.neg().sin(precision).unwrap()).unwrap());
        prop_assert!(cos.overlaps(&x.neg().cos(precision).unwrap()).unwrap());
        prop_assert!(x.atan(precision).unwrap().neg().overlaps(&x.neg().atan(precision).unwrap()).unwrap());
        let exp=x.exp(precision).unwrap();
        prop_assert!(exp.log(p(bits+20)).unwrap().overlaps(&x).unwrap());
        prop_assert!(exp.mul(&x.neg().exp(precision).unwrap(),p(bits+20)).unwrap().contains(&one).unwrap());
        for result in [sin,cos,x.atan(precision).unwrap(),exp] {
            let (lo,hi)=bounds(&result);
            let scale=abs(lo.clone())+abs(hi.clone())+rational(1,1);
            prop_assert!(hi-lo <= scale*Q::new(Int::from(16),Int::from(1)<<bits as usize));
        }
    }
    #[test]
    fn uncertain_monotone_ranges_and_trig_interiors(m in 10i64..80,r in 0i64..8,e in -6i64..-3) {
        let x=Ball::new(Dyadic::new(Int::from(m),e).unwrap(),Dyadic::new(Int::from(r),e).unwrap()).unwrap();
        let (lo,hi)=x.bounds().unwrap();
        for f in [Ball::exp,Ball::log,Ball::atan,Ball::sin,Ball::cos] {
            let image=f(&x,p(60)).unwrap();
            for point in [Ball::exact(lo.clone()),Ball::exact(hi.clone()),Ball::exact(x.midpoint().clone())] {
                prop_assert!(image.overlaps(&f(&point,p(100)).unwrap()).unwrap());
            }
        }
    }
}

#[test]
fn thousand_bit_enclosures_and_inverse_identity() {
    let one = Ball::integer(1).unwrap();
    let pi = Ball::pi(p(1024)).unwrap();
    let exp = one.exp(p(1024)).unwrap();
    assert!(exp.log(p(1100)).unwrap().contains(&one).unwrap());
    let quarter_pi = pi.div(&Ball::integer(4).unwrap(), p(1050)).unwrap();
    assert!(one.atan(p(1024)).unwrap().overlaps(&quarter_pi).unwrap());
    for result in [
        pi,
        exp,
        point(1, -3).sin(p(1024)).unwrap(),
        point(1, -3).cos(p(1024)).unwrap(),
    ] {
        let (lo, hi) = bounds(&result);
        assert!(hi - lo < Q::new(Int::from(1), Int::from(1) << 1000usize));
    }
}

#[test]
fn inverse_trig_open_branch_and_interval_enclosures() {
    let precision = p(100);
    let half = point(1, -1);
    let pi = Ball::pi(p(160)).unwrap();
    for (image, divisor) in [(half.asin(precision), 6), (half.acos(precision), 3)] {
        assert!(
            image
                .unwrap()
                .overlaps(&pi.div(&Ball::integer(divisor).unwrap(), p(160)).unwrap())
                .unwrap()
        );
    }
    let radius = Dyadic::new(Int::from(1), -3).unwrap();
    let uncertain = Ball::new(half.midpoint().clone(), radius.clone()).unwrap();
    for f in [Ball::asin, Ball::acos] {
        let enclosure = f(&uncertain, precision).unwrap();
        for endpoint in [point(3, -3), half.clone(), point(5, -3)] {
            assert!(enclosure.contains(&f(&endpoint, p(160)).unwrap()).unwrap());
        }
        for invalid in [
            point(-1, 0),
            point(1, 0),
            point(2, 0),
            Ball::new(point(7, -3).midpoint().clone(), radius.clone()).unwrap(),
        ] {
            assert_eq!(
                f(&invalid, precision).unwrap_err(),
                Error::OutsideRealBranch
            );
        }
    }
}

#[test]
fn kept_constants_equal_freshly_summed_ones() {
    // pi and log 2 are kept per thread and precision. More precisions than
    // are kept, then each again in reverse: the recent ones come from the
    // store, the evicted ones are summed again, and every ball is the same.
    // cos(7) reduces its argument by 2*pi.
    let at = |bits: u32| {
        (
            bounds(&Ball::pi(p(bits)).unwrap()),
            bounds(&point(2, 0).log(p(bits)).unwrap()),
            bounds(&point(7, 0).cos(p(bits)).unwrap()),
        )
    };
    let precisions: Vec<u32> = (0..40).map(|i| 60 + 7 * i).collect();
    let first: Vec<_> = precisions.iter().map(|&b| at(b)).collect();
    for (b, f) in precisions.iter().zip(&first).rev() {
        assert_eq!(&at(*b), f, "{b} bits");
    }
}
