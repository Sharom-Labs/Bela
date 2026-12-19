//! LaTeX of the `sympy.tensor.tensor` classes: `_print_TensorIndex`,
//! `_print_Tensor`, `_print_TensorElement`, `_print_TensMul`,
//! `_print_TensAdd` and `_print_PartialDerivative`, else `_print_Basic`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::text::traditional_args;
use crate::display::precedence::ADD;
use crate::display::precedence::MUL;
use crate::expr::Expr;
use crate::tens::{self, TensClass as T};
use bela_printing::latex::LatexPrinter;

pub(super) trait LatexTens {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> String;
    fn tensor_indices(&mut self, name: &Expr, indices: &[Expr], map: &[(Expr, Expr)]) -> String;
}

impl LatexTens for LatexPrinter<'_> {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> String {
        match c {
            T::TensorIndex => format!(
                "{{}}{}{{{}}}",
                if tens::is_up(e) { "^" } else { "_" },
                self.print(&a[0])
            ),
            T::Tensor => {
                let name = tens::component(e).args()[0].clone();
                self.tensor_indices(&name, tens::tensor_indices(e), &[])
            }
            T::TensorElement => {
                let inner = &a[0];
                let name = inner.args()[0].args()[0].clone();
                let Ok(indices) = tens::expr::get_indices(inner) else {
                    return self.print_basic(e);
                };
                let map = tens::element::index_map(e);
                self.tensor_indices(&name, &indices, &map)
            }
            T::TensMul => {
                let (sign, args) = traditional_args(e, a);
                let parts: Vec<String> = args.iter().map(|x| self.parenthesize(x, MUL)).collect();
                format!("{sign}{}", parts.concat())
            }
            T::TensAdd => {
                let mut parts: Vec<String> = a.iter().map(|x| self.parenthesize(x, ADD)).collect();
                parts.sort();
                parts.join(" + ").replace("+ -", "- ")
            }
            T::PartialDerivative => {
                let vars = &a[1..];
                let body = self.parenthesize_with(&a[0], MUL, false, false);
                if vars.len() == 1 {
                    format!(
                        "\\frac{{\\partial}}{{\\partial {{{}}}}}{{{body}}}",
                        self.print(&vars[0])
                    )
                } else {
                    let ds: Vec<String> = vars
                        .iter()
                        .map(|v| format!("\\partial {{{}}}", self.print(v)))
                        .collect();
                    format!(
                        "\\frac{{\\partial^{{{}}}}}{{{}}}{{{body}}}",
                        vars.len(),
                        ds.join(" ")
                    )
                }
            }
            _ => self.print_basic(e),
        }
    }

    /// `_printer_tensor_indices(name, indices, index_map)`.
    fn tensor_indices(&mut self, name: &Expr, indices: &[Expr], map: &[(Expr, Expr)]) -> String {
        let mut out = self.print(name);
        let mut last: Option<bool> = None;
        let mut prev_map = false;
        for index in indices {
            let up = tens::is_up(index);
            let mapped = map.iter().find(|(k, _)| k == index).map(|(_, v)| v.clone());
            if (mapped.is_some() || prev_map) && last == Some(up) {
                out.push(',');
            }
            if last != Some(up) {
                if last.is_some() {
                    out.push('}');
                }
                out += if up { "{}^{" } else { "{}_{" };
            }
            out += &self.print(&index.args()[0]);
            if let Some(v) = mapped {
                out.push('=');
                out += &self.print(&v);
                prev_map = true;
            } else {
                prev_map = false;
            }
            last = Some(up);
        }
        if last.is_some() {
            out.push('}');
        }
        out
    }
}
