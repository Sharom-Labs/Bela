//! `MatrixBase.table(printer, ...)`: a matrix's entries printed by the
//! code printer, right-aligned in their columns.

use super::{CodePrinter, R};
use crate::matrix_data::Matrix;

/// The layout of a table: what starts and ends each row, and the row and
/// column separators.
pub struct Layout<'s> {
    pub rowstart: &'s str,
    pub rowend: &'s str,
    pub rowsep: &'s str,
    pub colsep: &'s str,
}

/// `m.table(p, rowstart, rowend, rowsep, colsep)` (`'[]'` for an empty
/// matrix).
pub fn table(p: &mut CodePrinter, m: &Matrix, l: &Layout) -> R<String> {
    if m.rows == 0 || m.cols == 0 {
        return Ok("[]".into());
    }
    let mut res: Vec<Vec<String>> = Vec::new();
    let mut maxlen = vec![0usize; m.cols];
    for i in 0..m.rows {
        let mut row = Vec::new();
        for (j, w) in maxlen.iter_mut().enumerate() {
            let s = p.print(m.get(i, j))?;
            *w = (*w).max(s.chars().count());
            row.push(s);
        }
        res.push(row);
    }
    let rows: Vec<String> = res
        .iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .zip(&maxlen)
                .map(|(s, w)| format!("{s:>w$}"))
                .collect();
            format!("{}{}{}", l.rowstart, cells.join(l.colsep), l.rowend)
        })
        .collect();
    Ok(rows.join(l.rowsep))
}
