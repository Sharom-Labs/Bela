//! The Octave and Julia printers' matrices, matrix elements and slices.

use super::super::table::{Layout, table};
use super::super::{CodePrinter, R};
use super::julia;
use crate::display::precedence;
use crate::display::to_str;
use crate::expr::Expr;
use crate::matrix_node::to_matrix;

/// `_print_MatrixBase`: `[a b; c d]`.
pub(super) fn matrix_base(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let m = to_matrix(e)?;
    if (m.rows, m.cols) == (0, 0) && !julia(p) {
        return Ok("[]".into());
    }
    if m.rows == 0 || m.cols == 0 {
        return Ok(format!("zeros({}, {})", m.rows, m.cols));
    }
    if (m.rows, m.cols) == (1, 1) {
        if julia(p) {
            return Ok(format!("[{}]", to_str(m.get(0, 0))));
        }
        return p.print(m.get(0, 0));
    }
    if !julia(p) {
        let mut rows = Vec::new();
        for i in 0..m.rows {
            let row: Vec<String> = (0..m.cols)
                .map(|j| p.print(m.get(i, j)))
                .collect::<R<_>>()?;
            rows.push(row.join(" "));
        }
        return Ok(format!("[{}]", rows.join("; ")));
    }
    if m.cols == 1 {
        let items: Vec<String> = (0..m.rows)
            .map(|i| p.print(m.get(i, 0)))
            .collect::<R<_>>()?;
        return Ok(format!("[{}]", items.join(", ")));
    }
    let layout = Layout {
        rowstart: "",
        rowend: "",
        rowsep: if m.rows == 1 { "\n" } else { ";\n" },
        colsep: " ",
    };
    Ok(format!("[{}]", table(p, &m, &layout)?))
}

/// `_print_MatrixElement`: one-based indices.
pub(super) fn element(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let s = p.parenthesize_strict(&a[0], precedence::ATOM)?;
    let c = e.context();
    let i = to_str(&c.add([a[1].clone(), c.one()])?);
    let j = to_str(&c.add([a[2].clone(), c.one()])?);
    Ok(if julia(p) {
        format!("{s}[{i},{j}]")
    } else {
        format!("{s}({i}, {j})")
    })
}

/// `_print_MatrixSlice`: `A(2:end, 1:2:5)`.
pub(super) fn slice(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let a = e.args();
    let (rows, cols) = bela_matrices::shape(&a[0])?;
    let r = strslice(p, &a[1], &rows)?;
    let c = strslice(p, &a[2], &cols)?;
    let parent = p.print(&a[0])?;
    Ok(if julia(p) {
        format!("{parent}[{r},{c}]")
    } else {
        format!("{parent}({r}, {c})")
    })
}

fn strslice(p: &mut CodePrinter, x: &Expr, lim: &Expr) -> R<String> {
    let c = x.context();
    let s = x.args();
    let l = c.add([s[0].clone(), c.one()])?;
    let (h, step) = (&s[1], &s[2]);
    let lstr = p.print(&l)?;
    let hstr = if h == lim {
        "end".to_string()
    } else {
        p.print(h)?
    };
    if step.is_one() {
        if l.is_one() && h == lim {
            return Ok(":".into());
        }
        if &l == h {
            return Ok(lstr);
        }
        return Ok(format!("{lstr}:{hstr}"));
    }
    Ok(format!("{lstr}:{}:{hstr}", p.print(step)?))
}

/// `_print_SparseRepMatrix`: `sparse(I, J, AIJ, rows, cols)` of the
/// one-based indices and values of `col_list()` (row vectors for Octave,
/// columns for Julia).
pub(super) fn sparse(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let m = to_matrix(e)?;
    let c = e.context();
    let mut entries: Vec<(usize, usize, Expr)> = vec![];
    for j in 0..m.cols {
        for i in 0..m.rows {
            let v = m.get(i, j);
            if !matches!(v.as_number(), Some(crate::Number::Integer(n)) if n.is_zero()) {
                entries.push((i, j, v.clone()));
            }
        }
    }
    let vector = |xs: Vec<Expr>| {
        let n = xs.len();
        let mat = if julia(p) {
            crate::matrix_data::Matrix::new(n, if n == 0 { 0 } else { 1 }, xs)
        } else {
            crate::matrix_data::Matrix::new(if n == 0 { 0 } else { 1 }, n, xs)
        };
        crate::matrix_node::from_matrix(&c, &mat)
    };
    let i = vector(entries.iter().map(|t| c.int(t.0 as i64 + 1)).collect());
    let j = vector(entries.iter().map(|t| c.int(t.1 as i64 + 1)).collect());
    let aij = vector(entries.into_iter().map(|t| t.2).collect());
    Ok(format!(
        "sparse({}, {}, {}, {}, {})",
        p.print(&i)?,
        p.print(&j)?,
        p.print(&aij)?,
        m.rows,
        m.cols
    ))
}
