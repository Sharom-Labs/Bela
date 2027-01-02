//! The structural classes: tuples, derivatives, `Subs`, limits, sums and
//! products, `Order` and accumulation bounds; and the dispatch over
//! [`Compound`] kinds to the relational, logic and set printers.
use bela_sets::prelude::OrdinalsContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::display::precedence::MUL;
use crate::expr::{Compound, Expr, Node, Special};

use super::kinds::is_assoc_op;
use super::{LatexPrinter, add_parens_lspace};
use crate::conventions::requires_partial;

impl LatexPrinter<'_> {
    /// `_print_tuple`: `\left( a, \  b\right)`.
    pub(super) fn print_tuple_items(&mut self, items: &[Expr]) -> String {
        let sep = self.list_sep();
        let parts: Vec<String> = items.iter().map(|x| self.print(x)).collect();
        if parts.len() == 1 {
            return add_parens_lspace(&format!("{}{sep}", parts[0]));
        }
        add_parens_lspace(&parts.join(&format!("{sep} \\  ")))
    }

    /// A [`Node::Compound`] node.
    pub fn print_compound(
        &mut self,
        e: &Expr,
        k: Compound,
        a: &[Expr],
        _exp: Option<&str>,
    ) -> String {
        // An extension class's private storage slots are not printed.
        let a = if matches!(k, Compound::Ext(h) if h.public_args().is_some()) {
            e.args()
        } else {
            a
        };
        if let Some(c) = bela_matrices::MatClass::of(k) {
            return self.print_matrix(e, c, a);
        }
        if k.is_relational() {
            return self.print_relational(k, a);
        }
        if let Some(s) = self.print_logic(k, a) {
            return s;
        }
        if k.is_set()
            && let Some(s) = self.print_set(e, k, a)
        {
            return s;
        }
        if k.is_vector()
            && let Some(s) = self.print_vector(e, k, a)
        {
            return s;
        }
        match k {
            Compound::Lambda => {
                let sig = a[0].args().to_vec();
                let symbols = if sig.len() == 1 {
                    self.print(&sig[0])
                } else {
                    self.print_tuple_items(&sig)
                };
                format!("\\left( {symbols} \\mapsto {} \\right)", self.print(&a[1]))
            }
            Compound::IdentityFunction => r"\left( x \mapsto x \right)".into(),
            Compound::Tuple | Compound::TupleArg | Compound::ExprCondPair => {
                self.print_tuple_items(a)
            }
            Compound::Contains => format!("{} \\in {}", self.print(&a[0]), self.print(&a[1])),
            // `_print_UnevaluatedExpr`
            Compound::UnevaluatedExpr => self.print(&a[0]),
            // `SetExpr._latex`
            Compound::SetExpr => format!("SetExpr\\left({}\\right)", self.print(&a[0])),
            // `_print_Ordinal`, `_print_OrdinalOmega` and `_print_OmegaPower`
            Compound::Ordinal => {
                let parts: Vec<String> = a.iter().map(|t| self.print(t)).collect();
                parts.join(" + ")
            }
            Compound::OrdinalZero => "0".into(),
            Compound::OrdinalOmega => r"\omega".into(),
            Compound::OmegaPower => {
                let c = e.context();
                let (exp, mul) = (&a[0], &a[1]);
                if c.ordinal_compare("==", exp, &c.zero()).is_ok_and(|r| r.0) {
                    return super::super::to_str(mul);
                }
                let exp_one = c.ordinal_compare("==", exp, &c.one()).is_ok_and(|r| r.0);
                let w = if exp_one {
                    r"\omega".to_string()
                } else {
                    format!("\\omega^{{{}}}", self.print(exp))
                };
                if mul.is_one() {
                    w
                } else {
                    format!("{w} {}", super::super::to_str(mul))
                }
            }
            Compound::Derivative => self.print_derivative(e, a),
            Compound::Subs => {
                let expr = self.print(&a[0]);
                let pairs: Vec<String> = a[1]
                    .args()
                    .iter()
                    .zip(a[2].args())
                    .map(|(o, n)| format!("{}={}", self.print(o), self.print(n)))
                    .collect();
                format!(
                    "\\left. {expr} \\right|_{{\\substack{{ {} }}}}",
                    pairs.join("\\\\ ")
                )
            }
            Compound::Limit => {
                let (f, z, z0, dir) = (&a[0], &a[1], &a[2], &a[3]);
                let mut tex = format!("\\lim_{{{} \\to ", self.print(z));
                let two_sided = matches!(dir.node(), Node::Symbol(s) if s.name() == "+-");
                let infinite = matches!(
                    z0.node(),
                    Node::Special(Special::Infinity | Special::NegativeInfinity)
                );
                if two_sided || infinite {
                    tex += &format!("{}}}", self.print(z0));
                } else {
                    tex += &format!("{}^{}}}", self.print(z0), self.print(dir));
                }
                if is_assoc_op(f) {
                    format!("{tex}\\left({}\\right)", self.print(f))
                } else {
                    format!("{tex} {}", self.print(f))
                }
            }
            Compound::Sum | Compound::Product => {
                let op = if k == Compound::Sum {
                    r"\sum"
                } else {
                    r"\prod"
                };
                let mut tex = if a.len() == 2 {
                    let l: Vec<String> = a[1].args().iter().map(|x| self.print(x)).collect();
                    let get = |i: usize| l.get(i).cloned().unwrap_or_default();
                    format!("{op}_{{{}={}}}^{{{}}} ", get(0), get(1), get(2))
                } else {
                    let ineqs: Vec<String> = a[1..]
                        .iter()
                        .map(|l| {
                            let l = l.args();
                            let (lo, v, hi) =
                                (self.print(&l[1]), self.print(&l[0]), self.print(&l[2]));
                            format!("{lo} \\leq {v} \\leq {hi}")
                        })
                        .collect();
                    format!("{op}_{{\\substack{{{}}}}} ", ineqs.join("\\\\"))
                };
                let f = self.print(&a[0]);
                if matches!(a[0].node(), Node::Add(_)) {
                    tex += &format!("\\left({f}\\right)");
                } else {
                    tex += &f;
                }
                tex
            }
            Compound::Order => self.print_order(a),
            Compound::Integral | Compound::NonElementaryIntegral => self.print_integral(e, a),
            // `_print_Predicate` and `_print_AppliedPredicate`
            Compound::Predicate(p) => predicate(p.name()),
            Compound::UndefinedPredicate => predicate(&super::super::to_str(&a[0])),
            Compound::AppliedPredicate => {
                let args: Vec<String> = a[1..].iter().map(|x| self.print(x)).collect();
                format!("{}({})", self.print(&a[0]), args.join(", "))
            }
            // `_print_ComplexRootOf` and `_print_RootSum`
            Compound::CRootOf => format!(
                "\\operatorname{{CRootOf}} {{\\left({}, {}\\right)}}",
                self.print(&a[0]),
                self.print(&a[1])
            ),
            Compound::RootSum => {
                let mut parts = vec![self.print(&a[0])];
                if !matches!(a[1].node(), Node::Compound(Compound::IdentityFunction, _)) {
                    parts.push(self.print(&a[1]));
                }
                format!(
                    "\\operatorname{{RootSum}} {{\\left({}\\right)}}",
                    parts.join(", ")
                )
            }
            Compound::AccumBounds => format!(
                "\\left\\langle {}, {}\\right\\rangle",
                self.print(&a[0]),
                self.print(&a[1])
            ),
            _ if let Some(c) = bela_stats::class_of(e) => self.print_stats(e, c, a),
            // `String._latex` and `Type._latex` of `sympy.codegen.ast`.
            _ if bela_codegen::codegen_class(e).is_some_and(|c| c.is_string()) => format!(
                "\\texttt{{\"{}\"}}",
                super::symbols::latex_escape(bela_codegen::text(e).unwrap_or(""))
            ),
            _ if let Some(c) = bela_codegen::codegen_class(e)
                && c.is_type() =>
            {
                format!(
                    "\\text{{{}}}\\left(\\texttt{{{}}}\\right)",
                    super::symbols::latex_escape(c.name()),
                    super::symbols::latex_escape(bela_codegen::type_name(e).unwrap_or(""))
                )
            }
            // A Fortran literal is a `Float`.
            _ if bela_codegen::codegen_class(e).is_some_and(|c| c.is_literal()) => {
                self.print(&a[0])
            }
            _ => self.print_basic(e),
        }
    }

    /// `_print_Derivative`.
    fn print_derivative(&mut self, e: &Expr, a: &[Expr]) -> String {
        let c = e.context();
        let d = if requires_partial(&a[0]) {
            r"\partial".to_string()
        } else {
            self.s.diff_operator.clone()
        };
        let mut tex = String::new();
        let mut dim = c.zero();
        for vc in a[1..].iter().rev() {
            let (x, num) = (&vc.args()[0], &vc.args()[1]);
            dim = c.add_(vec![dim, num.clone()]);
            if num.is_one() {
                tex += &format!("{d} {}", self.print(x));
            } else {
                let xs = self.print(x);
                let xs = self.parenthesize_super(&xs);
                tex += &format!("{d} {xs}^{{{}}}", self.print(num));
            }
        }
        let tex = if dim.is_one() {
            format!("\\frac{{{d}}}{{{tex}}}")
        } else {
            format!("\\frac{{{d}^{{{}}}}}{{{tex}}}", self.print(&dim))
        };
        let neg = a.iter().any(|x| c.could_extract_minus_sign(x));
        format!("{tex} {}", self.parenthesize_with(&a[0], MUL, neg, true))
    }

    /// `_print_Integral`: `\int`, up to `\iiiint` for indefinite integrals,
    /// else one `\int` (with its limits) per variable.
    fn print_integral(&mut self, e: &Expr, a: &[Expr]) -> String {
        let d = self.s.diff_operator.clone();
        let limits = &a[1..];
        let mut tex = String::new();
        let mut symbols: Vec<String> = Vec::new();
        if limits.len() <= 4 && limits.iter().all(|l| l.args().len() == 1) {
            tex = format!("\\i{}nt", "i".repeat(limits.len() - 1));
            for l in limits {
                symbols.push(format!("\\, {d}{}", self.print(&l.args()[0])));
            }
        } else {
            let limits_kw = self.s.mode != super::Mode::Inline && !self.s.itex;
            for l in limits.iter().rev() {
                let lim = l.args();
                tex += "\\int";
                if lim.len() > 1 {
                    if limits_kw {
                        tex += "\\limits";
                    }
                    if lim.len() == 3 {
                        tex += &format!("_{{{}}}^{{{}}}", self.print(&lim[1]), self.print(&lim[2]));
                    }
                    if lim.len() == 2 {
                        tex += &format!("^{{{}}}", self.print(&lim[1]));
                    }
                }
                let s = format!("\\, {d}{}", self.print(&lim[0]));
                symbols.insert(0, s);
            }
        }
        let c = e.context();
        let neg = a.iter().any(|x| c.could_extract_minus_sign(x));
        let f = self.parenthesize_with(&a[0], MUL, neg, true);
        format!("{tex} {f}{}", symbols.concat())
    }

    /// `_print_Order`.
    fn print_order(&mut self, a: &[Expr]) -> String {
        let mut s = self.print(&a[0]);
        let vars: Vec<Expr> = a[1..].iter().map(|t| t.args()[0].clone()).collect();
        let point: Vec<Expr> = a[1..].iter().map(|t| t.args()[1].clone()).collect();
        if (!point.is_empty() && point.iter().any(|p| !p.is_zero())) || vars.len() > 1 {
            s += "; ";
            if vars.len() > 1 {
                s += &self.print_tuple_items(&vars);
            } else if let Some(v) = vars.first() {
                s += &self.print(v);
            }
            s += r"\rightarrow ";
            if point.len() > 1 {
                s += &self.print_tuple_items(&point);
            } else {
                s += &self.print(&point[0]);
            }
        }
        format!("O\\left({s}\\right)")
    }
}

/// `_print_Predicate`: `\operatorname{Q}_{\text{name}}`.
fn predicate(name: &str) -> String {
    format!(
        "\\operatorname{{Q}}_{{\\text{{{}}}}}",
        super::symbols::latex_escape(name)
    )
}
