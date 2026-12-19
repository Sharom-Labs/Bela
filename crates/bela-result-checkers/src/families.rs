//! Exact certificates for finite-domain claims and affine linear families.
use crate::solutions::{as_expr, bounded, evaluate, rational, variable};
use crate::{CompletenessCertificate as Cert, Verdict};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::Expr;

pub const LINEAR_LIMIT: usize = 6;
pub const FINITE_LIMIT: usize = 64;

#[derive(Debug, Clone)]
pub struct LinearFamily {
    pub rank: usize,
    pub particular: Option<Vec<Expr>>,
    pub basis: Vec<Vec<Expr>>,
}

fn unknown(reason: &'static str) -> Verdict {
    Verdict::Unknown { reason }
}

fn matrix(rows: &[Vec<Expr>]) -> Option<Vec<Vec<Q>>> {
    let cols = rows.first()?.len();
    if rows.len() > LINEAR_LIMIT || !(2..=LINEAR_LIMIT + 1).contains(&cols) {
        return None;
    }
    let anchor = &rows[0][0];
    rows.iter()
        .map(|row| {
            (row.len() == cols).then_some(())?;
            row.iter()
                .map(|v| {
                    anchor.same_context(v).then_some(())?;
                    bounded(rational(v)?).ok()
                })
                .collect()
        })
        .collect()
}

/// Incremental echelon basis; it computes rank but never constructs a solution.
fn rank(rows: impl IntoIterator<Item = Vec<Q>>, width: usize) -> Option<usize> {
    let mut pivots: Vec<Option<Vec<Q>>> = vec![None; width];
    for mut row in rows {
        for col in 0..width {
            if row[col].is_zero() {
                continue;
            }
            if let Some(pivot) = &pivots[col] {
                let scale = row[col].clone();
                for j in col..width {
                    row[j] = bounded(&row[j] - &scale * &pivot[j]).ok()?;
                }
            } else {
                let scale = row[col].clone();
                for v in &mut row[col..] {
                    *v = bounded(&*v / &scale).ok()?;
                }
                pivots[col] = Some(row);
                break;
            }
        }
    }
    Some(pivots.iter().filter(|p| p.is_some()).count())
}

pub fn check_linear_family(rows: &[Vec<Expr>], family: &LinearFamily) -> Verdict {
    fn verify(rows: &[Vec<Expr>], f: &LinearFamily) -> Option<Cert> {
        let a = matrix(rows)?;
        let n = a[0].len() - 1;
        let r = rank(a.iter().map(|row| row[..n].to_vec()), n)?;
        let aug = rank(a.iter().cloned(), n + 1)?;
        let k = n - r;
        if f.rank != r {
            return None;
        }
        if aug > r {
            if f.particular.is_some() || !f.basis.is_empty() {
                return None;
            }
        } else {
            if f.basis.len() != k {
                return None;
            }
            let exact = |v: &[Expr]| -> Option<Vec<Q>> {
                (v.len() == n).then_some(())?;
                v.iter()
                    .map(|e| {
                        rows[0][0].same_context(e).then_some(())?;
                        bounded(rational(e)?).ok()
                    })
                    .collect()
            };
            let point = exact(f.particular.as_deref()?)?;
            let basis = f
                .basis
                .iter()
                .map(|v| exact(v))
                .collect::<Option<Vec<_>>>()?;
            for row in &a {
                let dot = |vector: &[Q]| {
                    row[..n]
                        .iter()
                        .zip(vector)
                        .try_fold(Q::zero(), |s, (x, y)| bounded(s + x * y))
                        .ok()
                };
                if dot(&point)? != row[n] {
                    return None;
                }
                for v in &basis {
                    if !dot(v)?.is_zero() {
                        return None;
                    }
                }
            }
            if rank(basis, n)? != k {
                return None;
            }
        }
        Some(Cert::LinearRank {
            rank: r,
            augmented_rank: aug,
            nullity: k,
        })
    }
    verify(rows, family).map_or_else(
        || unknown("linear rank or affine family not established"),
        |certificate| Verdict::Complete {
            method: "exact-substitution-and-rank-nullity",
            certificate,
        },
    )
}

/// Produce one uniform representation using Gauss-Jordan, not a claim verifier.
pub fn linear_candidate(rows: &[Vec<Expr>]) -> Option<LinearFamily> {
    let mut a = matrix(rows)?;
    let n = a[0].len() - 1;
    let mut pivots = vec![];
    for col in 0..n {
        let row = pivots.len();
        let Some(pivot) = (row..a.len()).find(|&i| !a[i][col].is_zero()) else {
            continue;
        };
        a.swap(row, pivot);
        let scale = a[row][col].clone();
        for j in col..=n {
            a[row][j] = bounded(&a[row][j] / &scale).ok()?;
        }
        for i in 0..a.len() {
            if i == row {
                continue;
            }
            let scale = a[i][col].clone();
            for j in col..=n {
                a[i][j] = bounded(&a[i][j] - &scale * &a[row][j]).ok()?;
            }
        }
        pivots.push(col);
    }
    let rank = pivots.len();
    if a[rank..].iter().any(|row| !row[n].is_zero()) {
        return Some(LinearFamily {
            rank,
            particular: None,
            basis: vec![],
        });
    }
    let c = rows[0][0].context();
    let mut point = vec![Q::zero(); n];
    for (row, &col) in pivots.iter().enumerate() {
        point[col] = a[row][n].clone();
    }
    let encode = |v: Vec<Q>| v.into_iter().map(|q| as_expr(&c, q)).collect::<Vec<_>>();
    let basis = (0..n)
        .filter(|i| !pivots.contains(i))
        .map(|i| {
            let mut v = vec![Q::zero(); n];
            v[i] = Q::one();
            for (row, &col) in pivots.iter().enumerate() {
                v[col] = -&a[row][i];
            }
            encode(v)
        })
        .collect();
    Some(LinearFamily {
        rank,
        particular: Some(encode(point)),
        basis,
    })
}

fn enumerate(
    e: &Expr,
    x: &Expr,
    domain: &[Expr],
    mut visit: impl FnMut(&Expr, bool) -> Option<()>,
) -> Option<()> {
    if !e.same_context(x) || !variable(x) || e.needs_host() || domain.len() > FINITE_LIMIT {
        return None;
    }
    let mut seen = Vec::new();
    for d in domain {
        if !d.same_context(x) {
            return None;
        }
        let q = bounded(rational(d)?).ok()?;
        if seen.contains(&q) {
            return None;
        }
        let at = evaluate(e, x, &q, 0, &mut 1024).ok()?;
        visit(d, at.is_zero())?;
        seen.push(q);
    }
    Some(())
}

pub fn finite_candidate(e: &Expr, x: &Expr, domain: &[Expr]) -> Option<Vec<Expr>> {
    let mut out = Vec::new();
    enumerate(e, x, domain, |value, matched| {
        if matched {
            out.push(value.clone());
        }
        Some(())
    })?;
    Some(out)
}

pub fn check_finite_domain(e: &Expr, x: &Expr, domain: &[Expr], claim: &[Expr]) -> Verdict {
    if claim.len() > FINITE_LIMIT
        || claim
            .iter()
            .enumerate()
            .any(|(i, v)| !v.same_context(x) || claim[..i].contains(v))
    {
        return unknown("invalid finite domain claim");
    }
    let mut matches = 0;
    if enumerate(e, x, domain, |value, matched| {
        if claim.contains(value) != matched {
            return None;
        }
        matches += usize::from(matched);
        Some(())
    })
    .is_none()
        || matches != claim.len()
    {
        return unknown("claim does not exhaust exact finite enumeration");
    }
    Verdict::Complete {
        method: "exact-finite-domain-enumeration",
        certificate: Cert::FiniteEnumeration {
            domain_size: domain.len(),
            matches,
        },
    }
}

// Keep the audit ID recorded in the verification manifest.
#[cfg(test)]
include!("families/tests.rs");
