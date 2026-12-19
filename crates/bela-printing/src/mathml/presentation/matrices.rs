//! Matrices, matrix expressions and indexed objects (`_print_MatrixBase`,
//! `_print_Transpose`, `_print_MatMul`, `_print_MatPow`,
//! `_print_HadamardProduct`, `_print_MatrixElement`, `_print_Indexed`,
//! ...).

use crate::display::precedence::ATOM;
use crate::display::precedence::precedence_traditional;
use crate::expr::{Expr, Node};
use crate::order::sympy_args;
use bela_matrices::MatClass;
use bela_matrices::expressions as mx;

use super::super::content::matrix_entries;
use super::super::{MathmlPrinter, Xml};
use super::{mi, mo, mrow, parens};

impl MathmlPrinter<'_> {
    /// The matrix methods; None for another method.
    pub(super) fn p_matrices(&mut self, e: &Expr, method: &str) -> Option<Xml> {
        let a = e.args();
        Some(match method {
            "MatrixBase" => {
                let Some((rows, cols, flat)) = matrix_entries(e) else {
                    return Some(self.p_basic(e));
                };
                let mut table = Xml::el("mtable");
                for i in 0..rows {
                    let mut row = Xml::el("mtr");
                    for x in &flat[i * cols..(i + 1) * cols] {
                        let p = self.print(x);
                        row.push(Xml::el("mtd").with(p));
                    }
                    table.push(row);
                }
                self.mat_delimit(table)
            }
            "Adjoint" => {
                let m = self.matrix_base(&a[0]);
                Xml::el("msup").with(m).with(mo("&#x2020;"))
            }
            "Transpose" => {
                let m = self.matrix_base(&a[0]);
                Xml::el("msup").with(m).with(mo("T"))
            }
            "Inverse" => {
                let m = self.matrix_base(&a[0]);
                Xml::el("msup").with(m).with(self.print_int(-1))
            }
            "MatPow" => {
                let m = self.matrix_base(&a[0]);
                let x = self.print(&a[1]);
                Xml::el("msup").with(m).with(x)
            }
            "MatMul" => self.p_matmul(e),
            "HadamardProduct" => {
                let prec = precedence_traditional(e);
                let mut row = Xml::el("mrow");
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        row.push(mo("&#x2218;"));
                    }
                    let p = self.parenthesize(x, prec, false);
                    row.push(p);
                }
                row
            }
            "ZeroMatrix" => Xml::leaf("mn", "&#x1D7D8"),
            "OneMatrix" => Xml::leaf("mn", "&#x1D7D9"),
            "Identity" => mi("&#x1D540;"),
            "MatrixElement" => {
                let m = self.parenthesize(&a[0], ATOM, true);
                let mut brac = Xml::el("mrow");
                for (i, x) in a[1..].iter().enumerate() {
                    if i > 0 {
                        brac.push(mo(","));
                    }
                    let p = self.print(x);
                    brac.push(p);
                }
                Xml::el("msub").with(m).with(brac)
            }
            "IndexedBase" => self.print(&a[0]),
            "Indexed" => {
                let base = self.print(&a[0]);
                let idx = if a.len() == 2 {
                    self.print(&a[1])
                } else {
                    self.paren_comma(&a[1..])
                };
                Xml::el("msub").with(base).with(idx)
            }
            _ => return None,
        })
    }

    /// The table in the `mat_delim` brackets.
    fn mat_delimit(&self, table: Xml) -> Xml {
        let (l, r) = match self.s.mat_delim.as_str() {
            "" => return table,
            "[" => ("[", "]"),
            _ => ("(", ")"),
        };
        mrow([mo(l), table, mo(r)])
    }

    /// A matrix raised to a power: a matrix symbol as it is, anything
    /// else in parentheses.
    fn matrix_base(&mut self, m: &Expr) -> Xml {
        let p = self.print(m);
        if mx::is(m, MatClass::MatrixSymbol) {
            p
        } else {
            parens(p)
        }
    }

    /// `_print_MatMul`: the factors joined by `&InvisibleTimes;`, a
    /// leading scalar product's factors in order, a minus sign pulled out.
    fn p_matmul(&mut self, e: &Expr) -> Xml {
        let c = e.context();
        let mut args = sympy_args(e);
        if matches!(args[0].node(), Node::Mul(_)) {
            let mut f = crate::display::order::ordered_factors(&args[0]);
            f.extend(args.drain(1..));
            args = f;
        }
        let mut row = Xml::el("mrow");
        if mx::is(e, MatClass::MatMul) && c.could_extract_minus_sign(e) {
            if args[0].as_number().is_some_and(|n| n.is_minus_one()) {
                args.remove(0);
            } else {
                args[0] = c.neg_(&args[0]);
            }
            row.push(mo("-"));
        }
        let prec = precedence_traditional(e);
        for (i, x) in args.iter().enumerate() {
            if i > 0 {
                row.push(mo("&InvisibleTimes;"));
            }
            let p = self.parenthesize(x, prec, false);
            row.push(p);
        }
        row
    }
}
