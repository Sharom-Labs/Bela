//! The `sympy.tensor.tensor` classes: `_print_TensorIndex`,
//! `_print_TensorHead`, `_print_Tensor`, `_print_TensMul` and
//! `_print_TensAdd` (each class's own `_print`), else `_print_Basic`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::display::StrPrinter;
use crate::display::precedence::ADD;
use crate::display::precedence::MUL;
use crate::expr::Expr;
use crate::tens::{self, TensClass as T};

pub(super) trait StrTens {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> String;
}

impl StrTens for StrPrinter<'_> {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> String {
        match c {
            // `TensorIndex._print`.
            T::TensorIndex | T::WildTensorIndex => {
                let name = tens::name(e);
                if tens::is_up(e) {
                    name
                } else {
                    format!("-{name}")
                }
            }
            // `TensorHead._print`: the index types by their `__str__`.
            T::TensorHead | T::WildTensorHead => {
                let types: Vec<String> = tens::head_index_types(e).iter().map(tens::name).collect();
                format!("{}({})", tens::name(e), types.join(","))
            }
            // `Tensor._print`.
            T::Tensor | T::WildTensor => {
                let head = tens::component(e);
                let indices = tens::tensor_indices(e);
                if tens::head_index_types(head).is_empty() {
                    tens::name(head)
                } else {
                    let idx: Vec<String> = indices.iter().map(|i| self.print(i)).collect();
                    format!("{}({})", tens::name(head), idx.join(", "))
                }
            }
            // `_print_TensMul`: `_get_args_for_traditional_printer`.
            T::TensMul => {
                let (sign, args) = traditional_args(e, a);
                let parts: Vec<String> = args.iter().map(|x| self.parenthesize(x, MUL)).collect();
                format!("{sign}{}", parts.join("*"))
            }
            // `TensAdd._print`.
            T::TensAdd => {
                let parts: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                parts.join(" + ").replace("+ -", "- ")
            }
            _ => self.print_basic(c.name(), a),
        }
    }
}

/// `TensMul._get_args_for_traditional_printer`: the sign taken out of a
/// negative coefficient, and the factors without it.
pub(super) fn traditional_args(e: &Expr, a: &[Expr]) -> (&'static str, Vec<Expr>) {
    let ctx = e.context();
    let mut args = a.to_vec();
    match tens::expr::coeff(e).ok() {
        Some(k) if ctx.could_extract_minus_sign(&k) && !args.is_empty() => {
            if args[0].as_number().is_some_and(|n| n.is_minus_one()) {
                args.remove(0);
            } else if let Ok(n) = ctx.neg(&args[0]) {
                args[0] = n;
            }
            ("-", args)
        }
        _ => ("", args),
    }
}

/// `precedence` of a tensor class: `PRECEDENCE_VALUES["TensAdd"]` and
/// `["TensMul"]`, else `PRECEDENCE["Atom"]`.
pub(super) fn tens_precedence(c: T) -> Option<u32> {
    match c {
        T::TensAdd => Some(ADD),
        T::TensMul => Some(MUL),
        _ => None,
    }
}
