//! Independent exact rational matrix checks, bounded to 6 by 6.
use crate::{
    Verdict,
    local::{equal, rational},
};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::Expr;

fn cells(a: &[Expr], n: usize) -> Option<Vec<Q>> {
    if !(1..=6).contains(&n) || a.len() != n * n || a.iter().any(|e| !a[0].same_context(e)) {
        return None;
    }
    a.iter().map(rational).collect()
}
fn unknown() -> Verdict {
    Verdict::Unknown {
        reason: "expected bounded square exact rational matrices",
    }
}

pub fn check_inverse(a: &[Expr], n: usize, b: &[Expr]) -> Verdict {
    let (Some(p), Some(q)) = (cells(a, n), cells(b, n)) else {
        return unknown();
    };
    if !a[0].same_context(&b[0]) {
        return unknown();
    }
    let method = "exact matrix identity product";
    for i in 0..n {
        for j in 0..n {
            let expected = if i == j { Q::one() } else { Q::zero() };
            let v: Q = (0..n).map(|k| &p[i * n + k] * &q[k * n + j]).sum();
            if v != expected {
                return equal(&a[0], expected, v, method);
            }
        }
    }
    Verdict::ProvenByExactCheck { method }
}

fn leibniz(a: &[Q], n: usize, row: usize, remaining: u32) -> Q {
    if remaining == 0 {
        return Q::one();
    }
    let mut sum = Q::zero();
    for (i, j) in (0..n).filter(|j| remaining & (1 << j) != 0).enumerate() {
        if !a[row * n + j].is_zero() {
            let v = &a[row * n + j] * leibniz(a, n, row + 1, remaining ^ (1 << j));
            if i % 2 == 0 {
                sum += v;
            } else {
                sum -= v;
            }
        }
    }
    sum
}

pub fn check_det(a: &[Expr], n: usize, candidate: &Expr) -> Verdict {
    let (Some(p), Some(r)) = (cells(a, n), rational(candidate)) else {
        return unknown();
    };
    if !candidate.same_context(&a[0]) {
        return unknown();
    }
    equal(
        candidate,
        leibniz(&p, n, 0, (1 << n) - 1),
        r,
        "exact signed permutation determinant",
    )
}

#[derive(Clone, Debug)]
pub enum MatrixClaim {
    Jordan {
        basis: Vec<Expr>,
        form: Vec<Expr>,
    },
    Lu {
        lower: Vec<Expr>,
        upper: Vec<Expr>,
        permutation: Vec<usize>,
    },
    Cholesky {
        lower: Vec<Expr>,
    },
    Eigenvalues(Vec<(Expr, u32)>),
}

/// Check exact rational factors independently of the decomposition kernels.
pub fn check_matrix_claim(a: &[Expr], n: usize, claim: &MatrixClaim) -> Verdict {
    let Some(aq) = cells(a, n) else {
        return unknown();
    };
    let decode = |b: &[Expr]| {
        if b.iter().any(|e| !a[0].same_context(e)) {
            return None;
        }
        cells(b, n)
    };
    let product =
        |p: &[Q], q: &[Q], i, j| -> Q { (0..n).map(|k| &p[i * n + k] * &q[k * n + j]).sum() };
    let triangular = |p: &[Q], lower: bool| {
        (0..n).all(|i| {
            (0..n).all(|j| (if lower { i >= j } else { i <= j }) || p[i * n + j].is_zero())
        })
    };
    let (valid, method) = match claim {
        MatrixClaim::Jordan { basis, form } => {
            let (Some(p), Some(j)) = (decode(basis), decode(form)) else {
                return unknown();
            };
            let shape = (0..n).all(|r| {
                (0..n).all(|c| {
                    r == c
                        || j[r * n + c].is_zero()
                        || (c == r + 1 && j[r * n + c].is_one() && j[r * n + r] == j[c * n + c])
                })
            });
            let full_rank = !leibniz(&p, n, 0, (1 << n) - 1).is_zero();
            (
                shape
                    && full_rank
                    && (0..n)
                        .all(|r| (0..n).all(|c| product(&aq, &p, r, c) == product(&p, &j, r, c))),
                "exact AP=PJ, nonsingular basis and Jordan block shape",
            )
        }
        MatrixClaim::Lu {
            lower,
            upper,
            permutation,
        } => {
            let (Some(l), Some(u)) = (decode(lower), decode(upper)) else {
                return unknown();
            };
            let mut sorted = permutation.clone();
            sorted.sort_unstable();
            let valid = sorted.into_iter().eq(0..n)
                && triangular(&l, true)
                && triangular(&u, false)
                && (0..n).all(|r| {
                    l[r * n + r].is_one()
                        && (0..n).all(|c| product(&l, &u, r, c) == aq[permutation[r] * n + c])
                });
            (valid, "exact row permutation and triangular PA=LU")
        }
        MatrixClaim::Cholesky { lower } => {
            let Some(l) = decode(lower) else {
                return unknown();
            };
            use num_traits::Signed;
            let valid = triangular(&l, true)
                && (0..n).all(|r| {
                    !l[r * n + r].is_negative()
                        && (0..n).all(|c| {
                            let entry: Q = (0..n).map(|k| &l[r * n + k] * &l[c * n + k]).sum();
                            entry == aq[r * n + c]
                        })
                });
            (
                valid,
                "exact A=LL^T with lower triangular L and nonnegative diagonal",
            )
        }
        MatrixClaim::Eigenvalues(roots) => {
            let method = "signed characteristic determinants at n+1 exact nodes";
            let mut values = std::collections::BTreeMap::new();
            let mut total = 0u32;
            for (expr, mul) in roots {
                let Some(q) = rational(expr).filter(|_| a[0].same_context(expr)) else {
                    return unknown();
                };
                if *mul == 0 || *mul > n as u32 || values.insert(q, *mul).is_some() {
                    return equal(&a[0], Q::one(), Q::zero(), method);
                }
                total += mul;
                if total > n as u32 {
                    return equal(&a[0], Q::one(), Q::zero(), method);
                }
            }
            // Both sides are univariate polynomials of degree n. n+1 exact
            // distinct integer points determine them, not sampled evidence.
            (
                total == n as u32
                    && (0..=n).all(|k| {
                        let t = Q::from_integer(k.into());
                        let mut shifted = aq.iter().map(|v| -v).collect::<Vec<_>>();
                        for i in 0..n {
                            shifted[i * n + i] += &t;
                        }
                        let expected: Q = values
                            .iter()
                            .map(|(q, m)| (&t - q).pow(*m as i32))
                            .product();
                        leibniz(&shifted, n, 0, (1 << n) - 1) == expected
                    }),
                method,
            )
        }
    };
    equal(
        &a[0],
        Q::one(),
        if valid { Q::one() } else { Q::zero() },
        method,
    )
}

#[cfg(test)]
#[path = "matrix/coverage_audit.rs"]
mod coverage_audit;
