//! Entry-table formatting and general printer helpers (kernel data only).
use crate::{
    Expr,
    display::{StrPrinter, precedence::precedence},
};
impl StrPrinter<'_> {
    pub fn print_basic(&mut self, name: &str, a: &[Expr]) -> String {
        format!("{name}({})", self.print_args(a))
    }
    pub fn parenthesize_strict(&mut self, e: &Expr, level: u32) -> String {
        let s = self.print(e);
        if precedence(e) < level {
            format!("({s})")
        } else {
            s
        }
    }
    pub fn matrix_table(&mut self, e: &Expr) -> String {
        // Dense and sparse alike: a sparse node stores only its nonzero
        // entries, so read both through the dense view.
        let Ok(m) = crate::matrix_node::to_matrix(e) else {
            return self.print_basic(crate::order::class_name(e), e.args());
        };
        let (rows, cols) = (m.rows, m.cols);
        if rows == 0 || cols == 0 {
            return format!("Matrix({rows}, {cols}, [])");
        }
        let entries = &m.data;
        let mut cells: Vec<Vec<String>> = Vec::with_capacity(rows);
        let mut width = vec![0; cols];
        for i in 0..rows {
            let mut row = Vec::with_capacity(cols);
            for j in 0..cols {
                let s = self.print(&entries[i * cols + j]);
                width[j] = width[j].max(s.chars().count());
                row.push(s);
            }
            cells.push(row);
        }
        if rows > 1
            && let Some(texts) = self.long_texts.as_mut()
        {
            texts.measured = true;
        }
        let lines: Vec<String> = cells
            .into_iter()
            .map(|row| {
                let padded: Vec<String> = row
                    .into_iter()
                    .enumerate()
                    .map(|(j, s)| format!("{s:>w$}", w = width[j]))
                    .collect();
                format!("[{}]", padded.join(", "))
            })
            .collect();
        let table = lines.join(",\n");
        if rows == 1 {
            format!("Matrix([{table}])")
        } else {
            format!("Matrix([\n{table}])")
        }
    }
}
