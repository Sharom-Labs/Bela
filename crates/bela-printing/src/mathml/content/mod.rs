//! `MathMLContentPrinter`: Content MathML (`<apply><plus/>...</apply>`).
//!
//! - [`arith`]: numbers, symbols, sums, products and powers.
//! - [`structure`]: calculus, sets, logic, matrices, `Piecewise`,
//!   `Lambda`, and the generic `_print_Function`, `_print_Basic` and
//!   `_print_AssocOp`.

mod arith;
mod structure;

pub(super) use arith::{coeff_mul, fraction, join, order_factors};
pub(super) use structure::matrix_entries;

use crate::expr::Expr;

use super::{MathmlPrinter, Root, Xml};

impl MathmlPrinter<'_> {
    /// The content printer's `_print_<method>(e)`.
    pub(super) fn content_method(&mut self, e: &Expr, method: &str, root: &Root) -> Xml {
        match method {
            "Mul" => self.c_mul(e),
            "Add" => self.c_add(e, root.order),
            "Piecewise" => self.c_piecewise(e),
            "MatrixBase" => self.c_matrix(e),
            "Rational" => self.c_rational(e),
            "Limit" => self.c_limit(e),
            "ImaginaryUnit" => Xml::el("imaginaryi"),
            "EulerGamma" => Xml::el("eulergamma"),
            "GoldenRatio" => Xml::leaf("cn", "\u{3c6}"),
            "Exp1" => Xml::el("exponentiale"),
            "Pi" => Xml::el("pi"),
            "Infinity" => Xml::el("infinity"),
            "NaN" => Xml::el("notanumber"),
            "EmptySet" => Xml::el("emptyset"),
            "BooleanTrue" => Xml::el("true"),
            "BooleanFalse" => Xml::el("false"),
            "NegativeInfinity" => Xml::el("apply")
                .with(Xml::el("minus"))
                .with(Xml::el("infinity")),
            "Integral" | "Sum" => self.c_integral(e),
            "Symbol" | "MatrixSymbol" | "RandomSymbol" => self.c_symbol(e),
            "Pow" => self.c_pow(e),
            "Number" => {
                let tag = self.tag(e);
                Xml::leaf(&tag, &crate::display::to_str(e))
            }
            "Float" => self.c_float(e),
            "Derivative" => self.c_derivative(e),
            "Function" => self.c_apply(e, &crate::order::sympy_args(e)),
            "AssocOp" | "Implies" | "Not" | "Xor" => self.c_apply(e, &crate::order::sympy_args(e)),
            "Relational" => {
                let a = e.args();
                self.c_apply(e, &a[..2])
            }
            "FiniteSet" => self.c_container("set", e.args()),
            "Complement" => self.c_operator("setdiff", e.args()),
            "ProductSet" => self.c_operator("cartesianproduct", e.args()),
            "Lambda" => self.c_lambda(e),
            _ => self.c_basic(e),
        }
    }

    /// `<apply><tag/>args</apply>`, the tag `mathml_tag(e)`.
    fn c_apply(&mut self, e: &Expr, args: &[Expr]) -> Xml {
        let tag = self.tag(e);
        self.c_operator(&tag, args)
    }

    /// `<apply><op/>args</apply>`.
    fn c_operator(&mut self, op: &str, args: &[Expr]) -> Xml {
        let mut x = Xml::el("apply").with(Xml::el(op));
        for a in args {
            let p = self.print(a);
            x.push(p);
        }
        x
    }

    /// `<tag>items</tag>`.
    fn c_container(&mut self, tag: &str, items: &[Expr]) -> Xml {
        let mut x = Xml::el(tag);
        for a in items {
            let p = self.print(a);
            x.push(p);
        }
        x
    }

    /// `_print_Basic`: `<tag>args</tag>`.
    fn c_basic(&mut self, e: &Expr) -> Xml {
        let tag = self.tag(e);
        self.c_container(&tag, &crate::order::sympy_args(e))
    }
}
