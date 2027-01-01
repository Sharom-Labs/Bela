//! Certified van Hoeij logarithmic-derivative recombination.
//!
//! For each monic p-adic factor f_i form T_i = F*f_i'/f_i (mod q).
//! An integer factor G has a 0/1 incidence vector v and sum(v_i*T_i)
//! is the small integer polynomial G'*(F/G). LLL-with-removal retains
//! every such incidence vector. Equal columns in the surviving lattice
//! cannot be separated by any integer irreducible factor. Reconstructing
//! those column classes and exactly dividing F then certifies both
//! completeness AND irreducibility; exact division alone would not.

use super::*;
use crate::densearith::dup_rr_div;
use crate::lattice::scaled_recombination_lll;
use crate::matrices::normalforms::hermite_normal_form;
use crate::matrices::{DMat, Rep};

// Covers the 128 quadratic local factors of a degree-256 norm.
const MAX_FACTORS: usize = 128;
const MAX_DEGREE: usize = 256;

fn matrix(rows: Vec<Vec<BigInt>>, cols: usize) -> DMat {
    let n = rows.len();
    DMat::new(
        rows.into_iter()
            .map(|r| r.into_iter().map(cz).collect())
            .collect(),
        n,
        cols,
        ZZ,
    )
}

/// Project and compute an exact Z-row-lattice basis, NOT a rational row
/// space: saturating this lattice would lose the modular constraints.
fn project(rows: &DMat, r: usize) -> Option<Vec<Vec<BigInt>>> {
    #[cfg(test)]
    let _stage = super::stage_profile::span("recombine.hnf");
    let transposed = (0..r)
        .map(|j| rows.a.iter().map(|row| z(&row[j]).clone()).collect())
        .collect();
    let h = hermite_normal_form(&Rep::Dense(matrix(transposed, rows.rows))).ok()?;
    Some(
        (0..h.cols)
            .map(|j| (0..r).map(|i| z(&h.a[i][j]).clone()).collect())
            .collect(),
    )
}

fn classes(basis: &[Vec<BigInt>], r: usize) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = vec![];
    for i in 0..r {
        if let Some(group) = groups
            .iter_mut()
            .find(|g| basis.iter().all(|row| row[i] == row[g[0]]))
        {
            group.push(i);
        } else {
            groups.push(vec![i]);
        }
    }
    groups
}

fn reconstruct(
    f: &[Coef],
    lifted: &[Dup],
    groups: &[Vec<usize>],
    q: &BigInt,
) -> PResult<Option<Vec<Dup>>> {
    #[cfg(test)]
    let _stage = super::stage_profile::span("recombine.reconstruct");
    if groups.len() == 1 {
        // All genuine incidence vectors are constant: F is irreducible.
        return Ok(Some(vec![f.to_vec()]));
    }
    let qc = cz(q.clone());
    let lc = dup_lc(f, &ZZ);
    let mut rest = f.to_vec();
    let mut factors = Vec::with_capacity(groups.len());
    let mut degrees: Vec<_> = groups
        .iter()
        .map(|g| (g.iter().map(|&i| lifted[i].len() - 1).sum::<usize>(), g))
        .collect();
    degrees.sort_by_key(|(degree, _)| *degree);
    let Some(((last_degree, _), smaller)) = degrees.split_last() else {
        return Ok(None);
    };
    for (_, group) in smaller {
        let mut g = vec![lc.clone()];
        for &i in group.iter() {
            g = dup_trunc(&dup_mul(&g, &lifted[i], &ZZ), &qc, &ZZ)?;
        }
        let g = dup_primitive(&g, &ZZ)?.1;
        if dup_degree(&g) <= 0 {
            return Ok(None);
        }
        let (quotient, remainder) = dup_rr_div(&rest, &g, &ZZ)?;
        if !remainder.is_empty() {
            return Ok(None);
        }
        rest = quotient;
        factors.push(g);
    }
    // Algorithm 8: each exact division removes one whole modular class.
    // Its leading coefficient is a unit modulo p, so the quotient has
    // precisely the complementary class; it need not be recovered from
    // its p-adic coefficients. That class certifies its irreducibility.
    if dup_degree(&rest) != *last_degree as i64 {
        return Ok(None);
    }
    factors.push(rest);
    Ok(Some(factors))
}

/// Algorithm 5 of Hart–van Hoeij–Novocin with dyadic radii: for trace
/// column j and a root inside the radius, use the leading-end quotient
/// recurrence; for a root outside it, use the constant-end recurrence.
/// Round each negative power up so the bound stays integral and exact.
fn head_trace_bound(f: &[Coef], columns: usize) -> BigInt {
    let abs: Vec<_> = f.iter().map(|c| z(c).abs()).collect();
    let norm = abs.iter().sum::<BigInt>();
    let mut largest = BigInt::zero();
    for j in 0..columns {
        let mut best = norm.clone();
        for log_radius in 1..=12 {
            let head: BigInt = abs[..=j]
                .iter()
                .rev()
                .enumerate()
                .map(|(i, c)| c << (i * log_radius))
                .sum();
            if head >= best {
                break; // this bound only increases with the radius
            }
            let tail: BigInt = abs[j + 1..]
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_zero())
                .map(|(i, c)| (c >> ((i + 1) * log_radius)) + 1)
                .sum();
            best = best.min(head.max(tail));
        }
        largest = largest.max(best);
    }
    largest * (f.len() - 1)
}

/// None means inconclusive/resource-limited; caller retains Zassenhaus.
/// F is primitive, square-free, positive-leading, and modular is its
/// complete square-free monic factorization at the good prime p.
pub(super) fn recombine(
    f: &[Coef],
    modular: &[Dup],
    p: u64,
    original_l: usize,
) -> PResult<Option<Vec<Dup>>> {
    #[cfg(test)]
    let _stage = super::stage_profile::span("recombine.total");
    let n = dup_degree(f) as usize;
    let r = modular.len();
    if !(2..=MAX_FACTORS).contains(&r) || n < r || n > MAX_DEGREE {
        return Ok(None);
    }
    // Hart–van Hoeij–Novocin, Practical Polynomial Factoring, Algorithm 5
    // at radius one.
    // G'*(F/G) is a sum of F/(x-alpha) over the roots of G. For
    // |alpha| <= 1, synthetic division from the leading end bounds
    // each coefficient of F/(x-alpha) by ||F||_1. For |alpha| > 1,
    // synthetic division from the constant end uses 1/alpha and gives
    // the same bound. This replaces the exponential Mahler estimate.
    let norm: BigInt = f.iter().map(|c| z(c).abs()).sum();
    let trace_bound = norm * n;
    if trace_bound.bits() > 4096 {
        return Ok(None);
    }
    if r >= 12 {
        let columns = n.min(16);
        let head_bound = head_trace_bound(f, columns);
        if head_bound.bits() + 16 < trace_bound.bits()
            && let Some(factors) =
                recombine_over_columns(f, modular, p, 1, (&head_bound, columns), 2 * r + 32, 8)?
        {
            return Ok(Some(factors));
        }
    }
    let full_bits = r * (r.ilog2() as usize + 1) + 32;
    let trial_bits = 2 * r + 32;
    // With few incidence coordinates, try a shorter first lattice. The
    // unchanged certificate makes an unsuccessful attempt safe to retry.
    let short_bits = if r <= 6 { r + 8 } else { 2 * r + 8 };
    if r <= 12
        && let Some(factors) =
            recombine_with_precision(f, modular, p, 1, &trace_bound, short_bits, 4)?
    {
        return Ok(Some(factors));
    }
    // Start below the Zassenhaus reconstruction bound (Algorithm 4).
    // The lattice still retains every genuine incidence vector; a failed
    // exact reconstruction is inconclusive, not evidence of irreducibility.
    // Keep the ordinary lifting bound on retry to recover larger factors.
    if let Some(factors) = recombine_with_precision(f, modular, p, 1, &trace_bound, trial_bits, 8)?
    {
        return Ok(Some(factors));
    }
    recombine_with_precision(f, modular, p, original_l, &trace_bound, full_bits, 16)
}

fn recombine_with_precision(
    f: &[Coef],
    modular: &[Dup],
    p: u64,
    original_l: usize,
    trace_bound: &BigInt,
    extra_bits: usize,
    column_budget: usize,
) -> PResult<Option<Vec<Dup>>> {
    recombine_over_columns(
        f,
        modular,
        p,
        original_l,
        (trace_bound, f.len() - 1),
        extra_bits,
        column_budget,
    )
}

/// Leading coefficients of `(F/g)*g' mod q` in descending degree order.
/// Only the quotient prefix is retained. The monic quotient recurrence
/// needs the same prefix as the convolution with the derivative.
struct Trace<'a> {
    divisor_tail: &'a [Coef],
    derivative: Vec<BigInt>,
    quotient: Vec<BigInt>,
}

impl<'a> Trace<'a> {
    fn new(g: &'a [Coef]) -> Self {
        debug_assert!(g.len() > 1 && z(&g[0]).is_one());
        let degree = g.len() - 1;
        let derivative = g[..degree]
            .iter()
            .enumerate()
            .map(|(i, c)| z(c) * (degree - i))
            .collect();
        Self {
            divisor_tail: &g[1..],
            derivative,
            quotient: vec![],
        }
    }

    fn next(&mut self, f: &[Coef], modulus: &BigInt, midpoint: &BigInt, j: usize) -> BigInt {
        let degree = self.divisor_tail.len();
        if j < f.len() - degree {
            debug_assert_eq!(j, self.quotient.len());
            let mut coefficient = z(&f[j]).clone();
            for (d, h) in self.divisor_tail.iter().zip(self.quotient.iter().rev()) {
                coefficient -= z(d) * h;
            }
            self.quotient.push(center(coefficient, modulus, midpoint));
        }
        let mut coefficient = BigInt::zero();
        let first = j.saturating_sub(self.quotient.len() - 1);
        let last = j.min(degree - 1);
        for i in first..=last {
            coefficient += &self.derivative[i] * &self.quotient[j - i];
        }
        center(coefficient, modulus, midpoint)
    }
}

fn center(value: BigInt, modulus: &BigInt, midpoint: &BigInt) -> BigInt {
    let value = value.mod_floor(modulus);
    if &value > midpoint {
        value - modulus
    } else {
        value
    }
}

fn recombine_over_columns(
    f: &[Coef],
    modular: &[Dup],
    p: u64,
    original_l: usize,
    (trace_bound, columns): (&BigInt, usize),
    extra_bits: usize,
    column_budget: usize,
) -> PResult<Option<Vec<Dup>>> {
    let r = modular.len();
    let target = trace_bound << extra_bits;
    let mut l = original_l;
    let mut q = BigInt::from(p).pow(l as u32);
    while q <= target {
        q *= p;
        l += 1;
    }
    let lifted = hensel_tree::lift(p, f, modular, l)?;
    let singletons: Vec<_> = (0..r).map(|i| vec![i]).collect();
    if let Some(factors) = reconstruct(f, &lifted, &singletons, &q)? {
        return Ok(Some(factors));
    }
    // Hensel lifting gives a monic product equal to F/lc(F) mod q;
    // in particular each g divides F modulo q. Compute its trace one
    // leading coefficient at a time: a certified split normally uses
    // only a few columns, not a full quotient and product per factor.
    let mut traces: Vec<_> = lifted.iter().map(|g| Trace::new(g)).collect();
    let midpoint = &q >> 1;
    // Truncate low bits before LLL: its bit size must depend on r, not
    // coefficient height. With D >= trace_bound, Q=floor(q/D) and
    // t_i=floor((T_i mod q)/D), any true indicator satisfies
    // sum(v_i*t_i)-k*Q = H/D + k*frac(q/D)-sum(v_i*frac(T_i/D)).
    // Here |H|<=D and |k|<=r+1, so its absolute value is <=2*r+2.
    // This error bound, rather than pretending truncation is exact, is
    // included in the short-vector certificate.
    let divisor = &q >> extra_bits;
    debug_assert!(&divisor >= trace_bound);
    let lattice_modulus = &q / &divisor;
    let scale = BigInt::from(2 * r + 2);
    let mut basis: Vec<Vec<BigInt>> = (0..r)
        .map(|i| {
            (0..r)
                .map(|j| {
                    if i == j {
                        scale.clone()
                    } else {
                        BigInt::zero()
                    }
                })
                .collect()
        })
        .collect();
    let bound = &scale * &scale * (r + 1);
    let mut tried = 0;
    for coefficient in 0..columns {
        super::within_work()?;
        let mut column: Vec<_> = {
            #[cfg(test)]
            let _stage = super::stage_profile::span("recombine.traces");
            traces
                .iter_mut()
                .map(|t| t.next(f, &q, &midpoint, coefficient))
                .collect()
        };
        // If every singleton already satisfies this small-coefficient bound,
        // this column cannot separate any incidence vectors.
        if column.iter().all(|t| &t.abs() <= trace_bound) {
            continue;
        }
        tried += 1;
        if tried > column_budget {
            return Ok(None);
        }
        for value in &mut column {
            if value.is_negative() {
                *value += &q;
            }
            *value /= &divisor;
        }
        let mut extended = vec![];
        for row in &basis {
            let value: BigInt = row.iter().zip(&column).map(|(a, t)| (a / &scale) * t).sum();
            let mut value = value.mod_floor(&lattice_modulus);
            if 2 * &value > lattice_modulus {
                value -= &lattice_modulus;
            }
            let mut next = row.clone();
            next.push(value);
            extended.push(next);
        }
        let mut modulus = vec![BigInt::zero(); r];
        modulus.push(lattice_modulus.clone());
        extended.push(modulus);
        let reduced = match scaled_recombination_lll(&matrix(extended, r + 1), &bound, &scale) {
            Ok(v) => v,
            Err(_) => return Ok(None),
        };
        let Some(next) = project(&reduced, r) else {
            return Ok(None);
        };
        if next.is_empty() {
            return Ok(None);
        }
        basis = next;
        let groups = classes(&basis, r);
        if let Some(factors) = reconstruct(f, &lifted, &groups, &q)? {
            return Ok(Some(factors));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
