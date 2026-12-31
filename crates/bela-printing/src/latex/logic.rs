//! Relationals, logic functions and `Piecewise`.

use crate::expr::{Compound, Expr, Node, Special};
use crate::order::sort_key;

use super::LatexPrinter;
use super::kinds::is_boolean;

impl LatexPrinter<'_> {
    /// `_print_Relational`.
    pub(super) fn print_relational(&mut self, k: Compound, a: &[Expr]) -> String {
        let op = match k {
            Compound::Equality => "=",
            Compound::Unequality => r"\neq",
            Compound::StrictGreaterThan if self.s.itex => r"\gt",
            Compound::StrictGreaterThan => ">",
            Compound::StrictLessThan if self.s.itex => r"\lt",
            Compound::StrictLessThan => "<",
            Compound::GreaterThan => r"\geq",
            _ => r"\leq",
        };
        format!("{} {op} {}", self.print(&a[0]), self.print(&a[1]))
    }

    /// `_print_LogOp(args, char)`: the arguments joined by `char`, the
    /// logic ones (other than negations) in brackets.
    fn log_op(&mut self, args: &[Expr], char: &str) -> String {
        let mut tex = String::new();
        for (i, arg) in args.iter().enumerate() {
            let s = self.print(arg);
            let bracket =
                is_boolean(arg) && !matches!(arg.node(), Node::Compound(Compound::Not, _));
            let s = if bracket {
                format!("\\left({s}\\right)")
            } else {
                s
            };
            if i == 0 {
                tex = s;
            } else {
                tex += &format!(" {char} {s}");
            }
        }
        tex
    }

    /// `log_op` of the arguments sorted by `default_sort_key`.
    fn sorted_log_op(&mut self, args: &[Expr], char: &str) -> String {
        let mut args = args.to_vec();
        crate::order::sort_by_key(&mut args, sort_key);
        self.log_op(&args, char)
    }

    /// The logic functions: `_print_And`, `_print_Or`, `_print_Xor`,
    /// `_print_Implies`, `_print_Equivalent` and `_print_Not`; None for
    /// the ones SymPy prints as `_print_Basic`.
    pub(super) fn print_logic(&mut self, k: Compound, a: &[Expr]) -> Option<String> {
        Some(match k {
            Compound::And => self.sorted_log_op(a, r"\wedge"),
            Compound::Or => self.sorted_log_op(a, r"\vee"),
            Compound::Xor => self.sorted_log_op(a, r"\veebar"),
            Compound::Implies => self.log_op(a, r"\Rightarrow"),
            Compound::Equivalent => self.sorted_log_op(a, r"\Leftrightarrow"),
            Compound::Not => {
                let arg = &a[0];
                match arg.node() {
                    Node::Compound(Compound::Equivalent, xs) => {
                        self.sorted_log_op(xs, r"\not\Leftrightarrow")
                    }
                    Node::Compound(Compound::Implies, xs) => self.log_op(xs, r"\not\Rightarrow"),
                    _ if is_boolean(arg) => format!("\\neg \\left({}\\right)", self.print(arg)),
                    _ => format!("\\neg {}", self.print(arg)),
                }
            }
            _ => return None,
        })
    }

    /// `_print_Piecewise`.
    pub(super) fn print_piecewise(&mut self, pairs: &[Expr]) -> String {
        let mut ecpairs = Vec::new();
        for (i, pair) in pairs.iter().enumerate() {
            let (e, c) = (&pair.args()[0], &pair.args()[1]);
            let last = i + 1 == pairs.len();
            if last && matches!(c.node(), Node::Special(Special::True)) {
                ecpairs.push(format!("{} & \\text{{otherwise}}", self.print(e)));
            } else {
                ecpairs.push(format!(
                    "{} & \\text{{for}}\\: {}",
                    self.print(e),
                    self.print(c)
                ));
            }
        }
        format!("\\begin{{cases}} {} \\end{{cases}}", ecpairs.join(" \\\\"))
    }
}
