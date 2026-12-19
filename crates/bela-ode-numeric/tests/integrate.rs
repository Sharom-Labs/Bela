//! Numeric solutions against closed forms: accuracy, the global error
//! estimate, tolerance proportionality and the stiff switch.
use proptest::prelude::*;
use bela_core::Result;
use bela_ode_numeric::{Method, Options, Rhs, Solution, solve};

struct Closure<F>(usize, F);

impl<F: Fn(f64, &[f64], &mut [f64])> Rhs for Closure<F> {
    fn dim(&self) -> usize {
        self.0
    }
    fn eval(&self, t: f64, y: &[f64], dy: &mut [f64]) -> Result<()> {
        (self.1)(t, y, dy);
        Ok(())
    }
}

fn options(tolerance: f64) -> Options {
    Options {
        tolerance,
        ..Options::default()
    }
}

/// The largest error of component 0 against `exact` on a fine grid.
fn max_error(s: &Solution, exact: impl Fn(f64) -> f64) -> f64 {
    let (a, b) = s.domain;
    (0..=400)
        .map(|i| {
            if i == 400 {
                b
            } else {
                a + (b - a) * f64::from(i) / 400.0
            }
        })
        .map(|t| (s.evaluate(t).unwrap()[0] - exact(t)).abs())
        .fold(0.0, f64::max)
}

fn exponential(rate: f64, end: f64, tolerance: f64) -> Solution {
    let f = Closure(1, move |_, y: &[f64], dy: &mut [f64]| dy[0] = rate * y[0]);
    solve(&f, 0.0, end, &[1.0], options(tolerance)).unwrap()
}

fn oscillator(omega: f64, end: f64, tolerance: f64) -> Solution {
    let f = Closure(2, move |_, y: &[f64], dy: &mut [f64]| {
        dy[0] = y[1];
        dy[1] = -omega * omega * y[0];
    });
    solve(&f, 0.0, end, &[1.0, 0.0], options(tolerance)).unwrap()
}

fn logistic(rate: f64, y0: f64, end: f64, tolerance: f64) -> Solution {
    let f = Closure(1, move |_, y: &[f64], dy: &mut [f64]| {
        dy[0] = rate * y[0] * (1.0 - y[0])
    });
    solve(&f, 0.0, end, &[y0], options(tolerance)).unwrap()
}

fn logistic_exact(rate: f64, y0: f64) -> impl Fn(f64) -> f64 {
    move |t| y0 / (y0 + (1.0 - y0) * (-rate * t).exp())
}

fn tolerances() -> impl Strategy<Value = f64> {
    (3i32..=10).prop_map(|k| 10f64.powi(-k))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]

    #[test]
    fn exponential_error_estimate_bounds_the_true_error(
        rate in -3.0f64..1.5, end in 0.5f64..4.0, tolerance in tolerances()
    ) {
        let s = exponential(rate, end, tolerance);
        let error = max_error(&s, |t| (rate * t).exp());
        prop_assert!(error <= s.error_estimate[0], "{error} > {}", s.error_estimate[0]);
        prop_assert!(s.error_estimate[0] <= 1e3 * tolerance * (rate * end).exp().max(1.0));
    }

    #[test]
    fn oscillator_error_estimate_bounds_the_true_error(
        omega in 0.2f64..4.0, end in 1.0f64..12.0, tolerance in tolerances()
    ) {
        let s = oscillator(omega, end, tolerance);
        let error = max_error(&s, |t| (omega * t).cos());
        prop_assert!(error <= s.error_estimate[0], "{error} > {}", s.error_estimate[0]);
        let velocity = (0..=50)
            .map(|i| (end * f64::from(i) / 50.0).min(end))
            .map(|t| (s.evaluate(t).unwrap()[1] + omega * (omega * t).sin()).abs())
            .fold(0.0, f64::max);
        prop_assert!(velocity <= s.error_estimate[1]);
    }

    #[test]
    fn logistic_error_estimate_bounds_the_true_error(
        rate in 0.2f64..3.0, y0 in 0.01f64..0.99, end in 1.0f64..10.0, tolerance in tolerances()
    ) {
        let s = logistic(rate, y0, end, tolerance);
        let error = max_error(&s, logistic_exact(rate, y0));
        prop_assert!(error <= s.error_estimate[0], "{error} > {}", s.error_estimate[0]);
    }

    /// Tightening the tolerance a thousandfold improves the solution at
    /// least thirtyfold (the fifth-order method converges as tolerance falls).
    #[test]
    fn error_falls_with_the_tolerance(omega in 0.5f64..3.0, tolerance in (3i32..=6).prop_map(|k| 10f64.powi(-k))) {
        let exact = |t: f64| (omega * t).cos();
        let loose = max_error(&oscillator(omega, 6.0, tolerance), exact);
        let tight = max_error(&oscillator(omega, 6.0, tolerance * 1e-3), exact);
        prop_assert!(tight * 30.0 <= loose.max(1e-14), "{tight} vs {loose}");
    }
}

#[test]
fn ends_and_initial_point_are_exact() {
    let s = exponential(-1.0, 2.0, 1e-8);
    assert_eq!(s.evaluate(0.0).unwrap(), vec![1.0]);
    assert!((s.evaluate(2.0).unwrap()[0] - (-2f64).exp()).abs() <= s.error_estimate[0]);
}

#[test]
fn outside_the_domain_is_an_error() {
    let s = exponential(-1.0, 2.0, 1e-6);
    for t in [-1e-9, 2.0 + 1e-9, f64::NAN] {
        let message = s.evaluate(t).unwrap_err().to_string();
        assert!(message.contains("outside the domain"), "{message}");
    }
}

#[test]
fn integrates_backwards_from_the_right_end() {
    // y' = y with y(2) = 1, solved on [0, 2]: y = exp(t - 2).
    let f = Closure(1, |_, y: &[f64], dy: &mut [f64]| dy[0] = y[0]);
    let s = solve(&f, 2.0, 0.0, &[1.0], options(1e-9)).unwrap();
    assert_eq!(s.domain, (0.0, 2.0));
    let error = max_error(&s, |t| (t - 2.0).exp());
    assert!(error <= s.error_estimate[0] && error < 1e-8);
}

#[test]
fn time_dependent_right_hand_side() {
    // y' = cos(t), y(0) = 0: y = sin(t).
    let f = Closure(1, |t: f64, _: &[f64], dy: &mut [f64]| dy[0] = t.cos());
    let s = solve(&f, 0.0, 10.0, &[0.0], options(1e-8)).unwrap();
    assert!(max_error(&s, f64::sin) <= s.error_estimate[0]);
    assert!(s.switched_at.is_none());
}

#[test]
fn a_blow_up_is_reported_not_integrated_through() {
    // y' = y², y(0) = 1 has the solution 1/(1 - t), which blows up at t = 1.
    let f = Closure(1, |_, y: &[f64], dy: &mut [f64]| dy[0] = y[0] * y[0]);
    let message = solve(&f, 0.0, 2.0, &[1.0], options(1e-8))
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("t = 0.99") || message.contains("t = 1"),
        "{message}"
    );
}

/// Robertson's chemical kinetics: the classic stiff test problem.
#[test]
fn robertson_switches_to_the_implicit_method_and_finishes_quickly() {
    let f = Closure(3, |_, y: &[f64], dy: &mut [f64]| {
        dy[0] = -0.04 * y[0] + 1e4 * y[1] * y[2];
        dy[1] = 0.04 * y[0] - 1e4 * y[1] * y[2] - 3e7 * y[1] * y[1];
        dy[2] = 3e7 * y[1] * y[1];
    });
    let start = std::time::Instant::now();
    let s = solve(&f, 0.0, 1e5, &[1.0, 0.0, 0.0], options(1e-6)).unwrap();
    assert!(start.elapsed().as_secs_f64() < 0.5);
    assert!(s.switched_at.is_some_and(|t| t < 1.0));
    assert!(s.steps < 20_000, "{} steps", s.steps);
    // Mass is conserved, and y(40) matches the classic reference values
    // 0.7158271, 9.185535e-6 and 0.2841637.
    let y = s.evaluate(1e5).unwrap();
    assert!((y.iter().sum::<f64>() - 1.0).abs() < 1e-6);
    let y = s.evaluate(40.0).unwrap();
    assert!((y[0] - 0.715_827_1).abs() < 1e-4, "{y:?}");
    assert!((y[1] - 9.185_535e-6).abs() < 1e-8, "{y:?}");
    assert!((y[2] - 0.284_163_7).abs() < 1e-4, "{y:?}");
}

/// Loose tolerances on very smooth problems, where the interval rather
/// than the tolerance limits the steps (found by the property tests).
#[test]
fn error_estimate_holds_when_the_interval_limits_the_steps() {
    let s = exponential(-0.175_566_149_781_379_66, 1.721_649_023_203_285, 1e-3);
    assert!(max_error(&s, |t| (-0.175_566_149_781_379_66 * t).exp()) <= s.error_estimate[0]);
    let s = logistic(0.2, 0.01, 1.0, 1e-3);
    assert!(max_error(&s, logistic_exact(0.2, 0.01)) <= s.error_estimate[0]);
}

/// A forcing peak far narrower than the steps the flat stretches allow. Two
/// passes that both step over it agree on 0, so their gap alone must not be
/// the estimate. The second peak also hides between steps of a thousandth of
/// the interval.
#[test]
fn a_narrow_forcing_peak_is_not_stepped_over() {
    for (k, center) in [(1e6, 0.5), (1e9, 0.30041)] {
        // y' = exp(-k (t - c)²), y(0) = 0: y = √(π/k) past the peak (the
        // tails further than 0.1 from it are below exp(-10⁴)).
        let f = Closure(1, |t: f64, _: &[f64], dy: &mut [f64]| {
            dy[0] = (-k * (t - center).powi(2)).exp()
        });
        let s = solve(&f, 0.0, 1.0, &[0.0], options(1e-8)).unwrap();
        let total = (std::f64::consts::PI / k).sqrt();
        let estimate = s.error_estimate[0];
        assert!(estimate < 1e-3 * total, "k = {k}: estimate {estimate}");
        for (t, exact) in [(center - 0.1, 0.0), (center + 0.1, total), (1.0, total)] {
            let error = (s.evaluate(t).unwrap()[0] - exact).abs();
            assert!(error <= estimate, "k = {k}, t = {t}: {error} > {estimate}");
        }
    }
}

/// y' = -10⁴ (y - cos t) is stiff after the initial layer. In auto mode the
/// coarse pass switches methods, while the returned pass, whose steps the
/// coarse count caps, can stay explicit throughout: the stiffness must still
/// be recorded, as it is in explicit mode.
#[test]
fn auto_mode_records_stiffness_seen_by_either_pass() {
    let f = Closure(1, |t: f64, y: &[f64], dy: &mut [f64]| {
        dy[0] = -1e4 * (y[0] - t.cos())
    });
    let explicit = Options {
        method: Method::Explicit,
        ..options(1e-8)
    };
    let explicit = solve(&f, 0.0, 2.0, &[0.0], explicit).unwrap();
    assert!(explicit.detected_at.is_some());
    let auto = solve(&f, 0.0, 2.0, &[0.0], options(1e-8)).unwrap();
    assert!(
        auto.switched_at.or(auto.detected_at).is_some(),
        "no stiffness recorded ({} steps)",
        auto.steps
    );
}
