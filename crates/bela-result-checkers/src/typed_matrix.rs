//! Exact typed matrix claims: cell predicates, or canonical row space.
use crate::{Verdict, local::rational};
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use bela_core::Expr;

#[derive(Clone, Copy)]
pub enum TypedMatrixClaim<'a> {
    Copy(Dense<'a>),
    Rref(Dense<'a>),
    Eye(usize),
    Fill(usize, usize, bool),
}

#[derive(Clone, Copy)]
pub struct Dense<'a>(pub usize, pub usize, pub &'a [Expr]);

impl Dense<'_> {
    fn exact(self) -> Option<Vec<Vec<Q>>> {
        let Self(r, c, cells) = self;
        if !(1..=6).contains(&r) || !(1..=6).contains(&c) || cells.len() != r * c {
            return None;
        }
        cells
            .chunks_exact(c)
            .map(|row| row.iter().map(rational).collect())
            .collect()
    }
}

// Compute the rank of stacked rows, not a reduced matrix. RREF is unique
// once its echelon predicates and equality of row spaces are established.
fn rank(mut rows: Vec<Vec<Q>>, cols: usize) -> Option<usize> {
    let mut k = 0;
    for j in 0..cols {
        let Some(p) = (k..rows.len()).find(|&i| !rows[i][j].is_zero()) else {
            continue;
        };
        rows.swap(k, p);
        let (head, tail) = rows.split_at_mut(k + 1);
        let pivot = &head[k];
        for row in tail.iter_mut().filter(|row| !row[j].is_zero()) {
            let factor = &row[j] / &pivot[j];
            for col in j + 1..cols {
                row[col] -= &factor * &pivot[col];
                if row[col].numer().bits().max(row[col].denom().bits()) > 4096 {
                    return None;
                }
            }
            row[j] = Q::zero();
        }
        k += 1;
    }
    Some(k)
}

fn rref(a: Vec<Vec<Q>>, b: Vec<Vec<Q>>, cols: usize) -> Option<bool> {
    let pivots: Vec<_> = b
        .iter()
        .map(|row| row.iter().position(|q| !q.is_zero()))
        .collect();
    let k = pivots.iter().take_while(|p| p.is_some()).count();
    if pivots[k..].iter().any(Option::is_some) {
        return Some(false);
    }
    let pivots: Vec<_> = pivots[..k].iter().flatten().copied().collect();
    if pivots.windows(2).any(|p| p[0] >= p[1])
        || pivots.iter().enumerate().any(|(i, &j)| {
            !b[i][j].is_one()
                || b.iter()
                    .enumerate()
                    .any(|(l, row)| l != i && !row[j].is_zero())
        })
    {
        return Some(false);
    }
    if rank(a.clone(), cols)? != k {
        return Some(false);
    }
    Some(rank(a.into_iter().chain(b).collect(), cols)? == k)
}

pub fn check_typed_matrix(claim: TypedMatrixClaim<'_>, out: Dense<'_>) -> Verdict {
    use TypedMatrixClaim::*;
    let method = "exact matrix entries or canonical echelon form and equal row spaces";
    let pred = || {
        let b = out.exact()?;
        let same_shape = |a: Dense<'_>| (a.0, a.1) == (out.0, out.1);
        let same_context =
            |a: Dense<'_>| a.2.iter().chain(out.2).all(|e| e.same_context(&out.2[0]));
        Some(match claim {
            Copy(a) => same_shape(a) && same_context(a) && a.exact()? == b,
            Rref(a) => same_shape(a) && same_context(a) && rref(a.exact()?, b, out.1)?,
            Eye(n) => {
                (out.0, out.1) == (n, n)
                    && b.iter().enumerate().all(|(i, row)| {
                        row.iter()
                            .enumerate()
                            .all(|(j, q)| if i == j { q.is_one() } else { q.is_zero() })
                    })
            }
            Fill(r, c, one) => {
                (out.0, out.1) == (r, c)
                    && b.iter()
                        .flatten()
                        .all(|q| if one { q.is_one() } else { q.is_zero() })
            }
        })
    };
    match pred() {
        Some(true) => Verdict::ProvenByExactCheck { method },
        _ => Verdict::Unknown {
            reason: "typed matrix obligation not established",
        },
    }
}

#[cfg(test)]
#[path = "typed_matrix/tests.rs"]
mod tests;
