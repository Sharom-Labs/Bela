//! The classes of `sympy.vector`: base scalars and vectors, their sums
//! and products (`_print_BasisDependent`), the zero vector, and the
//! unevaluated products and differential operators.
#[allow(unused_imports)]
use bela_vector::prelude::*;

use crate::display::precedence::MUL;
use crate::expr::Expr;
use crate::vector_class::{index_of, is_vector, is_zero_of};
use crate::vector_class::{sys_name, sys_names};

use super::super::{MathmlPrinter, Xml};
use super::{mi, mo, mrow, parens};

/// `<mi mathvariant="bold">`.
fn bold(s: &str) -> Xml {
    mi(s).attr("mathvariant", "bold")
}

/// `_print_VectorZero`.
fn vector_zero() -> Xml {
    Xml::el("mover").with(bold("0")).with(mo("^"))
}

impl MathmlPrinter<'_> {
    /// The vector methods; None for another method.
    pub(super) fn p_vector(&mut self, e: &Expr, method: &str) -> Option<Xml> {
        let a = e.args();
        Some(match method {
            "BaseScalar" | "BaseVector" => {
                let sys = &a[1];
                let (vectors, variables) = sys_names(sys);
                let i = index_of(e);
                let sysname = bold(sys_name(sys));
                if method == "BaseScalar" {
                    Xml::el("msub").with(bold(variables[i])).with(sysname)
                } else {
                    let over = Xml::el("mover").with(bold(vectors[i])).with(mo("^"));
                    Xml::el("msub").with(over).with(sysname)
                }
            }
            "VectorZero" => vector_zero(),
            "BasisDependent" => self.basis_dependent(e)?,
            "Cross" => self.binary_vector(a, "&#xD7;"),
            "Dot" => self.binary_vector(a, "&#xB7;"),
            "Curl" => {
                let p = self.parenthesize(&a[0], MUL, false);
                mrow([mo("&#x2207;"), mo("&#xD7;"), p])
            }
            "Divergence" => {
                let p = self.parenthesize(&a[0], MUL, false);
                mrow([mo("&#x2207;"), mo("&#xB7;"), p])
            }
            "Gradient" => {
                let p = self.parenthesize(&a[0], MUL, false);
                mrow([mo("&#x2207;"), p])
            }
            "Laplacian" => {
                let p = self.parenthesize(&a[0], MUL, false);
                mrow([mo("&#x2206;"), p])
            }
            _ => return None,
        })
    }

    fn binary_vector(&mut self, a: &[Expr], op: &str) -> Xml {
        let l = self.parenthesize(&a[0], MUL, false);
        let r = self.parenthesize(&a[1], MUL, false);
        mrow([l, mo(op), r])
    }

    /// `_print_BasisDependent`: the components (by coordinate system for a
    /// vector, each system's sorted by the `str` of its base), with the
    /// coefficient in parentheses unless it is 1 or -1.
    fn basis_dependent(&mut self, e: &Expr) -> Option<Xml> {
        let c = e.context();
        if is_zero_of(e) {
            return Some(vector_zero());
        }
        let parts = if is_vector(e) {
            c.separate(e).ok()?
        } else {
            vec![(c.zero(), e.clone())]
        };
        let mut row = Xml::el("mrow");
        for (_, part) in parts {
            let mut comps = c.components(&part).ok()?;
            comps.sort_by_cached_key(|(k, _)| k.to_string());
            for (i, (k, v)) in comps.iter().enumerate() {
                let n = v.as_number().filter(|n| n.is_exact());
                if n.is_some_and(|n| n.is_one()) {
                    if i > 0 {
                        row.push(mo("+"));
                    }
                    let p = self.print(k);
                    row.push(p);
                } else if n.is_some_and(|n| n.is_minus_one()) {
                    row.push(mo("-"));
                    let p = self.print(k);
                    row.push(p);
                } else {
                    if i > 0 {
                        row.push(mo("+"));
                    }
                    let pv = self.print(v);
                    row.push(parens(pv));
                    row.push(mo("&InvisibleTimes;"));
                    let p = self.print(k);
                    row.push(p);
                }
            }
        }
        Some(row)
    }
}
