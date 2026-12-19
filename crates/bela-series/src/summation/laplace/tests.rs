use super::*;
use bela_ball::Dyadic;

fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}

#[test]
fn integrates_a_borel_polynomial_and_refuses_an_axis_pole() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let a = borel_pade_laplace(&c, &[q(2, 1), q(3, 1)], &q(2, 1), 1, 0, 36).unwrap();
    let (lo, hi) = a.bounds().unwrap();
    let exact = Dyadic::integer(8).unwrap();
    assert!(!lo.compare(&exact).unwrap().is_gt() && !hi.compare(&exact).unwrap().is_lt());
    assert!(a.radius().round_f64() < 1e-6);
    let bad = borel_pade_laplace(&c, &[q(1, 1), q(1, 1)], &q(1, 1), 0, 1, 36).unwrap_err();
    assert!(bad.to_string().contains("pole on the Laplace ray"));
}

/// Independent perturbation recursion: put psi = e^(-x²/2) P(x²) in
/// H psi = E psi and normalize P(0)=1. No numerical resummation is used
/// to obtain the coefficients. T0565 fixes the Hamiltonian normalization.
fn oscillator(order: usize) -> Vec<Q> {
    let mut e = vec![q(1, 2)];
    let mut polynomials = vec![vec![Q::one()]];
    for n in 1..=order {
        let mut p = vec![Q::zero(); 2 * n + 2];
        for j in (1..=2 * n).rev() {
            let mut rhs = if j >= 2 {
                -polynomials[n - 1].get(j - 2).cloned().unwrap_or_default()
            } else {
                Q::zero()
            };
            for k in 1..n {
                if let Some(x) = polynomials[n - k].get(j) {
                    rhs += &e[k] * x;
                }
            }
            p[j] = (rhs + &p[j + 1] * BigInt::from((j + 1) * (2 * j + 1))) / BigInt::from(2 * j);
        }
        e.push(-&p[1]);
        polynomials.push(p);
    }
    e
}

#[test]
#[ignore = "slow: certified quadrature of a high-degree rational model"]
fn anharmonic_oscillator_borel_pade_model_matches_independent_eigenvalue() {
    crate::test_support::install_subsystems();
    let c = Context::new();
    // The production perturbation kernel uses a harmonic basis, not this
    // Gaussian-polynomial recursion. H(g) / 2 = H_T0565(g/2).
    let independent = oscillator(24);
    let coefficients: Vec<_> = crate::asymptotic::perturbation::quartic_ground_energy(24)
        .unwrap()
        .into_iter()
        .enumerate()
        .map(|(k, e)| e * Q::new(BigInt::from(1) << k, 2.into()))
        .collect();
    assert_eq!(coefficients, independent);
    assert_eq!(coefficients[..4], [q(1, 2), q(3, 4), q(-21, 8), q(333, 16)]);
    // mpmath integrated the [8/8] rational model independently at 65
    // digits. The separate reference eigenvalues are from diagonalizing
    // even oscillator bases of sizes 28 and 48 at the same precision.
    for (coupling, model, eigenvalue, observed_budget) in [
        (
            q(1, 10),
            0.559_146_327_162_905_6_f64,
            0.559_146_327_183_519_6_f64,
            3e-10,
        ),
        (
            q(1, 1),
            0.803_737_912_466_403_7,
            0.803_770_651_234_273_8,
            4e-5,
        ),
        (
            q(10, 1),
            1.474_891_751_320_684,
            1.504_972_407_778_891,
            0.031,
        ),
    ] {
        let approx = borel_pade_laplace(&c, &coefficients, &coupling, 8, 8, 36).unwrap();
        let midpoint = approx.midpoint().round_f64();
        let radius = approx.radius().round_f64();
        assert!((midpoint - model).abs() <= radius + 2e-15);
        assert!(radius < 1e-6);
        // This checks observed agreement only: the integration ball
        // does not enclose the model error as an eigenvalue estimate.
        assert!((midpoint - eigenvalue).abs() < observed_budget);
    }
}
