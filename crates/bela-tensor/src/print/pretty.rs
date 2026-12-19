//! The `sympy.tensor.tensor` classes: `_print_TensorIndex`,
//! `_print_Tensor`, `_print_TensorElement`, `_print_TensMul`,
//! `_print_TensAdd` and `_print_PartialDerivative`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::text::traditional_args;
use crate::display::precedence::MUL as PREC_MUL;
use crate::display::precedence::precedence_traditional;
use crate::expr::Expr;
use crate::tens::{self, TensClass as T};

use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::stringpict::Part;
use bela_printing::pretty::stringpict::Pict;
use bela_printing::pretty::stringpict::binding::FUNC;
use bela_printing::pretty::stringpict::binding::MUL;
use bela_printing::pretty::stringpict::next;

pub(super) trait PrettyTens {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> Option<Pict>;
    fn traditional_factors(&mut self, args: &[Expr]) -> Vec<Pict>;
    fn tensor_indices(&mut self, name: &str, indices: &[Expr], map: &[(Expr, Expr)]) -> Pict;
    fn print_partial_derivative(&mut self, a: &[Expr]) -> Pict;
}

impl PrettyTens for PrettyPrinter<'_> {
    fn print_tens(&mut self, c: T, e: &Expr, a: &[Expr]) -> Option<Pict> {
        Some(match c {
            T::TensorIndex => {
                let sym = if tens::is_up(e) {
                    a[0].clone()
                } else {
                    e.context().neg(&a[0]).ok()?
                };
                self.print(&sym)
            }
            T::Tensor => {
                let name = tens::name(tens::component(e));
                self.tensor_indices(&name, tens::tensor_indices(e), &[])
            }
            T::TensorElement => {
                let inner = &a[0];
                let name = tens::name(&inner.args()[0]);
                let indices = tens::expr::get_indices(inner).ok()?;
                let map = tens::element::index_map(e);
                self.tensor_indices(&name, &indices, &map)
            }
            T::TensMul => {
                let (sign, args) = traditional_args(e, a);
                let ps = self.traditional_factors(&args);
                let (first, rest) = ps.split_first()?;
                let p = first.mul(rest);
                if sign.is_empty() {
                    p
                } else {
                    Pict::laid_atom(p.left1(sign))
                }
            }
            T::TensAdd => {
                let ps = self.traditional_factors(a);
                let (first, rest) = ps.split_first()?;
                first.add(rest)
            }
            T::PartialDerivative => self.print_partial_derivative(a),
            _ => return None,
        })
    }

    /// The arguments printed, parenthesized below `PRECEDENCE["Mul"]`.
    fn traditional_factors(&mut self, args: &[Expr]) -> Vec<Pict> {
        args.iter()
            .map(|x| {
                let p = self.print(x);
                if precedence_traditional(x) < PREC_MUL {
                    Pict::laid_atom(p.parens())
                } else {
                    p
                }
            })
            .collect()
    }

    /// `_printer_tensor_indices(name, indices, index_map)`.
    fn tensor_indices(&mut self, name: &str, indices: &[Expr], map: &[(Expr, Expr)]) -> Pict {
        let mut center = Pict::new(name, 0);
        let blank = " ".repeat(center.width().max(0) as usize);
        let mut top = Pict::new(&blank, 0);
        let mut bot = Pict::new(&blank, 0);
        let mut last: Option<bool> = None;
        let mut prev_map = false;
        for index in indices {
            let up = tens::is_up(index);
            let mut ind = self.print(&index.args()[0]);
            let mapped = map.iter().find(|(k, _)| k == index).map(|(_, v)| v.clone());
            if (mapped.is_some() || prev_map) && last == Some(up) {
                if up {
                    top = Pict::laid_atom(next(&[Part::Pict(&top), Part::Str(",")]));
                } else {
                    bot = Pict::laid_atom(next(&[Part::Pict(&bot), Part::Str(",")]));
                }
            }
            if let Some(v) = mapped {
                ind = Pict::laid_atom(next(&[Part::Pict(&ind), Part::Str("=")]));
                let pv = self.print(&v);
                ind = Pict::laid_atom(next(&[Part::Pict(&ind), Part::Pict(&pv)]));
                prev_map = true;
            } else {
                prev_map = false;
            }
            let pad = " ".repeat(ind.width().max(0) as usize);
            if up {
                top = Pict::laid(top.right1(&ind));
                center = Pict::laid(center.right1(&pad));
                bot = Pict::laid(bot.right1(&pad));
            } else {
                bot = Pict::laid(bot.right1(&ind));
                center = Pict::laid(center.right1(&pad));
                top = Pict::laid(top.right1(&pad));
            }
            last = Some(up);
        }
        let p = Pict::laid_atom(center.above1(&top));
        Pict::laid_atom(p.below1(&bot))
    }

    /// `_print_PartialDerivative`.
    fn print_partial_derivative(&mut self, a: &[Expr]) -> Pict {
        let d = if self.unicode() { "\u{2202}" } else { "d" };
        let vars = &a[1..];
        let mut x: Option<Pict> = None;
        for v in vars.iter().rev() {
            let s = self.print(v);
            let ds = Pict::laid_atom(s.left1(d));
            x = Some(match x {
                None => ds,
                Some(p) => {
                    let p = Pict::laid_atom(p.right1(" "));
                    Pict::laid_atom(p.right1(&ds))
                }
            });
        }
        let f = Pict::laid_form(self.print(&a[0]).parens(), FUNC);
        let mut p = Pict::atom(d);
        if vars.len() > 1 {
            let n = a[0].context().integer(vars.len() as i64);
            p = p.pow(&self.print(&n));
        }
        let x = x.unwrap_or_else(|| Pict::atom(""));
        let mut p = Pict::laid_atom(p.below(&[Part::Line, Part::Pict(&x)]));
        p.baseline += 1;
        let mut p = Pict::laid_atom(next(&[Part::Pict(&p), Part::Pict(&f)]));
        p.binding = Some(MUL);
        p
    }
}
