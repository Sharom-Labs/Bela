//! Bounded, exact conjectures from a sequence starting at index zero.

use num_rational::BigRational as Q;
use num_traits::{One, Zero};

type Poly = Vec<Q>;

pub const MIN_TERMS: usize = 6;
pub const MAX_TERMS: usize = 64;
pub const MAX_TERM_BITS: u64 = 512;
const MAX_ORDER: usize = 4;
const MAX_DEGREE: usize = 2;

/// Polynomials in ascending powers, ordered by shift: sum p[j](n)*a[n+j] = 0.
#[derive(Debug)]
pub struct Recurrence(pub Vec<Poly>);

#[derive(Debug)]
pub enum GeneratingFunction {
    /// Numerator and denominator in ascending powers of x.
    Rational { numerator: Poly, denominator: Poly },
    /// P(x,F) = 0, coefficients ordered by powers of F, then powers of x.
    Algebraic { relation: Vec<Poly>, constant: Q },
}

/// Every present conjecture predicts the entire held-out suffix.
#[derive(Debug)]
pub struct Guesses {
    pub terms_used: usize,
    pub held_out_terms: usize,
    pub recurrence: Option<Recurrence>,
    pub generating_function: Option<GeneratingFunction>,
}

/// Returns `None` for input outside the stage-1 limits. A valid input can
/// yield no conjectures, which is not evidence of nonexistence.
pub fn guess(terms: &[Q]) -> Option<Guesses> {
    if !(MIN_TERMS..=MAX_TERMS).contains(&terms.len())
        || terms
            .iter()
            .any(|q| q.numer().bits().max(q.denom().bits()) > MAX_TERM_BITS)
    {
        return None;
    }
    let held = (terms.len() / 4).max(2);
    let (fit, check) = terms.split_at(terms.len() - held);
    let constant = berlekamp_massey(fit).filter(|c| predicts_recurrence(c, fit, check));
    let ogf = constant
        .as_ref()
        .and_then(|r| rational_ogf(r, fit, check))
        .or_else(|| algebraic_ogf(fit, check));
    let recurrence = constant.or_else(|| polynomial_recurrence(fit, check));
    Some(Guesses {
        terms_used: fit.len(),
        held_out_terms: held,
        recurrence,
        generating_function: ogf,
    })
}

fn berlekamp_massey(fit: &[Q]) -> Option<Recurrence> {
    // Connection polynomial in lag order. Keep the span separately because
    // initial transients can give a connection polynomial of smaller degree.
    let (mut c, mut b) = (vec![Q::one()], vec![Q::one()]);
    let (mut span, mut delay, mut previous) = (0, 1, Q::one());
    for (n, term) in fit.iter().enumerate() {
        let discrepancy = term + (1..=span).map(|j| &c[j] * &fit[n - j]).sum::<Q>();
        if discrepancy.is_zero() {
            delay += 1;
            continue;
        }
        let old = c.clone();
        let ratio = &discrepancy / &previous;
        c.resize(c.len().max(b.len() + delay), Q::zero());
        for (i, coeff) in b.iter().enumerate() {
            c[i + delay] -= &ratio * coeff;
        }
        if 2 * span <= n {
            span = n + 1 - span;
            if span > MAX_ORDER || 2 * span > fit.len() {
                return None;
            }
            (b, previous, delay) = (old, discrepancy, 1);
        } else {
            delay += 1;
        }
        c.resize(span + 1, Q::zero());
    }
    Some(Recurrence(c.into_iter().rev().map(|v| vec![v]).collect()))
}

fn eval(p: &[Q], n: &Q) -> Q {
    p.iter().rev().fold(Q::zero(), |v, c| v * n + c)
}

fn predicts_recurrence(r: &Recurrence, fit: &[Q], check: &[Q]) -> bool {
    let order = r.0.len() - 1;
    let mut values = fit[..order].to_vec();
    for (n, want) in fit[order..].iter().chain(check).enumerate() {
        let x = Q::from_integer(n.into());
        let lead = eval(&r.0[order], &x);
        if lead.is_zero() {
            return false;
        }
        let predicted = -r.0[..order]
            .iter()
            .zip(&values[n..])
            .map(|(p, a)| eval(p, &x) * a)
            .sum::<Q>()
            / lead;
        if predicted != *want {
            return false;
        }
        values.push(predicted);
    }
    true
}

/// The unique null vector up to scale, or None if nullity isn't one.
fn unique_kernel(mut rows: Vec<Vec<Q>>, cols: usize) -> Option<Vec<Q>> {
    let mut pivots = Vec::new();
    for col in 0..cols {
        let rank = pivots.len();
        let Some(k) = (rank..rows.len()).find(|&k| !rows[k][col].is_zero()) else {
            continue;
        };
        if rank + 1 == cols {
            return None;
        }
        rows.swap(rank, k);
        let (top, rest) = rows.split_at_mut(rank + 1);
        let pivot = &mut top[rank];
        let divisor = pivot[col].clone();
        for entry in &mut pivot[col..] {
            *entry /= &divisor;
        }
        for row in rest {
            let scale = row[col].clone();
            if !scale.is_zero() {
                for (entry, coeff) in row[col..].iter_mut().zip(&pivot[col..]) {
                    *entry -= &scale * coeff;
                }
            }
        }
        pivots.push(col);
    }
    if pivots.len() + 1 != cols {
        return None;
    }
    let free = (0..cols).find(|c| !pivots.contains(c))?;
    let mut solution = vec![Q::zero(); cols];
    solution[free] = Q::one();
    for (&col, row) in pivots.iter().zip(&rows[..pivots.len()]).rev() {
        solution[col] = -row[col + 1..]
            .iter()
            .zip(&solution[col + 1..])
            .map(|(a, b)| a * b)
            .sum::<Q>();
    }
    Some(solution)
}

fn polynomial_recurrence(fit: &[Q], check: &[Q]) -> Option<Recurrence> {
    for order in 1..=MAX_ORDER {
        for degree in 1..=MAX_DEGREE {
            let cols = (order + 1) * (degree + 1);
            if fit.len() < order + cols {
                continue;
            }
            let rows = fit
                .windows(order + 1)
                .enumerate()
                .map(|(n, window)| {
                    let x = &Q::from_integer(n.into());
                    window
                        .iter()
                        .flat_map(|a| (0..=degree).map(move |k| a * x.pow(k as i32)))
                        .collect()
                })
                .collect();
            if let Some(v) = unique_kernel(rows, cols) {
                let r = Recurrence(
                    v.chunks_exact(degree + 1)
                        .map(|p| trim(p.to_vec()))
                        .collect(),
                );
                if predicts_recurrence(&r, fit, check) {
                    return Some(r);
                }
            }
        }
    }
    None
}

fn trim(mut p: Poly) -> Poly {
    while p.len() > 1 && p.last().is_some_and(Zero::is_zero) {
        p.pop();
    }
    p
}

fn rational_ogf(r: &Recurrence, fit: &[Q], check: &[Q]) -> Option<GeneratingFunction> {
    let denominator = trim(r.0.iter().rev().map(|p| p[0].clone()).collect());
    let numerator = trim(
        (0..fit.len())
            .map(|n| {
                denominator
                    .iter()
                    .zip(fit[..=n].iter().rev())
                    .map(|(d, a)| d * a)
                    .sum()
            })
            .collect(),
    );
    let mut predicted = Vec::new();
    for (n, want) in fit.iter().chain(check).enumerate() {
        // Berlekamp–Massey normalizes D(0) = 1.
        let value = numerator.get(n).cloned().unwrap_or_default()
            - denominator[1..]
                .iter()
                .zip(predicted.iter().rev())
                .map(|(d, a)| d * a)
                .sum::<Q>();
        if &value != want {
            return None;
        }
        predicted.push(value);
    }
    Some(GeneratingFunction::Rational {
        numerator,
        denominator,
    })
}

// Coefficient [x^n](f*g).
fn convolve(f: &[Q], g: &[Q], n: usize) -> Q {
    f[..=n]
        .iter()
        .zip(g[..=n].iter().rev())
        .map(|(a, b)| a * b)
        .sum()
}

fn algebraic_ogf(fit: &[Q], check: &[Q]) -> Option<GeneratingFunction> {
    // Truncated powers F^j; indexing by exponent then coefficient.
    let mut one = vec![Q::zero(); fit.len()];
    one[0] = Q::one();
    let powers = [
        one,
        fit.to_vec(),
        (0..fit.len()).map(|n| convolve(fit, fit, n)).collect(),
    ];
    for x_degree in 1..=MAX_DEGREE {
        let width = x_degree + 1;
        let cols = powers.len() * width;
        if fit.len() < cols {
            continue;
        }
        let rows = (0..fit.len())
            .map(|n| {
                powers
                    .iter()
                    .flat_map(|p| {
                        (0..width)
                            .map(move |i| n.checked_sub(i).map_or_else(Q::zero, |k| p[k].clone()))
                    })
                    .collect()
            })
            .collect();
        let Some(v) = unique_kernel(rows, cols) else {
            continue;
        };
        let relation: Vec<_> = v.chunks_exact(width).map(|p| trim(p.to_vec())).collect();
        let derivative = &relation[1][0] + (&relation[2][0] * &fit[0]) * Q::from_integer(2.into());
        if relation[2].iter().all(Zero::is_zero) || derivative.is_zero() {
            continue;
        }
        if predicts_algebraic(&relation, &derivative, powers.clone(), check) {
            return Some(GeneratingFunction::Algebraic {
                relation,
                constant: fit[0].clone(),
            });
        }
    }
    None
}

fn predicts_algebraic(p: &[Poly], derivative: &Q, mut powers: [Poly; 3], check: &[Q]) -> bool {
    for want in check {
        let n = powers[1].len();
        // Set a[n] to zero temporarily; the missing contribution to [x^n]P
        // is exactly P_y(0,a[0])*a[n].
        powers[0].push(Q::zero());
        powers[1].push(Q::zero());
        let square = convolve(&powers[1], &powers[1], n);
        powers[2].push(square);
        let residual = p
            .iter()
            .zip(&powers)
            .map(|(coeffs, power)| {
                coeffs
                    .iter()
                    .zip(power.iter().rev())
                    .map(|(c, a)| c * a)
                    .sum::<Q>()
            })
            .sum::<Q>();
        let value = -residual / derivative;
        if &value != want {
            return false;
        }
        let correction = &powers[1][0] * &value * Q::from_integer(2.into());
        powers[2][n] += correction;
        powers[1][n] = value;
    }
    true
}

#[cfg(test)]
#[path = "sequence_guessing/tests.rs"]
mod tests;
