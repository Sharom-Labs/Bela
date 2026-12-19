//! `LatexPrinter._print_Poly` and the domains it prints.
use bela_polytools::prelude::PolyApiRepresentationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use bela_polys::domain::Dom;

use super::LatexPrinter;
use crate::expr::{Compound, Expr, Node};
use bela_polytools::poly::basic::composite_parts;

impl LatexPrinter<'_> {
    /// `_print_Poly` of a `Poly` (or `PurePoly`) node.
    pub(super) fn print_poly(&mut self, e: &Expr, k: Compound) -> String {
        let ctx = e.context();
        let Ok(p) = ctx.poly_of_node(e) else {
            return format!("\\operatorname{{{}}}", k.name());
        };
        let gens = p.gens.clone();
        let mut terms: Vec<String> = Vec::new();
        for (monom, coeff) in ctx.poly_terms(&p) {
            let mut s_monom = String::new();
            for (i, &x) in monom.iter().enumerate() {
                if x == 1 {
                    s_monom += &self.print(&gens[i]);
                } else if x > 0 {
                    let g = ctx.pow_(&gens[i], &ctx.int(x as i64));
                    s_monom += &self.print(&g);
                }
            }
            let s_coeff = if matches!(coeff.node(), Node::Add(_)) {
                if s_monom.is_empty() {
                    self.print(&coeff)
                } else {
                    format!("\\left({}\\right)", self.print(&coeff))
                }
            } else {
                if !s_monom.is_empty() {
                    if coeff.is_one() {
                        terms.extend(["+".into(), s_monom]);
                        continue;
                    }
                    if coeff == ctx.int(-1) {
                        terms.extend(["-".into(), s_monom]);
                        continue;
                    }
                }
                self.print(&coeff)
            };
            let s_term = if s_monom.is_empty() {
                s_coeff
            } else {
                format!("{s_coeff} {s_monom}")
            };
            match s_term.strip_prefix('-') {
                Some(rest) => terms.extend(["-".into(), rest.to_string()]),
                None => terms.extend(["+".into(), s_term]),
            }
        }
        if matches!(terms.first().map(String::as_str), Some("-" | "+")) {
            let modifier = terms.remove(0);
            if modifier == "-" {
                terms[0] = format!("-{}", terms[0]);
            }
        }
        let mut args = vec![terms.join(" ")];
        for g in &gens {
            args.push(self.print(g));
        }
        args.push(format!("domain={}", self.print_domain(&p.dom)));
        format!(
            "\\operatorname{{{}}}{{\\left( {} \\right)}}",
            k.name(),
            args.join(", ")
        )
    }

    /// `_print_IntegerRing`, `_print_PolynomialRing`, ...; another domain
    /// prints as its `str`.
    fn print_domain(&mut self, dom: &Dom) -> String {
        if let Some((ground, symbols, frac)) = composite_parts(dom) {
            let ground = self.print_domain(ground);
            let symbols: Vec<String> = symbols.iter().map(|s| self.print(s)).collect();
            let (l, r) = if frac { ("(", ")") } else { ("[", "]") };
            return format!("{ground}\\left{l}{}\\right{r}", symbols.join(", "));
        }
        match dom {
            Dom::ZZ => "\\mathbb{Z}".into(),
            Dom::QQ => "\\mathbb{Q}".into(),
            Dom::RR(_) => "\\mathbb{R}".into(),
            Dom::CC(_) => "\\mathbb{C}".into(),
            Dom::FF(f) => format!("\\mathbb{{F}}_{{{}}}", f.p),
            _ => format!(
                "\\mathtt{{\\text{{{}}}}}",
                super::symbols::latex_escape(&dom.name())
            ),
        }
    }
}
