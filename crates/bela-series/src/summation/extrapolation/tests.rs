use super::*;

fn ball(n: i64, d: i64, p: Precision) -> Ball {
    Ball::rational(n.into(), d.into(), p).unwrap()
}

#[test]
fn epsilon_annihilates_geometric_error() {
    let p = Precision::new(96).unwrap();
    let samples: Vec<_> = (1..=8).map(|k| ball(3 * (1 << k) + 1, 1 << k, p)).collect();
    let s = estimate(&samples, Method::Shanks, p).unwrap();
    assert_eq!(*s.value.midpoint(), Dyadic::integer(3).unwrap());
    assert!(s.error.is_zero());
}

#[test]
fn richardson_and_levin_reduce_algebraic_error() {
    let p = Precision::new(96).unwrap();
    let samples: Vec<_> = (1..=12).map(|k| ball(2 * k + 1, k, p)).collect();
    for method in [Method::Richardson, Method::Levin] {
        let s = estimate(&samples, method, p).unwrap();
        let (lo, hi) = s.value.bounds().unwrap();
        let two = Dyadic::integer(2).unwrap();
        assert!(!lo.compare(&two).unwrap().is_gt());
        assert!(!hi.compare(&two).unwrap().is_lt());
        assert!(s.error.round_f64() < 1e-20);
    }
}

#[test]
fn euler_accelerates_an_alternating_geometric_series() {
    let p = Precision::new(96).unwrap();
    let samples: Vec<_> = (1..=12)
        .map(|k| ball((1 << k) - (-1i64).pow(k), 3 * (1 << (k - 1)), p))
        .collect();
    let s = estimate(&samples, Method::Euler, p).unwrap();
    let exact = ball(2, 3, p);
    assert!(
        s.value
            .sub(&exact, p)
            .unwrap()
            .abs()
            .unwrap()
            .bounds()
            .unwrap()
            .1
            .round_f64()
            < 1e-6
    );
    assert!(estimate(&samples[..4], Method::Levin, p).is_err());
}
