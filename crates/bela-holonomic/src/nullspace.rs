//! `_find_nonzero_solution`: a nonzero solution of a homogeneous system
//! over the fraction field `K(x)`, the sum of its nullspace basis.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::Result;
use crate::poly::{Base, Frac};

/// A sparse row: its nonzero entries by column.
type Row = BTreeMap<usize, Frac>;

/// The sum of the nullspace basis of the matrix whose rows are `m`
/// (`ncols` columns). The basis is the one of the reduced row echelon
/// form, which is unique (and so is every canonical fraction in it); it is
/// computed as SymPy's `sdm_irref` does: rows are taken by their leading
/// column and each is reduced only by the pivots it meets, which keeps
/// the intermediate fractions far smaller than a dense elimination.
pub fn nullspace_sum(b: &Base, m: Vec<Vec<Frac>>, ncols: usize) -> Result<Vec<Frac>> {
    let mut rows: Vec<Row> = m
        .into_iter()
        .map(|r| {
            r.into_iter()
                .enumerate()
                .filter(|(_, v)| !v.is_zero())
                .collect::<Row>()
        })
        .filter(|r| !r.is_empty())
        .collect();
    // `sorted(..., key=min)` (stable), then popped from the end.
    rows.sort_by_key(|r| *r.keys().next().expect("a nonzero row"));
    let mut pivot_row: HashMap<usize, Row> = HashMap::new();
    let mut reduced: BTreeSet<usize> = BTreeSet::new();
    let mut nonreduced: BTreeSet<usize> = BTreeSet::new();
    // The pivots whose rows are nonzero at a column.
    let mut nonzero_cols: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    while let Some(mut ai) = rows.pop() {
        ai.retain(|j, _| !reduced.contains(j));
        let meets: Vec<usize> = nonreduced
            .iter()
            .copied()
            .filter(|j| ai.contains_key(j))
            .collect();
        for j in meets {
            cancel(b, &mut ai, &pivot_row[&j], j, |_, _| {})?;
        }
        let Some(&j) = ai.keys().next() else {
            continue;
        };
        let inv = b.fquo(&b.fone(), &ai[&j])?;
        for v in ai.values_mut() {
            *v = b.fmul(v, &inv)?;
        }
        for k in nonzero_cols.remove(&j).unwrap_or_default() {
            let mut ak = pivot_row.remove(&k).expect("a pivot row");
            let mut changes = vec![];
            cancel(b, &mut ak, &ai, j, |l, added| changes.push((l, added)))?;
            for (l, added) in changes {
                if added {
                    nonzero_cols.entry(l).or_default().insert(k);
                } else if let Some(s) = nonzero_cols.get_mut(&l) {
                    s.remove(&k);
                }
            }
            if ak.len() == 1 {
                reduced.insert(k);
                nonreduced.remove(&k);
            }
            pivot_row.insert(k, ak);
        }
        if ai.len() == 1 {
            reduced.insert(j);
        } else {
            nonreduced.insert(j);
            for &l in ai.keys() {
                if l != j {
                    nonzero_cols.entry(l).or_default().insert(j);
                }
            }
        }
        pivot_row.insert(j, ai);
    }
    // `sdm_nullspace_from_rref`, summed: each nonpivot column `j` gives 1
    // at `j` and `-A[p][j]` at the pivot `p` of each row nonzero there.
    let mut sol = vec![b.fzero(); ncols];
    for j in 0..ncols {
        if pivot_row.contains_key(&j) {
            continue;
        }
        sol[j] = b.fadd(&sol[j], &b.fone())?;
        for &p in nonzero_cols.get(&j).into_iter().flatten() {
            let v = b.fneg(&pivot_row[&p][&j])?;
            sol[p] = b.fadd(&sol[p], &v)?;
        }
    }
    Ok(sol)
}

/// `ai -= ai[j] * aj` on the columns of `aj`, dropping column `j`;
/// `changed(l, true)` for a column that becomes nonzero and
/// `changed(l, false)` for one that cancels.
fn cancel(
    b: &Base,
    ai: &mut Row,
    aj: &Row,
    j: usize,
    mut changed: impl FnMut(usize, bool),
) -> Result<()> {
    let aij = ai.remove(&j).expect("a nonzero entry");
    for (&k, ajk) in aj {
        if k == j {
            continue;
        }
        let t = b.fmul(&aij, ajk)?;
        match ai.get(&k) {
            None => {
                ai.insert(k, b.fneg(&t)?);
                changed(k, true);
            }
            Some(aik) => {
                let v = b.fsub(aik, &t)?;
                if v.is_zero() {
                    ai.remove(&k);
                    changed(k, false);
                } else {
                    ai.insert(k, v);
                }
            }
        }
    }
    Ok(())
}
