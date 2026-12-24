//! Whether the linear equations modulo the prime have a solution.
//!
//! The rows are short and most unknowns belong to monomials of a high
//! degree, whose equations have a single unknown. So first the equations with
//! one unknown give its value, one after the other, and only what is left
//! takes elimination.

use std::collections::VecDeque;

use super::Stop;
use super::evaluation::Poly;
use super::field::Field;

/// Field operations of one elimination.
const ELIMINATION: usize = 1_000_000_000;

struct Row {
    /// The unknowns without a value yet, and their coefficients.
    left: Vec<(u32, u64)>,
    constant: u64,
}

/// Whether the equations (one per monomial in `V`: the coefficients of the
/// unknowns 1 to `n`, and the constant in column 0) have a solution.
pub(super) fn consistent(poly: Poly, n: usize, field: &Field) -> Result<bool, Stop> {
    let mut terms: Vec<(u128, u32, u64)> = poly
        .terms
        .into_iter()
        .map(|((m, j), c)| (m, j, c))
        .collect();
    terms.sort_unstable();
    bela_par::work::charge(terms.len());
    let mut rows: Vec<Row> = terms
        .chunk_by(|a, b| a.0 == b.0)
        .map(|row| {
            let constant = if row[0].1 == 0 { row[0].2 } else { 0 };
            Row {
                left: row
                    .iter()
                    .filter(|t| t.1 != 0)
                    .map(|t| (t.1 - 1, t.2))
                    .collect(),
                constant,
            }
        })
        .collect();
    if !substitute(&mut rows, n, field)? {
        return Ok(false);
    }
    eliminate(rows, n, field)
}

/// Solve the equations with one unknown, and put its value into the others,
/// until none is left. False when an equation is contradicted.
fn substitute(rows: &mut [Row], n: usize, field: &Field) -> Result<bool, Stop> {
    let p = field.p;
    let mut places: Vec<Vec<u32>> = vec![vec![]; n];
    let mut queue = VecDeque::new();
    for (i, row) in rows.iter().enumerate() {
        match row.left.len() {
            0 if row.constant != 0 => return Ok(false),
            1 => queue.push_back(i),
            _ => {}
        }
        for (j, _) in &row.left {
            places[*j as usize].push(i as u32);
        }
    }
    while let Some(i) = queue.pop_front() {
        let Some(&(j, c)) = rows[i].left.first() else {
            continue;
        };
        let value = field.mul((p - rows[i].constant) % p, field.invert(c)?);
        for i in std::mem::take(&mut places[j as usize]) {
            let row = &mut rows[i as usize];
            let Some(k) = row.left.iter().position(|t| t.0 == j) else {
                continue;
            };
            bela_par::work::charge(1 + k / 8);
            let (_, c) = row.left.swap_remove(k);
            row.constant = (row.constant + c * value) % p;
            match row.left.len() {
                0 if row.constant != 0 => return Ok(false),
                1 => queue.push_back(i as usize),
                _ => {}
            }
        }
    }
    Ok(true)
}

fn eliminate(mut rows: Vec<Row>, n: usize, field: &Field) -> Result<bool, Stop> {
    let p = field.p;
    rows.retain(|r| !r.left.is_empty());
    // The unknowns in the fewest equations first: a row takes its first
    // unknown as the pivot, which then has to be removed from few rows.
    let mut count = vec![0usize; n];
    for (j, _) in rows.iter().flat_map(|r| &r.left) {
        count[*j as usize] += 1;
    }
    let mut order: Vec<usize> = (0..n).filter(|&j| count[j] > 0).collect();
    order.sort_by_key(|&j| count[j]);
    let n = order.len();
    let mut column = vec![0; count.len()];
    for (k, &j) in order.iter().enumerate() {
        column[j] = k;
    }
    // Short rows first keep the rows sparse; the sort is stable.
    rows.sort_by_key(|r| r.left.len());
    let mut budget = ELIMINATION;
    // The reduced rows by their first column, where they are 1, and the
    // constant in the last column.
    let mut pivots: Vec<Option<Vec<(usize, u64)>>> = vec![None; n];
    let mut dense = vec![0u64; n + 1];
    for row in rows {
        dense.fill(0);
        for (j, c) in row.left {
            dense[column[j as usize]] = c;
        }
        dense[n] = row.constant;
        let mut first = None;
        let mut spent = n / 4;
        for j in 0..n {
            let c = dense[j];
            if c == 0 {
                continue;
            }
            let Some(pivot) = &pivots[j] else {
                first = first.or(Some(j));
                continue;
            };
            spent += pivot.len();
            for &(k, v) in pivot {
                dense[k] = (dense[k] + (p - c) * v) % p;
            }
        }
        bela_par::work::charge(spent);
        budget = budget.checked_sub(spent).ok_or(Stop::Decline)?;
        if bela_par::work::stop() {
            return Err(Stop::Decline);
        }
        match first {
            None if dense[n] != 0 => return Ok(false),
            None => {}
            Some(j) => {
                let inverse = field.invert(dense[j])?;
                pivots[j] = Some(
                    (j..=n)
                        .filter(|&k| dense[k] != 0)
                        .map(|k| (k, field.mul(dense[k], inverse)))
                        .collect(),
                );
            }
        }
    }
    Ok(true)
}
