//! Relationals and logic (`_print_Relational`, `_print_LogOp`,
//! `_print_And`, `_print_Not`, `_print_bool`, ...).

use crate::expr::Expr;
use crate::order::{sort_key, sympy_args};

use super::super::{MathmlPrinter, Xml, tags};
use super::{mi, mo, mrow, parens};

/// `e.is_Boolean`: a logic function or `true`/`false` (not a symbol or a
/// relational).
fn is_boolean(e: &Expr) -> bool {
    tags::mro(e)
        .iter()
        .any(|c| matches!(*c, "BooleanFunction" | "BooleanAtom"))
}

/// `e.is_Not`.
fn is_not(e: &Expr) -> bool {
    matches!(
        e.node(),
        crate::expr::Node::Compound(crate::expr::Compound::Not, _)
    )
}

impl MathmlPrinter<'_> {
    /// The logic methods; None for another method.
    pub(super) fn p_logic(&mut self, e: &Expr, method: &str) -> Option<Xml> {
        let sorted = || {
            let mut a = sympy_args(e);
            crate::order::sort_by_key(&mut a, sort_key);
            a
        };
        Some(match method {
            "Relational" => {
                let a = e.args();
                let lhs = self.print(&a[0]);
                let op = self.tag(e);
                let rhs = self.print(&a[1]);
                mrow([lhs, mo(&op), rhs])
            }
            "And" => self.log_op(&sorted(), "&#x2227;"),
            "Or" => self.log_op(&sorted(), "&#x2228;"),
            "Xor" => self.log_op(&sorted(), "&#x22BB;"),
            "Implies" => self.log_op(&sympy_args(e), "&#x21D2;"),
            "Equivalent" => self.log_op(&sorted(), "&#x21D4;"),
            "Not" => {
                let a = &e.args()[0];
                let p = self.print(a);
                let x = if is_boolean(a) { parens(p) } else { p };
                mrow([mo("&#xAC;"), x])
            }
            "BooleanTrue" | "BooleanFalse" | "bool" => {
                let tag = self.tag(e);
                mi(&tag)
            }
            _ => return None,
        })
    }

    /// `_print_LogOp(args, symbol)`: the arguments joined by the symbol,
    /// logic functions (but `Not`) in parentheses.
    fn log_op(&mut self, args: &[Expr], symbol: &str) -> Xml {
        let mut row = Xml::el("mrow");
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                row.push(mo(symbol));
            }
            let p = self.print(a);
            row.push(if is_boolean(a) && !is_not(a) {
                parens(p)
            } else {
                p
            });
        }
        row
    }
}
