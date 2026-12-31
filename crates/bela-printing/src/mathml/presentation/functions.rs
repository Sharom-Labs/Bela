//! Functions: `_print_Function` and `_print_Basic`, and the functions with
//! forms of their own (factorials, binomials, `Abs`, `re`, `floor`,
//! `exp`, `Min`, the number functions, elliptic integrals, orthogonal
//! polynomials, `Lambda`, ...).

use crate::display::precedence::FUNC;
use crate::expr::Expr;
use crate::order::{sort_key, sympy_args};

use super::super::{MathmlPrinter, Xml};
use super::{bracketed, mi, mo, mrow, parens};

/// The letter of a number function (`_print_number_function`).
fn number_letter(method: &str) -> Option<&'static str> {
    Some(match method {
        "bernoulli" | "bell" => "B",
        "catalan" => "C",
        "euler" => "E",
        "fibonacci" => "F",
        "lucas" => "L",
        "stieltjes" => "&#x03B3;",
        "tribonacci" => "T",
        _ => return None,
    })
}

/// The letter of an orthogonal polynomial and whether it has a
/// superscript (`_print_jacobi`, `_print_legendre`, ...): the indices
/// before the superscript's, and those of the superscript.
fn polynomial(method: &str) -> Option<(&'static str, usize)> {
    Some(match method {
        "jacobi" => ("P", 2),
        "gegenbauer" => ("C", 1),
        "assoc_legendre" => ("P", 1),
        "assoc_laguerre" => ("L", 1),
        "chebyshevt" => ("T", 0),
        "chebyshevu" => ("U", 0),
        "legendre" => ("P", 0),
        "laguerre" => ("L", 0),
        "hermite" => ("H", 0),
        _ => return None,
    })
}

impl MathmlPrinter<'_> {
    /// The function methods, and `_print_Basic` for any other.
    pub(super) fn p_functions(&mut self, e: &Expr, method: &str) -> Xml {
        let a = sympy_args(e);
        if let Some(name) = number_letter(method) {
            let sub = self.print(&a[0]);
            let sub = Xml::el("msub").with(mi(name)).with(sub);
            if a.len() == 1 {
                return sub;
            }
            let rest = self.paren_comma(&a[1..]);
            return mrow([sub, rest]);
        }
        if let Some((letter, k)) = polynomial(method) {
            let n = self.print(&a[0]);
            let head = if k == 0 {
                Xml::el("msub").with(mo(letter)).with(n)
            } else {
                let sup = self.paren_comma(&a[1..1 + k]);
                Xml::el("msubsup").with(mo(letter)).with(n).with(sup)
            };
            let rest = self.paren_comma(&a[1 + k..]);
            return mrow([head, rest]);
        }
        match method {
            "Function" => {
                let tag = self.tag(e);
                let name = if tag == "log" && self.s.ln_notation {
                    "ln".to_string()
                } else {
                    tag
                };
                let args = self.paren_comma(&a);
                mrow([mi(&name), args])
            }
            "Tuple" => self.paren_comma(&a),
            "AssocOp" => {
                let tag = self.tag(e);
                let mut row = mrow([mi(&tag)]);
                for x in &a {
                    let p = self.print(x);
                    row.push(p);
                }
                row
            }
            "conjugate" => {
                let p = self.print(&a[0]);
                Xml::el("menclose").attr("notation", "top").with(p)
            }
            "factorial" => self.operator_after("!", &a[0]),
            "factorial2" => self.operator_after("!!", &a[0]),
            "binomial" => {
                let (n, k) = (self.print(&a[0]), self.print(&a[1]));
                let frac = Xml::el("mfrac").attr("linethickness", "0").with(n).with(k);
                parens(frac)
            }
            "Abs" | "Determinant" => {
                let p = self.print(&a[0]);
                bracketed("|", p, "|")
            }
            "re" => self.re_im("\u{211c}", &a[0]),
            "im" => self.re_im("\u{2111}", &a[0]),
            "floor" => {
                let p = self.print(&a[0]);
                bracketed("\u{230a}", p, "\u{230b}")
            }
            "ceiling" => {
                let p = self.print(&a[0]);
                bracketed("\u{2308}", p, "\u{2309}")
            }
            "exp" => {
                let p = self.print(&a[0]);
                Xml::el("msup").with(mi("&ExponentialE;")).with(p)
            }
            "Min" | "Max" => {
                let mut args = a.clone();
                crate::order::sort_by_key(&mut args, sort_key);
                let name = crate::order::class_name(e).to_lowercase();
                let inner = self.paren_comma(&args);
                mrow([mo(&name), inner])
            }
            "polylog" => {
                let s = self.print(&a[0]);
                let sub = Xml::el("msub").with(mi("Li")).with(s);
                let z = self.print(&a[1]);
                mrow([sub, parens(z)])
            }
            "elliptic_f" | "elliptic_e" => {
                let name = if method == "elliptic_f" {
                    "&#x1d5a5;"
                } else {
                    "&#x1d5a4;"
                };
                let args = self.paren_separated(&a, "|");
                mrow([mi(name), args])
            }
            "elliptic_pi" => {
                let mut y = Xml::el("mrow").with(mo("("));
                let n = self.print(&a[0]);
                y.push(n);
                if a.len() == 2 {
                    y.push(mo("|"));
                } else {
                    y.push(mo(";"));
                }
                let m = self.print(&a[1]);
                y.push(m);
                if a.len() == 3 {
                    y.push(mo("|"));
                    let z = self.print(&a[2]);
                    y.push(z);
                }
                y.push(mo(")"));
                mrow([mi("&#x1d6f1;"), y])
            }
            "Ei" => {
                let args = self.paren_comma(&a);
                mrow([mi("Ei"), args])
            }
            "expint" => {
                let nu = self.print(&a[0]);
                let sub = Xml::el("msub").with(mo("E")).with(nu);
                let rest = self.paren_comma(&a[1..]);
                mrow([sub, rest])
            }
            "Lambda" => self.p_lambda(e),
            "Dagger" => {
                let p = self.print(&a[0]);
                Xml::el("msup").with(p).with(Xml::text("&#x2020;"))
            }
            "HilbertSpace" => mi("&#x210B;"),
            "ComplexSpace" => {
                let p = self.print(&a[0]);
                Xml::el("msup").with(Xml::text("&#x1D49E;")).with(p)
            }
            "FockSpace" => mi("&#x2131;"),
            _ => self.p_basic(e),
        }
    }

    /// `_print_Basic`: the class name in lower case, then the arguments.
    pub(super) fn p_basic(&mut self, e: &Expr) -> Xml {
        let tag = self.tag(e);
        let args = self.paren_comma(&sympy_args(e));
        mrow([mi(&tag), args])
    }

    /// `_print_operator_after(op, expr)`.
    fn operator_after(&mut self, op: &str, x: &Expr) -> Xml {
        let p = self.parenthesize(x, FUNC, false);
        mrow([p, mo(op)])
    }

    /// `_print_re_im(c, expr)`.
    fn re_im(&mut self, c: &str, x: &Expr) -> Xml {
        let p = self.print(x);
        mrow([mi(c), parens(p)])
    }

    /// `_print_Lambda`: `(x ↦ expr)`.
    fn p_lambda(&mut self, e: &Expr) -> Xml {
        let c = e.context();
        let Ok((sig, body)) = c.lambda_parts(e) else {
            return self.p_basic(e);
        };
        let vars = sig.args();
        let symbols = if vars.len() == 1 {
            self.print(&vars[0])
        } else {
            self.print(&sig)
        };
        let b = self.print(&body);
        mrow([mo("("), symbols, mo("&#x21A6;"), b, mo(")")])
    }
}
