//! Layout of a row-major N-dimensional array as alternating rows and columns.
//! Leaves are already rendered, so object bindings retain their printer hooks.

/// Group rendered entries into nested matrix blocks. `block` supplies the
/// environment and delimiters for a body with the given number of columns.
/// Entries must be in row-major order and match the array's shape.
/// Rank-zero and empty arrays retain the existing printer's output behavior.
pub fn ndarray_layout<E>(
    shape: &[usize],
    entries: impl IntoIterator<Item = Result<String, E>>,
    mut block: impl FnMut(usize, &str) -> Result<String, E>,
) -> Result<String, E> {
    let rank = shape.len();
    let mut entries = entries.into_iter();
    if rank == 0 {
        return entries.next().transpose().map(Option::unwrap_or_default);
    }
    let mut level: Vec<Vec<String>> = vec![Vec::new(); rank + 1];
    for entry in entries {
        level[rank].push(entry?);
        let mut even = true;
        for back in (0..rank).rev() {
            if level[back + 1].len() < shape[back] {
                break;
            }
            let inner = std::mem::take(&mut level[back + 1]);
            if even {
                level[back].push(inner.join(" & "));
            } else {
                // This block spans axes `back` (rows) and `back + 1`
                // (columns), not necessarily the array's outermost axis.
                let mut s = block(shape[back + 1], &inner.join("\\\\"))?;
                if inner.len() == 1 {
                    s = format!("\\left[{s}\\right]");
                }
                level[back].push(s);
            }
            even = !even;
        }
    }
    let out = level[0].first().cloned().unwrap_or_default();
    if rank % 2 == 1 {
        return block(shape[0], &out);
    }
    Ok(out)
}

/// The class names `_print_NDimArray` prints (the immutable array
/// classes and the bases a printer subclass may dispatch to).
pub const NDIM_CLASSES: &[&str] = &[
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "DenseNDimArray",
    "SparseNDimArray",
    "ImmutableNDimArray",
    "NDimArray",
];

impl super::LatexPrinter<'_> {
    /// `_print_NDimArray`: nested matrices, rows and columns alternating;
    /// a rank-0 array prints its element.
    pub(super) fn print_ndim_array(&mut self, e: &crate::Expr) -> Option<String> {
        let (flat, shape) = crate::display::str::array_parts(e)?;
        let rank = shape.len();
        if rank == 0 {
            return Some(flat.first().map(|x| self.print(x)).unwrap_or_default());
        }
        let env = match &self.s.mat_str {
            Some(m) => m.clone(),
            None if self.s.mode == super::Mode::Inline => "smallmatrix".into(),
            None if shape[rank - 1] <= 10 => "matrix".into(),
            None => "array".into(),
        };
        let entries: Vec<String> = flat.iter().map(|x| self.print(x)).collect();
        let r: Result<String, ()> =
            ndarray_layout(&shape, entries.into_iter().map(Ok), |cols, body| {
                let spec = if env == "array" {
                    format!("{{{}}}", "c".repeat(cols))
                } else {
                    String::new()
                };
                Ok(self.mat_delimit(format!("\\begin{{{env}}}{spec}{body}\\end{{{env}}}")))
            });
        r.ok()
    }
}

#[cfg(test)]
#[path = "arrays/tests.rs"]
mod tests;
