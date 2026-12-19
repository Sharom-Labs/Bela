//! Existing explicit-matrix display policy, moved from Value::py_str.
use bela_core::matrix_data::Matrix;
use bela_native_base::Result;

pub fn matrix_str(m: &Matrix) -> Result<String> {
    // `MatrixBase.__str__`: `Matrix(<tolist()>)` on one line.
    if m.rows == 0 || m.cols == 0 {
        return Ok(format!("Matrix({}, {}, [])", m.rows, m.cols));
    }
    let mut rows = Vec::with_capacity(m.rows);
    for r in 0..m.rows {
        let cells = (0..m.cols)
            .map(|c| bela_core::display::to_str_checked(&m.data[r * m.cols + c]))
            .collect::<bela_core::Result<Vec<_>>>()?;
        rows.push(format!("[{}]", cells.join(", ")));
    }
    Ok(format!("Matrix([{}])", rows.join(", ")))
}
