//! LaTeX of the `sympy.stats` classes: `_print_RandomSymbol` (the
//! symbol), `_print_RandomDomain`, and the symbolic probability
//! expressions.

use super::LatexPrinter;
use crate::expr::{Expr, Node};
use bela_stats::{DomainForm, StatsClass, domain_form};

impl LatexPrinter<'_> {
    pub(super) fn print_stats(&mut self, e: &Expr, c: StatsClass, a: &[Expr]) -> String {
        if c.is_random_symbol() {
            return self.print(&a[0]);
        }
        if c.is_domain() {
            return match domain_form(e) {
                DomainForm::Boolean(b) => format!("\\text{{Domain: }}{}", self.print(&b)),
                DomainForm::Set(syms, set) => format!(
                    "\\text{{Domain: }}{} \\in {}",
                    self.print(&syms),
                    self.print(&set)
                ),
                DomainForm::Symbols(syms) => format!("\\text{{Domain on }}{}", self.print(&syms)),
            };
        }
        match c {
            StatsClass::Expectation => {
                format!("\\operatorname{{E}}\\left[{}\\right]", self.print(&a[0]))
            }
            StatsClass::Variance => {
                format!("\\operatorname{{Var}}\\left({}\\right)", self.print(&a[0]))
            }
            StatsClass::Covariance => {
                let parts: Vec<String> = a.iter().map(|x| self.print(x)).collect();
                format!("\\operatorname{{Cov}}\\left({}\\right)", parts.join(", "))
            }
            StatsClass::Probability => {
                format!("\\operatorname{{P}}\\left({}\\right)", self.print(&a[0]))
            }
            _ => {
                let _ = matches!(e.node(), Node::Compound(..));
                self.print_basic(e)
            }
        }
    }
}
