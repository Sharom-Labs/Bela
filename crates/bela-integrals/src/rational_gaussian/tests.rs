use std::cmp::Ordering;
use std::time::{Duration, Instant};

use bela_ball::{Ball, Dyadic, Precision};
use bela_ball_eval::evaluate_at_point;

use super::*;

fn check(c: &Context, x: &Expr, f: &Expr, point: f64) -> Expr {
    let start = Instant::now();
    let result = crate::integrate(c, f, std::slice::from_ref(x)).unwrap();
    assert!(!crate::has_integral(&result), "{f} -> {result}");
    assert!(start.elapsed() < Duration::from_millis(100), "{f}");
    // Scale the residual for positive Gaussians, whose values can be
    // enormous even at moderate points. The scale is strictly positive.
    let residual = c.diff1(&result, x).unwrap() - f;
    let at = [(x.clone(), Dyadic::from_f64(point).unwrap())];
    let p = Precision::new(384).unwrap();
    let scale = evaluate_at_point(f, &at, 384)
        .unwrap_or_else(|e| panic!("{f} at {point}: {e:?}"))
        .abs()
        .unwrap()
        .add(&Ball::integer(1).unwrap(), p)
        .unwrap();
    let error = evaluate_at_point(&residual, &at, 384)
        .unwrap_or_else(|e| panic!("{f} -> {result}; residual {residual} at {point}: {e:?}"))
        .div(&scale, p)
        .unwrap();
    let (lo, hi) = error.bounds().unwrap();
    let eps = Dyadic::from_f64(2f64.powi(-80)).unwrap();
    let lower = Dyadic::from_f64(-2f64.powi(-80)).unwrap();
    assert!(
        error
            .contains(&Ball::exact(Dyadic::integer(0).unwrap()))
            .unwrap()
            && lo.compare(&lower).unwrap() != Ordering::Less
            && hi.compare(&eps).unwrap() != Ordering::Greater,
        "{f} -> {result} at {point}"
    );
    result
}

#[test]
fn fri_cas_gaussian_splits_between_two_rational_coordinates() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let h = (x.powi(4) + c.int(2) * x.powi(2) + c.one()) / x.powi(2);
    let f = h.exp() / x.powi(2);
    for point in [0.6875, 1.3125] {
        let result = check(&c, &x, &f, point);
        assert!(crate::has_node(&result, |e| matches!(
            e.node(),
            Node::Func(Func::Erfi, _)
        )));
    }
}

fn samples() -> impl FnMut(i64, i64) -> i64 {
    let mut seed = 670u64;
    move |lo, hi| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        lo + ((seed >> 32) as i64 % (hi - lo + 1))
    }
}

#[test]
fn random_rational_gaussians_of_either_sign() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut sample = samples();
    for sign in [-1, 1] {
        for i in 0..8 {
            let a = c.int(sample(1, 3));
            let b = c.int(sample(-3, 3));
            let d = c.int(sample(1, 3));
            let quadratic = &a * x.powi(2) + &b * &x + &d;
            // Include a proper fraction, a shifted pole, a constant
            // completed-square numerator, and a polynomial coordinate.
            let r = match i % 4 {
                0 => (&a * &x + &b) / (x.powi(2) + &d),
                1 => &quadratic / (&x + &d),
                2 => &a / (&x + &d) + &b,
                _ => quadratic,
            };
            let h = c.int(sign * sample(1, 3)) * r.powi(2)
                + c.int(sample(-3, 3)) * &r
                + c.int(sample(-4, 4));
            let f = h.exp() * c.diff1(&r, &x).unwrap();
            let point = sample(8, 20) as f64 / 16.0;
            check(&c, &x, &f, point);
        }
    }
}

#[test]
fn random_gaussian_splits_recover_both_derivatives() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut sample = samples();
    for sign in [-1, 1] {
        for _ in 0..5 {
            let t = &x + c.int(sample(1, 3));
            let v = c.int(sample(1, 3)) * &t;
            let z = c.int(sample(1, 3)) / &t;
            let h = c.int(sign) * (v.powi(2) + z.powi(2)) + c.int(sample(-3, 3));
            let diff = c.int(sample(1, 3)) * c.diff1(&(&v + &z), &x).unwrap()
                - c.int(sample(1, 3)) * c.diff1(&(&v - &z), &x).unwrap();
            let point = sample(4, 16) as f64 / 16.0;
            check(&c, &x, &(diff * h.exp()), point);
        }
    }
}

#[test]
fn nonsplitting_cofactor_can_decline_without_a_speculative_search() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    for shift in [0, 2] {
        let t = &x + c.int(shift);
        let f = (&t + t.powi(-1)).powi(2).exp() / &t;
        let start = Instant::now();
        let result = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert!(crate::has_integral(&result), "{result}");
        assert!(start.elapsed() < Duration::from_millis(100), "{f}");
    }
}
