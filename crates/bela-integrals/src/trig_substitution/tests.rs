use std::cmp::Ordering;
use std::time::{Duration, Instant};

use proptest::prelude::*;
use bela_ball::{Ball, Dyadic};
use bela_ball_eval::evaluate_at_point;

use super::*;

fn derivative_agrees(c: &Context, x: &Expr, f: &Expr, answer: &Expr, point: f64) -> bool {
    let residual = c.diff1(answer, x).unwrap() - f;
    let at = [(x.clone(), Dyadic::from_f64(point).unwrap())];
    let error = evaluate_at_point(&residual, &at, 128).unwrap();
    let (lo, hi) = error.bounds().unwrap();
    let eps = Dyadic::from_f64(2f64.powi(-90)).unwrap();
    let lower = Dyadic::from_f64(-2f64.powi(-90)).unwrap();
    error
        .contains(&Ball::exact(Dyadic::integer(0).unwrap()))
        .unwrap()
        && lo.compare(&lower).unwrap() != Ordering::Less
        && hi.compare(&eps).unwrap() != Ordering::Greater
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]
    #[test]
    fn separable_limits_keep_the_trigonometric_primitive(k in 1..5i64, slope in -2..3i64) {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let y = c.symbol("y");
        let sin = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
        let cos = c.func(Func::Cos, std::slice::from_ref(&x)).unwrap();
        let f = sin.powi(2 * k + 1) * cos.pow(&c.half());
        let g = c.int(3) + c.int(slope) * &y;
        let yl = c.tuple(&[y, c.zero(), c.int(2)]).unwrap();
        let value = crate::integrate(&c, &(&f * g), &[x.clone(), yl]).unwrap();
        prop_assert!(!crate::has_integral(&value), "{}", value);
        // The linear factor's integral is its midpoint value times width.
        let expected = c.int(2 * (3 + slope)) * f;
        for point in [0.6875, 1.3125] {
            prop_assert!(derivative_agrees(&c, &x, &expected, &value, point), "{}", value);
        }
    }
}

#[test]
fn equivalent_trig_and_radical_forms_integrate() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.func(Func::Cos, std::slice::from_ref(&x)).unwrap();
    let sin = c.func(Func::Sin, std::slice::from_ref(&x)).unwrap();
    let sin2 = c.func(Func::Sin, &[c.int(2) * &x]).unwrap();
    let expanded = c.int(2) * &sin * &t;
    let polynomial = c.int(9) - t.powi(4);
    let factored = -((t.powi(2) - c.int(3)) * (t.powi(2) + c.int(3)));
    for (factor, radicand) in [
        (sin2.clone(), polynomial.clone()),
        (expanded.clone(), polynomial.clone()),
        (sin2, factored.clone()),
        (expanded, factored),
        // Omitting the 2 gives half the integrand, not an equivalent form.
        (sin * t, polynomial),
    ] {
        let f = factor * radicand.pow(&(-c.half()));
        let start = Instant::now();
        let result = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert!(!crate::has_integral(&result), "{f} -> {result}");
        assert!(start.elapsed() < Duration::from_millis(100), "{f}");
        for point in [0.6875, 1.3125] {
            assert!(
                derivative_agrees(&c, &x, &f, &result, point),
                "{f} -> {result}"
            );
        }
    }
}

#[test]
fn unreduced_radicals_give_up_quickly() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let t = c.func(Func::Cos, std::slice::from_ref(&x)).unwrap();
    let factor = c.func(Func::Sin, &[c.int(2) * &x]).unwrap();
    for radicand in [c.int(9) - t.powi(5), c.int(9) + t.powi(3) - t.powi(4)] {
        let f = &factor * radicand.pow(&(-c.half()));
        let start = Instant::now();
        let result = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
        assert!(crate::has_integral(&result), "{result}");
        assert!(
            start.elapsed() < Duration::from_millis(100),
            "{:?}",
            start.elapsed()
        );
    }
}

fn samples() -> impl FnMut(i64, i64) -> i64 {
    let mut seed = 669u64;
    move |lo, hi| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        lo + ((seed >> 32) as i64 % (hi - lo + 1))
    }
}

fn derivative_divides(families: std::ops::Range<u8>) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    // Use a reproducible random stream for g and the outer parameters,
    // covering each outer family in both coordinate charts.
    let mut sample = samples();
    for trig in [Func::Sin, Func::Cos] {
        let t = c.func(trig, std::slice::from_ref(&x)).unwrap();
        for family in 0..7 {
            for _ in 0..4 {
                let degree = sample(1, 4);
                let lead = sample(1, 3);
                let coefficients = (0..degree).map(|_| sample(-3, 3)).collect::<Vec<_>>();
                let (slope, shift) = (sample(1, 3), sample(-3, 3));
                let point = sample(-24, 24) as f64 / 16.0;
                if !families.contains(&family) {
                    continue;
                }
                let g = c
                    .add(
                        (0..degree)
                            .zip(coefficients)
                            .map(|(i, k)| c.int(k) * t.powi(i))
                            .chain([c.int(lead) * t.powi(degree)])
                            .collect::<Vec<_>>(),
                    )
                    .unwrap();
                let v = c.int(slope) * &g + c.int(shift);
                let outer_value = match family {
                    0 => v.exp(),
                    1 => c.func(Func::Sin, &[v]).unwrap(),
                    2 => (c.int(128) - v).pow(&(-c.half())),
                    3 => (c.int(4096) - v.powi(2)).pow(&(-c.half())),
                    4 => g.powi(2) * v.exp(),
                    5 => &g * c.func(Func::Cos, &[v]).unwrap(),
                    _ => (c.one() + v.powi(2)).powi(-1),
                };
                let f = outer_value * c.diff1(&g, &x).unwrap();
                let result = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
                assert!(!crate::has_integral(&result), "{f} -> {result}");
                assert!(
                    derivative_agrees(&c, &x, &f, &result, point),
                    "{f} -> {result} at {point}"
                );
            }
        }
    }
}

#[test]
fn substitution_reduces_a_factored_radical_in_a_power_of_the_trig_coordinate() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    let mut sample = samples();
    for trig in [Func::Sin, Func::Cos] {
        let u = c.func(trig, std::slice::from_ref(&x)).unwrap();
        for power in 2..=4 {
            let w = u.powi(power);
            let (slope, shift) = (sample(1, 3), sample(-3, 3));
            // At real x, |slope*w + shift| <= 6, so both factors are positive.
            let radius = c.int(sample(8, 16));
            let v = c.int(slope) * &w + c.int(shift);
            let f = c.diff1(&w, &x).unwrap() * ((&radius - &v) * (&radius + &v)).pow(&(-c.half()));
            // In u this radical has degree 2*power, not degree two. The
            // second coordinate w = u^power makes it quadratic again.
            let result = crate::integrate(&c, &f, std::slice::from_ref(&x)).unwrap();
            assert!(!crate::has_integral(&result), "{f} -> {result}");
            let point = sample(4, 20) as f64 / 16.0;
            assert!(
                derivative_agrees(&c, &x, &f, &result, point),
                "{f} -> {result}"
            );
        }
    }
}

#[test]
fn substitution_under_exponential_and_trig_functions() {
    derivative_divides(0..2);
}

#[test]
fn substitution_under_principal_radicals() {
    derivative_divides(2..4);
}

#[test]
fn substitution_with_nonconstant_derivative_quotient() {
    derivative_divides(4..6);
}

#[test]
fn substitution_under_rational_functions() {
    derivative_divides(6..7);
}
