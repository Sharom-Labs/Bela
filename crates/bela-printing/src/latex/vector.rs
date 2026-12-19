//! The classes of `sympy.vector`: base scalars, vectors and dyadics with
//! their sums, products and zeros (`_print_BasisDependent`), and the
//! unevaluated products and differential operators, and a coordinate
//! system's rotation matrix. The other vector classes (systems, points,
//! orienters, ...) print as `_print_Basic`.
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::display::precedence::MUL;
use crate::expr::{Compound, Expr};
use crate::vector_class::{is_vector, is_zero_of};
use bela_vector::print::latex_form;

use super::LatexPrinter;

impl LatexPrinter<'_> {
    /// A vector node, or None for `_print_Basic`.
    pub(super) fn print_vector(&mut self, e: &Expr, k: Compound, a: &[Expr]) -> Option<String> {
        Some(match k {
            Compound::BaseScalar => latex_form(e)?,
            Compound::BaseVector
            | Compound::VectorAdd
            | Compound::VectorMul
            | Compound::VectorZero
            | Compound::BaseDyadic
            | Compound::DyadicAdd
            | Compound::DyadicMul
            | Compound::DyadicZero => self.print_basis_dependent(e)?,
            Compound::Cross => self.binary_vector(a, r" \times "),
            Compound::Dot => self.binary_vector(a, r" \cdot "),
            Compound::Curl => self.unary_vector(a, r"\nabla\times "),
            Compound::Divergence => self.unary_vector(a, r"\nabla\cdot "),
            Compound::Gradient => self.unary_vector(a, r"\nabla "),
            Compound::Laplacian => self.unary_vector(a, r"\Delta "),
            _ => return None,
        })
    }

    fn binary_vector(&mut self, a: &[Expr], op: &str) -> String {
        format!(
            "{}{op}{}",
            self.parenthesize(&a[0], MUL),
            self.parenthesize(&a[1], MUL)
        )
    }

    fn unary_vector(&mut self, a: &[Expr], op: &str) -> String {
        format!("{op}{}", self.parenthesize(&a[0], MUL))
    }

    /// `_print_BasisDependent`: the components (by coordinate system for a
    /// vector, each system's sorted by the `str` of its base), with
    /// `\left(c\right)` before the base unless the coefficient is 1 or -1.
    fn print_basis_dependent(&mut self, e: &Expr) -> Option<String> {
        if is_zero_of(e) {
            return latex_form(e);
        }
        let c = e.context();
        let parts = if is_vector(e) {
            c.separate(e).ok()?
        } else {
            vec![(c.zero(), e.clone())]
        };
        let mut out = String::new();
        for (_, part) in parts {
            let mut comps = c.components(&part).ok()?;
            comps.sort_by_cached_key(|(k, _)| k.to_string());
            for (k, v) in comps {
                let form = latex_form(&k)?;
                let n = v.as_number();
                if n.is_some_and(|n| n.is_one()) {
                    out += &format!(" + {form}");
                } else if n.is_some_and(|n| n.is_minus_one()) {
                    out += &format!(" - {form}");
                } else {
                    out += &format!(" + \\left({}\\right){form}", self.print(&v));
                }
            }
        }
        Some(if out.as_bytes().get(1) != Some(&b'-') {
            out[3..].to_string()
        } else {
            out[1..].to_string()
        })
    }
}
