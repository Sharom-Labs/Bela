//! The part of the ansatz that an integrand can need.
//!
//! Give each variable a weight so that the derivation keeps the weight of a
//! polynomial. A symbolic power `(a + b*x)**m` may have any weight, for
//! example, because its derivative is a multiple of it. Then the derivative of an
//! ansatz has the weights of its terms, and terms with a weight that the integrand
//! doesn't have must have the derivative zero on their own: their unknowns
//! solve a homogeneous system and come out as zero. So they are left out. With
//! several symbolic powers that is nearly the whole ansatz.
//!
//! No weights are computed from the names of functions: the conditions on them
//! are linear, one for each pair of monomials that must have the same weight.
use std::collections::BTreeSet;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, ToPrimitive as _, Zero as _};

/// The exponents of a monomial, one for each variable.
pub(super) type Exponents = Vec<usize>;

/// Linear conditions on the weights of the variables, as the rows of a reduced
/// echelon form, each with its pivot.
struct Conditions {
    variables: usize,
    rows: Vec<(usize, Vec<BigRational>)>,
}

impl Conditions {
    fn new(variables: usize) -> Self {
        Self {
            variables,
            rows: vec![],
        }
    }

    /// Require that the product of the weights and `row` is zero.
    fn add(&mut self, mut row: Vec<BigRational>) {
        for (pivot, known) in &self.rows {
            eliminate(&mut row, known, *pivot);
        }
        let Some(pivot) = row.iter().position(|k| !k.is_zero()) else {
            return;
        };
        let inverse = row[pivot].recip();
        for k in &mut row {
            *k *= &inverse;
        }
        for (_, known) in &mut self.rows {
            eliminate(known, &row, pivot);
        }
        self.rows.push((pivot, row));
    }

    /// Require that the monomials `a` and `b` have the same weight, or that of `a`
    /// is higher by the weight of the variable `by`.
    fn same(&mut self, a: &Exponents, b: &Exponents, by: Option<usize>) {
        let mut row: Vec<_> = a
            .iter()
            .zip(b)
            .map(|(a, b)| BigRational::from(BigInt::from(*a) - BigInt::from(*b)))
            .collect();
        if let Some(i) = by {
            row[i] -= BigRational::one();
        }
        self.add(row);
    }

    /// A basis of the weights that meet the conditions. `None` if one is too
    /// large.
    fn weights(&self) -> Option<Vec<Vec<i64>>> {
        let is_pivot = |i: usize| self.rows.iter().any(|(pivot, _)| *pivot == i);
        let free = (0..self.variables).filter(|i| !is_pivot(*i));
        free.map(|i| {
            let mut weight = vec![BigRational::zero(); self.variables];
            weight[i] = BigRational::one();
            for (pivot, row) in &self.rows {
                weight[*pivot] = -&row[i];
            }
            let common = weight.iter().fold(BigInt::one(), |d, k| d.lcm(k.denom()));
            let whole = |k: &BigRational| (k * &common).to_integer().to_i32().map(i64::from);
            weight.iter().map(whole).collect()
        })
        .collect()
    }
}

/// `row` without its entry at the pivot of `by`.
fn eliminate(row: &mut [BigRational], by: &[BigRational], pivot: usize) {
    if row[pivot].is_zero() {
        return;
    }
    let factor = row[pivot].clone();
    for (k, b) in row.iter_mut().zip(by) {
        *k -= &factor * b;
    }
}

/// What the weights are computed from: the monomials of polynomials.
pub(super) struct Field<'a> {
    /// The derivatives of the variables, times `denominator`.
    pub(super) derivatives: &'a [Vec<Exponents>],
    pub(super) denominator: &'a [Exponents],
    /// The numerator and the denominator of the integrand.
    pub(super) integrand: (&'a [Exponents], &'a [Exponents]),
    /// The denominator of the polynomial part of the ansatz.
    pub(super) below: &'a [Exponents],
    /// The other polynomials that the ansatz has: each of them must have one
    /// weight.
    pub(super) factors: &'a [Vec<Exponents>],
}

/// The weights of the integrand.
pub(super) struct Grading {
    weights: Vec<Vec<i64>>,
    /// Those of the numerators in the polynomial part of the ansatz.
    numerators: BTreeSet<Vec<i64>>,
    /// Whether the integrand has terms of weight zero, like the derivative of a
    /// logarithm.
    pub(super) logarithms: bool,
}

impl Grading {
    /// `None` where no choice of weights leaves anything out.
    pub(super) fn new(field: &Field<'_>) -> Option<Self> {
        let (top, bottom) = field.integrand;
        let (Some(d), Some(q), Some(below)) = (
            field.denominator.first(),
            bottom.first(),
            field.below.first(),
        ) else {
            return None;
        };
        let mut conditions = Conditions::new(field.derivatives.len());
        let homogeneous = [field.denominator, bottom, field.below];
        for p in homogeneous
            .into_iter()
            .chain(field.factors.iter().map(Vec::as_slice))
        {
            for m in p.iter().skip(1) {
                conditions.same(m, &p[0], None);
            }
        }
        for (i, derivative) in field.derivatives.iter().enumerate() {
            for m in derivative {
                conditions.same(m, d, Some(i));
            }
        }
        let weights = conditions.weights()?;
        if weights.is_empty() {
            return None;
        }
        let weight = |m: &Exponents| weight(&weights, m);
        let difference = |a: &[i64], b: &[i64]| -> Vec<i64> {
            let pairs = a.iter().zip(b);
            pairs.map(|(a, b)| a - b).collect()
        };
        let found: BTreeSet<_> = top
            .iter()
            .map(|m| difference(&weight(m), &weight(q)))
            .collect();
        let shift: Vec<i64> = weight(below).iter().map(|w| -w).collect();
        Some(Self {
            logarithms: found.iter().any(|w| w.iter().all(|w| *w == 0)),
            numerators: found.iter().map(|w| difference(w, &shift)).collect(),
            weights,
        })
    }

    /// Whether the ansatz needs the monomial.
    pub(super) fn needs(&self, m: &Exponents) -> bool {
        self.numerators.contains(&weight(&self.weights, m))
    }
}

fn weight(weights: &[Vec<i64>], m: &Exponents) -> Vec<i64> {
    let product = |w: &Vec<i64>| w.iter().zip(m).map(|(w, k)| w * *k as i64).sum();
    weights.iter().map(product).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// For `x` and `y = (a + b*x)**m`, with `y' = b*m*y/(a + b*x)`.
    fn power<'a>(
        top: &'a [Exponents],
        derivatives: &'a [Vec<Exponents>],
        line: &'a [Exponents],
        one: &'a [Exponents],
    ) -> Field<'a> {
        Field {
            derivatives,
            denominator: line,
            integrand: (top, one),
            below: one,
            factors: &[],
        }
    }

    #[test]
    fn a_power_keeps_its_exponent() {
        let (line, one) = (vec![vec![0, 0], vec![1, 0]], vec![vec![0, 0]]);
        let derivatives = vec![line.clone(), vec![vec![0, 1]]];
        // x**2*y
        let top = vec![vec![2, 1]];
        let grading = Grading::new(&power(&top, &derivatives, &line, &one)).unwrap();
        assert!(grading.needs(&vec![3, 1]) && grading.needs(&vec![0, 1]));
        assert!(!grading.needs(&vec![1, 0]) && !grading.needs(&vec![0, 2]));
        assert!(!grading.logarithms);
        // x**2*y + 1
        let top = vec![vec![2, 1], vec![0, 0]];
        let grading = Grading::new(&power(&top, &derivatives, &line, &one)).unwrap();
        assert!(grading.needs(&vec![3, 1]) && grading.needs(&vec![1, 0]));
        assert!(!grading.needs(&vec![0, 2]));
        assert!(grading.logarithms);
    }

    #[test]
    fn a_sum_with_a_power_below_fixes_the_weight() {
        let (line, one) = (vec![vec![0, 0], vec![1, 0]], vec![vec![0, 0]]);
        let derivatives = vec![line.clone(), vec![vec![0, 1]]];
        let top = vec![vec![2, 1]];
        // y + 1 is a factor of the denominator.
        let factors = vec![vec![vec![0, 0], vec![0, 1]]];
        let field = Field {
            factors: &factors,
            ..power(&top, &derivatives, &line, &one)
        };
        assert!(Grading::new(&field).is_none());
    }

    #[test]
    fn a_tangent_has_no_weight() {
        // t' = 1 + t**2
        let one = vec![vec![0, 0]];
        let derivatives = vec![one.clone(), vec![vec![0, 0], vec![0, 2]]];
        let top = vec![vec![1, 1]];
        assert!(Grading::new(&power(&top, &derivatives, &one, &one)).is_none());
    }
}
