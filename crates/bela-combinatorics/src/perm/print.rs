//! The LaTeX form of a permutation (SymPy's `LatexPrinter._print_Cycle`
//! and `_print_Permutation`).

use super::forms::cyclic_form;

/// `xs` printed and joined with `sep`.
fn join(xs: impl Iterator<Item = usize>, sep: &str) -> String {
    xs.map(|x| x.to_string()).collect::<Vec<_>>().join(sep)
}

/// The LaTeX form of the permutation `a`: its cycles, `\left( 1\; 3\right)`
/// each, with the largest point as a singleton when it is fixed; else
/// (`!cyclic`) the two-line `pmatrix` of the points and their images.
pub fn latex(a: &[usize], cyclic: bool) -> String {
    let n = a.len();
    if n == 0 {
        return r"\left( \right)".into();
    }
    if cyclic {
        let mut cycles = cyclic_form(a);
        if a[n - 1] == n - 1 {
            cycles.push(vec![n - 1]);
        }
        return cycles
            .iter()
            .map(|c| format!("\\left( {}\\right)", join(c.iter().copied(), "\\; ")))
            .collect();
    }
    let upper = join(0..n, " & ");
    let lower = join(a.iter().copied(), " & ");
    format!("\\begin{{pmatrix}} {upper} \\\\ {lower} \\end{{pmatrix}}")
}

#[cfg(test)]
#[path = "print/tests.rs"]
mod tests;
