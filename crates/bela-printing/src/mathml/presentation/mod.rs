//! `MathMLPresentationPrinter`: Presentation MathML (`<mrow><mi>x</mi>
//! <mo>+</mo>...</mrow>`).
//!
//! - [`arith`]: numbers, the constants, symbols, sums, products, powers.
//! - [`calculus`]: limits, integrals, sums, derivatives.
//! - [`functions`]: functions, with their per-function forms.
//! - [`sets`]: the number sets, intervals, ranges and set operations.
//! - [`logic`]: relationals and logic.
//! - [`matrices`]: matrices, matrix expressions and indexed objects.
//! - [`vector`]: the classes of `sympy.vector`.

mod arith;
mod calculus;
mod functions;
mod logic;
mod matrices;
mod sets;
mod vector;

use crate::display::precedence::precedence_traditional;
use crate::expr::Expr;

use super::{MathmlPrinter, Root, Xml};

/// `<mo>s</mo>`.
pub(super) fn mo(s: &str) -> Xml {
    Xml::leaf("mo", s)
}

/// `<mi>s</mi>`.
pub(super) fn mi(s: &str) -> Xml {
    Xml::leaf("mi", s)
}

/// `<mrow>` of the nodes.
pub(super) fn mrow(items: impl IntoIterator<Item = Xml>) -> Xml {
    let mut x = Xml::el("mrow");
    for i in items {
        x.push(i);
    }
    x
}

/// `x` between `left` and `right`, in an `mrow`.
pub(super) fn bracketed(left: &str, x: Xml, right: &str) -> Xml {
    mrow([mo(left), x, mo(right)])
}

/// `x` in parentheses.
pub(super) fn parens(x: Xml) -> Xml {
    bracketed("(", x, ")")
}

impl MathmlPrinter<'_> {
    /// The presentation printer's `_print_<method>(e)`.
    pub(super) fn presentation_method(&mut self, e: &Expr, method: &str, root: &Root) -> Xml {
        if let Some(x) = self.p_arith(e, method, root) {
            return x;
        }
        if let Some(x) = self.p_calculus(e, method) {
            return x;
        }
        if let Some(x) = self.p_sets(e, method) {
            return x;
        }
        if let Some(x) = self.p_logic(e, method) {
            return x;
        }
        if let Some(x) = self.p_matrices(e, method) {
            return x;
        }
        if let Some(x) = self.p_vector(e, method) {
            return x;
        }
        self.p_functions(e, method)
    }

    /// `parenthesize(item, level, strict)`.
    pub(super) fn parenthesize(&mut self, item: &Expr, level: u32, strict: bool) -> Xml {
        let prec = precedence_traditional(item);
        let x = self.print(item);
        if prec < level || (!strict && prec <= level) {
            parens(x)
        } else {
            x
        }
    }

    /// The items printed, separated by `sep`, in parentheses
    /// (`_paren_comma_separated` and `_paren_bar_separated`).
    pub(super) fn paren_separated(&mut self, items: &[Expr], sep: &str) -> Xml {
        let mut row = Xml::el("mrow").with(mo("("));
        for (i, a) in items.iter().enumerate() {
            if i > 0 {
                row.push(mo(sep));
            }
            let p = self.print(a);
            row.push(p);
        }
        row.with(mo(")"))
    }

    /// `_paren_comma_separated(*items)` (also `_print(tuple(items))`).
    pub(super) fn paren_comma(&mut self, items: &[Expr]) -> Xml {
        self.paren_separated(items, ",")
    }
}
