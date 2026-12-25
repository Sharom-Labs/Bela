use super::*;

use std::sync::mpsc;
use std::time::Duration;

/// `psi^(m)(p/q)` at 200 bits, as an f64, computed on a worker thread so a
/// regression to the |z|-step recurrence fails instead of hanging.
fn psi_rational(m: i64, p: i64, q: i64) -> f64 {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let x = from_rational(&int(p), &int(q), 200, ROUND_FAST).unwrap();
        let v = mpf_psi(m, &x, 200, ROUND_FAST).unwrap();
        let _ = tx.send(to_float(&v, ROUND_FAST));
    });
    rx.recv_timeout(Duration::from_secs(10))
        .expect("polygamma at a far-left argument must not take |z| steps")
}

fn assert_close(got: f64, want: f64) {
    assert!(
        ((got - want) / want).abs() < 1e-13,
        "got {got}, want {want}"
    );
}

#[test]
fn polygamma_far_left_argument_uses_reflection() {
    // References: mpmath.psi at 40 digits, rounded to f64.
    assert_close(
        psi_rational(1, -172_500_000_000, 5451),
        11.423_954_405_318_892,
    );
    assert_close(psi_rational(1, -123_471, 100), 15.807_125_605_875_365);
    assert_close(psi_rational(2, -123_471, 100), -77.043_736_756_946_02);
    assert_close(psi_rational(3, -123_471, 100), 875.272_622_147_180_5);
}

#[test]
fn cot_derivative_polynomials() {
    // d/du cot = -(1 + c^2); d^2/du^2 cot = 2c + 2c^3.
    let p1: Vec<i64> = polygamma::cot_derivative_poly(1)
        .iter()
        .map(|v| v.to_i64().unwrap())
        .collect();
    assert_eq!(p1, vec![-1, 0, -1]);
    let p2: Vec<i64> = polygamma::cot_derivative_poly(2)
        .iter()
        .map(|v| v.to_i64().unwrap())
        .collect();
    assert_eq!(p2, vec![0, 2, 0, 2]);
}

/// `psi^(m)(p/q)` must not depend on the working precision: the recurrence
/// through 0 cancelled (mpmath gives -5.0348e-11 for the first one at 53
/// bits), and so do the reflected terms near a zero of `psi''`.
#[test]
fn polygamma_left_of_zero_keeps_its_digits() {
    let psi = |m: i64, x: &Mpf, prec: i64| mpf_psi(m, x, prec, ROUND_FAST).unwrap();
    let mut cases = vec![
        (12, -61, 2),
        (12, -1, 2),
        (2, -7, 2),
        (5, -5, 3),
        (4, -97, 8),
    ];
    // psi'' vanishes near -0.4967 (its root between -1 and 0).
    cases.push((2, -4967, 10_000));
    for (m, p, q) in cases {
        let x = from_rational(&int(p), &int(q), 900, ROUND_FAST).unwrap();
        let reference = psi(m, &x, 800);
        for prec in [53, 113, 200] {
            let v = psi(m, &x, prec);
            let error = mpf_abs(&mpf_sub(&v, &reference, 30, ROUND_FAST), 30, ROUND_FAST);
            let allowed = mpf_shift(&mpf_abs(&reference, 30, ROUND_FAST), 3 - prec);
            assert!(
                mpf_le(&error, &allowed),
                "psi({m}, {p}/{q}) at {prec} bits: {v:?}"
            );
        }
    }
}
