//! Matrices: `_print_MatrixBase` (the matrix environment),
//! `_print_MatMul`, `_print_MatPow`, `_print_Transpose`, `_print_Adjoint`,
//! `_print_MatrixElement`, `_print_Trace`, `_print_Determinant`, ...
//! (SymPy 1.14's `sympy/printing/latex.py`).

use crate::display::precedence::ATOM;
use crate::display::precedence::MUL;
use crate::display::precedence::POW;
use crate::display::precedence::precedence_traditional;
use crate::expr::{Expr, Node};
use bela_matrices::MatClass;
use bela_matrices::expressions::as_int;
use bela_matrices::expressions::is_matrix_expr;
use bela_matrices::expressions::{self as mx};

use super::{LatexPrinter, Mode};

impl LatexPrinter<'_> {
    /// A matrix node.
    pub(super) fn print_matrix(&mut self, e: &Expr, c: MatClass, a: &[Expr]) -> String {
        let plain = self.s.mat_symbol_style == "plain";
        match c {
            MatClass::ImmutableDenseMatrix | MatClass::ImmutableSparseMatrix => {
                let s = self.matrix_contents(e);
                self.mat_delimit(s)
            }
            MatClass::MatrixSymbol => self.print_matrix_symbol(e, a),
            MatClass::Identity | MatClass::GenericIdentity => {
                if plain {
                    r"\mathbb{I}".into()
                } else {
                    r"\mathbf{I}".into()
                }
            }
            MatClass::ZeroMatrix | MatClass::GenericZeroMatrix => {
                if plain {
                    "0".into()
                } else {
                    r"\mathbf{0}".into()
                }
            }
            MatClass::OneMatrix => {
                if plain {
                    "1".into()
                } else {
                    r"\mathbf{1}".into()
                }
            }
            MatClass::MatAdd => self.print_add(e, None),
            // `_print_PermutationMatrix`.
            MatClass::PermutationMatrix => format!("P_{{{}}}", self.print(&a[0])),
            // `_print_DFT` (and `_print_IDFT`).
            MatClass::DFT | MatClass::IDFT => {
                format!("\\text{{{}}}_{{{}}}", c.name(), self.print(&a[0]))
            }
            MatClass::MatMul => self.print_matmul(e),
            MatClass::MatPow | MatClass::Inverse => {
                let (b, x) = (&a[0], &a[1]);
                let ex = self.print(x);
                if !mx::is(b, MatClass::MatrixSymbol) && is_matrix_expr(b) {
                    return format!("\\left({}\\right)^{{{ex}}}", self.print(b));
                }
                let bs = self.print(b);
                if bs.contains('^') {
                    format!("\\left({bs}\\right)^{{{ex}}}")
                } else {
                    format!("{bs}^{{{ex}}}")
                }
            }
            MatClass::Transpose => self.print_transposed(e, &a[0], "T"),
            MatClass::Adjoint => {
                let style = self.s.adjoint_style.clone();
                self.print_transposed(e, &a[0], &style)
            }
            MatClass::MatrixElement => {
                let m = self.parenthesize_strict(&a[0], ATOM);
                format!("{{{m}}}_{{{},{}}}", self.print(&a[1]), self.print(&a[2]))
            }
            MatClass::MatrixSlice => self.print_slice(a),
            MatClass::HadamardProduct | MatClass::KroneckerProduct => {
                let op = if c == MatClass::HadamardProduct {
                    r" \circ "
                } else {
                    r" \otimes "
                };
                let parts: Vec<String> =
                    a.iter().map(|x| self.parenthesize_strict(x, POW)).collect();
                parts.join(op)
            }
            MatClass::HadamardPower => {
                let ex = self.print(&a[1]);
                let base = self.power_base(&a[0]);
                if precedence_traditional(&a[1]) < MUL {
                    format!("{base}^{{\\circ \\left({{{ex}}}\\right)}}")
                } else {
                    format!("{base}^{{\\circ {{{ex}}}}}")
                }
            }
            MatClass::Trace => format!("\\operatorname{{tr}}\\left({} \\right)", self.print(&a[0])),
            MatClass::Determinant => {
                let m = &a[0];
                if mx::is_explicit(m) {
                    return format!("\\left|{{{}}}\\right|", self.matrix_contents(m));
                }
                if mx::is(m, MatClass::BlockMatrix) {
                    let b = &m.args()[0];
                    return format!("\\left|{{{}}}\\right|", self.matrix_contents(b));
                }
                format!("\\left|{{{}}}\\right|", self.print(m))
            }
            MatClass::BlockMatrix | MatClass::BlockDiagMatrix => {
                match mx::blockmatrix::blocks_expr(e) {
                    Ok(b) => self.print(&b),
                    Err(_) => self.print_basic(e),
                }
            }
            MatClass::DotProduct => {
                let level = precedence_traditional(e);
                format!(
                    "{} \\cdot {}",
                    self.parenthesize(&a[0], level),
                    self.parenthesize(&a[1], level)
                )
            }
            MatClass::ElementwiseApplyFunction => {
                format!(
                    "{{{}}}_{{\\circ}}\\left({{{}}}\\right)",
                    self.print(&a[0]),
                    self.print(&a[1])
                )
            }
            _ => self.print_basic(e),
        }
    }

    /// `_print_MatrixSymbol`: `_print_Symbol` with `mat_symbol_style`.
    fn print_matrix_symbol(&mut self, e: &Expr, a: &[Expr]) -> String {
        if let Some((_, name)) = self.s.symbol_names.iter().find(|(k, _)| k == e) {
            return name.clone();
        }
        let name = match a[0].node() {
            Node::Symbol(s) => s.name().to_string(),
            _ => crate::order::atom_str(&a[0]),
        };
        let bold = self.s.mat_symbol_style == "bold";
        self.name_tex(&name, bold)
    }

    /// `_print_Transpose` and `_print_Adjoint`: `X^{T}`, `\left(X Y\right)^{T}`.
    fn print_transposed(&mut self, e: &Expr, m: &Expr, sup: &str) -> String {
        let atomic = mx::is(m, MatClass::MatrixSymbol) || mx::is(m, MatClass::BlockMatrix);
        if !atomic && is_matrix_expr(m) {
            return format!("\\left({}\\right)^{{{sup}}}", self.print(m));
        }
        let s = self.parenthesize_with(m, precedence_traditional(e), false, true);
        if s.contains('^') {
            format!("\\left({s}\\right)^{{{sup}}}")
        } else {
            format!("{s}^{{{sup}}}")
        }
    }

    /// `_print_MatMul`: a leading minus sign, nested products in brackets.
    fn print_matmul(&mut self, e: &Expr) -> String {
        let ctx = e.context();
        let level = precedence_traditional(e);
        let mut args = e.args().to_vec();
        let minus = ctx.could_extract_minus_sign(e);
        if minus {
            if args[0]
                .as_number()
                .is_some_and(|n| n.is_minus_one() && n.is_exact())
            {
                args.remove(0);
            } else {
                args[0] = ctx.neg_(&args[0]);
            }
        }
        let parts: Vec<String> = args
            .iter()
            .map(|x| {
                if matches!(x.node(), Node::Mul(_)) {
                    self.print(x)
                } else {
                    self.parenthesize(x, level)
                }
            })
            .collect();
        let s = parts.join(" ");
        if minus { format!("- {s}") } else { s }
    }

    /// `_print_MatrixSlice`.
    fn print_slice(&mut self, a: &[Expr]) -> String {
        let parent = &a[0];
        let (rows, cols) = mx::shape(parent).unwrap_or_else(|_| {
            let c = parent.context();
            (c.zero(), c.zero())
        });
        let mut part = |s: &Expr, dim: &Expr| -> String {
            let mut x: Vec<Option<Expr>> = s.args().iter().cloned().map(Some).collect();
            if x[2].as_ref().is_some_and(Expr::is_one) {
                x.pop();
            }
            if x[0].as_ref().is_some_and(Expr::is_zero) {
                x[0] = None;
            }
            if x[1].as_ref() == Some(dim) {
                x[1] = None;
            }
            let ps: Vec<String> = x
                .iter()
                .map(|v| v.as_ref().map_or(String::new(), |v| self.print(v)))
                .collect();
            ps.join(":")
        };
        let r = part(&a[1], &rows);
        let c = part(&a[2], &cols);
        format!(
            "{}\\left[{r}, {c}\\right]",
            self.parenthesize_strict(parent, ATOM)
        )
    }

    /// `_print_matrix_contents` of an explicit matrix node.
    pub(super) fn matrix_contents(&mut self, e: &Expr) -> String {
        // The entries row by row (a sparse matrix stores only its nonzero
        // ones).
        let (rows, cols, flat) = match crate::matrix_node::to_matrix(e) {
            Ok(m) => (m.rows, m.cols, m.data),
            Err(_) => {
                let a = e.args();
                (
                    as_int(&a[0]).unwrap_or(0) as usize,
                    as_int(&a[1]).unwrap_or(0) as usize,
                    a[2].args().to_vec(),
                )
            }
        };
        let lines: Vec<String> = (0..rows)
            .map(|i| {
                let row: Vec<String> = flat[i * cols..(i + 1) * cols]
                    .iter()
                    .map(|x| self.print(x))
                    .collect();
                row.join(" & ")
            })
            .collect();
        let env = match &self.s.mat_str {
            Some(m) => m.clone(),
            None if self.s.mode == Mode::Inline => "smallmatrix".into(),
            None if cols <= 10 => "matrix".into(),
            None => "array".into(),
        };
        let spec = if env == "array" {
            format!("{{{}}}", "c".repeat(cols))
        } else {
            String::new()
        };
        format!("\\begin{{{env}}}{spec}{}\\end{{{env}}}", lines.join("\\\\"))
    }

    /// The `mat_delim` brackets.
    pub(super) fn mat_delimit(&self, s: String) -> String {
        let right = match self.s.mat_delim.as_str() {
            "" => return s,
            "(" => ")",
            "[" => "]",
            d => d,
        };
        format!("\\left{}{s}\\right{right}", self.s.mat_delim)
    }
}
