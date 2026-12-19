//! Printer rules for the matrix owner's immutable native view.
use bela_core::ext::families::NATIVE_MATRIX;
use bela_core::{Compound, Expr, Node, Number, display::StrPrinter};
use bela_matrix::native as native_matrix;
use bela_matrix::native::{Head, parts};

use crate::ext::PrintRules;
use crate::latex::LatexPrinter;

pub fn install_native_matrix() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::ext::register_family(NATIVE_MATRIX, &Rules));
}

struct Rules;

fn as_usize(e: &Expr) -> Option<usize> {
    match e.as_number()? {
        Number::Integer(n) => n.to_i64()?.try_into().ok(),
        _ => None,
    }
}

/// The rows `[a, b]` of a matrix of concrete size. Do not explode genuinely
/// sparse displays, but packed symmetry uses the same text as dense storage.
fn dense_rows(p: &mut StrPrinter<'_>, e: &Expr, limit: usize) -> Option<Vec<String>> {
    let c = e.context();
    let (m, n) = native_matrix::shape(&c, e).ok()?;
    if m == 0 || n == 0 || m.checked_mul(n)? > limit {
        return None;
    }
    (0..m)
        .map(|i| {
            let row = (0..n)
                .map(|j| Some(p.print(&native_matrix::entry(&c, e, i, j).ok()?)))
                .collect::<Option<Vec<_>>>()?;
            Some(format!("[{}]", row.join(", ")))
        })
        .collect()
}

impl PrintRules for Rules {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        use Head::*;
        let (kind, a) = parts(e)?;
        match kind {
            QrFactors | LuFactors | RowReduction | Subspace | Eigenspace | DiagonalFactors
            | JordanFactors => None,
            NativeFormulaMatrix => Some(format!(
                "Matrix.from_formula(({}, {}), {})",
                p.print(&a[0]),
                p.print(&a[1]),
                p.print(&a[2])
            )),
            NativeSymbolicFill => {
                let rows = a[2]
                    .args()
                    .iter()
                    .map(|row| format!("[{}]", p.stringify(row.args(), ", ", 0)))
                    .collect::<Vec<_>>();
                Some(format!(
                    "Matrix.filled([{}], ({}, {}))",
                    rows.join(", "),
                    p.print(&a[0]),
                    p.print(&a[1])
                ))
            }
            NativeSymbolicBand => {
                let bands = a[2]
                    .args()
                    .iter()
                    .map(|band| {
                        format!("{}: {}", p.print(&band.args()[0]), p.print(&band.args()[1]))
                    })
                    .collect::<Vec<_>>();
                Some(format!(
                    "Matrix.banded(({}, {}), {{{}}})",
                    p.print(&a[0]),
                    p.print(&a[1]),
                    bands.join(", ")
                ))
            }
            MatrixEntryGuard => Some(format!("guarded({})", p.stringify(a, ", ", 0))),
            // Banded storage is internal: a concrete one prints its entries
            // (native matrices compare by entries, not storage).
            NativeSparseMatrix => {
                if let Some(rows) = dense_rows(p, e, 10_000) {
                    return Some(format!("Matrix([{}])", rows.join(", ")));
                }
                Some(format!(
                    "Matrix(shape=({}, {}), bands={})",
                    p.print(&a[0]),
                    p.print(&a[1]),
                    p.print(&a[2])
                ))
            }
            NativePeriodicMatrix => {
                let cols = as_usize(&a[3])?;
                let shape = format!("({}, {})", p.print(&a[0]), p.print(&a[1]));
                let rows = a[4]
                    .args()
                    .chunks(cols)
                    .map(|row| format!("[{}]", p.stringify(row, ", ", 0)))
                    .collect::<Vec<_>>();
                Some(format!("Matrix.filled([{}], {shape})", rows.join(", ")))
            }
            NativeDiagonalMatrix => {
                let (m, n) = native_matrix::shape(&e.context(), e).ok()?;
                let payload = &a[2];
                if m == n && payload.is_one() {
                    return Some(format!("Matrix.identity({n})"));
                }
                if payload.is_zero() {
                    return Some(format!("Matrix.filled(0, ({m}, {n}))"));
                }
                if m == n && matches!(payload.node(), Node::Compound(Compound::Tuple, _)) {
                    return Some(format!(
                        "Matrix.diagonal([{}])",
                        p.stringify(payload.args(), ", ", 0)
                    ));
                }
                Some(format!(
                    "Matrix(diagonal={}, shape=({m}, {n}))",
                    p.print(payload)
                ))
            }
            NativeSymmetricMatrix => Some(format!(
                "Matrix([{}])",
                dense_rows(p, e, usize::MAX)?.join(", ")
            )),
            NativeMatrix => {
                let (m, n) = native_matrix::shape(&e.context(), e).ok()?;
                if m == 0 || n == 0 {
                    return Some(format!("Matrix(shape=({m}, {n}))"));
                }
                let rows = a[2]
                    .args()
                    .chunks(n)
                    .map(|row| format!("[{}]", p.stringify(row, ", ", 0)))
                    .collect::<Vec<_>>();
                Some(format!("Matrix([{}])", rows.join(", ")))
            }
        }
    }

    /// A native matrix of concrete size typesets its entries, as the
    /// dialect's `Matrix` does, whatever its storage (dense, diagonal,
    /// periodic, banded, formula).
    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        use Head::*;
        let (kind, _) = parts(e)?;
        if !matches!(
            kind,
            NativeMatrix
                | NativeDiagonalMatrix
                | NativePeriodicMatrix
                | NativeSparseMatrix
                | NativeSymmetricMatrix
                | NativeSymbolicFill
                | NativeSymbolicBand
                | NativeFormulaMatrix
        ) {
            return None;
        }
        let c = e.context();
        let (m, n) = native_matrix::shape(&c, e).ok()?;
        if m == 0 || n == 0 || m.checked_mul(n)? > 10_000 {
            return None;
        }
        let mut rows = Vec::with_capacity(m);
        for i in 0..m {
            let mut row = Vec::with_capacity(n);
            for j in 0..n {
                row.push(p.print(&native_matrix::entry(&c, e, i, j).ok()?));
            }
            rows.push(row.join(" & "));
        }
        Some(format!(
            "\\left[\\begin{{matrix}}{}\\end{{matrix}}\\right]",
            rows.join("\\\\")
        ))
    }
}
