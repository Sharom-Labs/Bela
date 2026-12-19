//! Exact, formal regular perturbation. A cut certifies a vanishing residual
//! through its last order, not convergence or a finite-parameter error.
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::{Error, Result};

const MAX_ORDER: usize = 32;

/// Recompute the residual after substituting each proposed correction. A
/// regular correction at order k cannot change any lower residual order.
fn checked_orders<S, R>(
    state: &mut S,
    order: usize,
    residual: impl Fn(&S, usize) -> R,
    correct: impl Fn(&mut S, usize, R),
    zero: impl Fn(&R) -> bool,
) -> Result<()> {
    if order > MAX_ORDER {
        return Err(Error::InvalidArgument(
            "perturbation order exceeds the budget".into(),
        ));
    }
    for k in 0..=order {
        if k != 0 {
            correct(state, k, residual(state, k));
        }
        if !zero(&residual(state, k)) {
            return Err(Error::InvalidArgument(format!(
                "perturbation residual does not vanish at order {k}"
            )));
        }
    }
    Ok(())
}

/// One term of F(epsilon, x), with exact rational coefficient.
pub struct Term {
    pub parameter_degree: usize,
    pub unknown_degree: usize,
    pub coefficient: Q,
}

/// Expand the regular scalar branch of F(epsilon, x)=0 based at `root`.
/// Requires a simple root of F(0, x); it makes no claim about other branches.
/// The returned coefficients run from order zero through `order` inclusive.
pub fn regular_root(terms: &[Term], root: &Q, order: usize) -> Result<Vec<Q>> {
    if order > MAX_ORDER || terms.len() > 256 || terms.iter().any(|t| t.unknown_degree > 32) {
        return Err(Error::InvalidArgument(
            "regular polynomial perturbation exceeds the budget".into(),
        ));
    }
    let slope: Q = terms
        .iter()
        .filter(|t| t.parameter_degree == 0 && t.unknown_degree > 0)
        .map(|t| {
            &t.coefficient
                * root.pow((t.unknown_degree - 1) as i32)
                * num_bigint::BigInt::from(t.unknown_degree)
        })
        .sum();
    if slope.is_zero() {
        return Err(Error::Unsupported(
            "regular perturbation requires a simple unperturbed root".into(),
        ));
    }
    let mut cut = vec![Q::zero(); order + 1];
    cut[0] = root.clone();
    checked_orders(
        &mut cut,
        order,
        |cut, k| {
            // Substitute the current cut by truncated convolution, independently
            // of the derivative used to propose the correction.
            let mut powers = vec![vec![Q::zero(); k + 1]];
            powers[0][0] = Q::one();
            let max = terms
                .iter()
                .filter(|t| t.parameter_degree <= k)
                .map(|t| t.unknown_degree)
                .max()
                .unwrap_or(0);
            for m in 1..=max {
                powers.push(
                    (0..=k)
                        .map(|i| (0..=i).map(|j| &cut[j] * &powers[m - 1][i - j]).sum())
                        .collect(),
                );
            }
            terms
                .iter()
                .filter(|t| t.parameter_degree <= k)
                .map(|t| &t.coefficient * &powers[t.unknown_degree][k - t.parameter_degree])
                .sum::<Q>()
        },
        |cut, k, residual| cut[k] = -residual / &slope,
        Q::is_zero,
    )?;
    Ok(cut)
}

struct Eigenpair {
    energy: Vec<Q>,
    wave: Vec<Vec<Q>>,
}

/// Exact Rayleigh–Schrödinger ground-state coefficients for
/// H = -d²/dx² + x² + g x⁴, in ascending powers of g. Intermediate
/// normalization fixes the overlap with the unperturbed ground state to 1.
/// The harmonic basis is monic (so all matrix entries are rational).
pub fn quartic_ground_energy(order: usize) -> Result<Vec<Q>> {
    let mut s = Eigenpair {
        energy: vec![Q::one()],
        wave: vec![vec![Q::one()]],
    };
    checked_orders(
        &mut s,
        order,
        oscillator_residual,
        |s, k, r| {
            s.energy.push(r[0].clone());
            let mut correction = vec![Q::zero(); r.len()];
            for (n, a) in r.into_iter().enumerate().skip(1) {
                correction[n] = -a / num_bigint::BigInt::from(2 * n);
            }
            debug_assert_eq!(k, s.wave.len());
            s.wave.push(correction);
        },
        |r| r.iter().all(Q::is_zero),
    )?;
    Ok(s.energy)
}

fn oscillator_residual(s: &Eigenpair, k: usize) -> Vec<Q> {
    // H0 on harmonic level n is 2n+1. Multiplication by x sends
    // level n to n+1 plus n/2 times level n-1 in the monic basis.
    let mut r = if k == 0 {
        vec![Q::zero()]
    } else {
        let mut v = s.wave[k - 1].clone();
        for _ in 0..4 {
            let mut w = vec![Q::zero(); v.len() + 1];
            for (n, a) in v.into_iter().enumerate() {
                if n > 0 {
                    w[n - 1] += &a * Q::new(n.into(), 2.into());
                }
                w[n + 1] += a;
            }
            v = w;
        }
        v
    };
    if let Some(wave) = s.wave.get(k) {
        for (n, a) in wave.iter().enumerate() {
            r[n] += a * num_bigint::BigInt::from(2 * n);
        }
    }
    for j in 1..=k.min(s.energy.len() - 1) {
        for (n, a) in s.wave[k - j].iter().enumerate() {
            r[n] -= &s.energy[j] * a;
        }
    }
    r
}

#[cfg(test)]
mod tests;
