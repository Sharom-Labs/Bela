//! Printer rules of the tensor classes (`bela_printing::ext`): each
//! class's `_print_*` methods of the str, repr, LaTeX and pretty printers,
//! and their precedence.
#[allow(unused_imports)]
use crate::prelude::*;

mod latex;
mod pretty;
mod text;

use crate::Expr;
use crate::display::ReprPrinter;
use crate::display::StrPrinter;
use crate::display::precedence::ATOM;
use crate::display::precedence::FUNC;
use crate::ext::families;
use bela_printing::ext::PrintRules;
use bela_printing::ext::register_family;
use bela_printing::latex::LatexPrinter;
use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::stringpict::Pict;

use super::array_expr::ArrClass as A;
use super::tens::{self, T};
use latex::LatexTens;
use pretty::PrettyTens;
use text::StrTens;

fn arr_class(e: &Expr) -> Option<A> {
    super::array_expr::class(e)
}

struct ArrExprRules;

impl PrintRules for ArrExprRules {
    /// `_print_Sum` (`ArraySum` is a `Sum`), `_print_ArraySymbol`,
    /// `_print_ArrayElement`; the others print as `Basic`s.
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let a = e.args();
        Some(match arr_class(e)? {
            A::ArraySum => {
                let mut parts = vec![p.print(&a[0])];
                parts.extend(a[1..].iter().map(|l| p.print(l)));
                format!("Sum({})", parts.join(", "))
            }
            A::ArraySymbol => p.print(&a[0]),
            A::ArrayElement => {
                let name = p.parenthesize_strict(&a[0], FUNC);
                let idx: Vec<String> = a[1].args().iter().map(|i| p.print(i)).collect();
                format!("{name}[{}]", idx.join(", "))
            }
            _ => return None,
        })
    }

    /// `_print_TensorProduct` (as a class), `_print_ArraySymbol` and
    /// `_print_ArrayElement`.
    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        let a = e.args();
        Some(match arr_class(e)? {
            A::TensorProduct => p.print_class(e, "TensorProduct", None),
            A::ArraySymbol => p.print(&a[0]),
            A::ArrayElement => {
                let name = p.parenthesize_strict(&a[0], FUNC);
                let idx: Vec<String> = a[1].args().iter().map(|i| p.print(i)).collect();
                format!("{{{{{name}}}_{{{}}}}}", idx.join(", "))
            }
            _ => return None,
        })
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        (arr_class(e)? == A::TensorProduct).then(|| p.print_class(e, "TensorProduct"))
    }
}

struct TensRules;

impl PrintRules for TensRules {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        Some(p.print_tens(tens::class(e)?, e, e.args()))
    }

    /// `TensorHead(..., comm=None)` keeps Python's `None` (`sympify(None)`
    /// is None), held as the engine's `none_comm` marker.
    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        let a = e.args();
        if !matches!(tens::class(e)?, T::TensorHead | T::WildTensorHead)
            || a.len() <= 3
            || a[3] != tens::none_comm(&e.context())
        {
            return None;
        }
        let parts: Vec<String> = a
            .iter()
            .enumerate()
            .map(|(i, x)| if i == 3 { "None".into() } else { p.repr(x) })
            .collect();
        let crate::Node::Compound(k, _) = e.node() else {
            return None;
        };
        let name = crate::predicate::class_name(*k, a);
        Some(format!("{name}({})", parts.join(", ")))
    }

    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        Some(p.print_tens(tens::class(e)?, e, e.args()))
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        p.print_tens(tens::class(e)?, e, e.args())
    }

    fn precedence(&self, e: &Expr) -> Option<u32> {
        Some(text::tens_precedence(tens::class(e)?).unwrap_or(ATOM))
    }
}

/// Register the printer rules (from `tensor::install`).
pub(super) fn install() {
    register_family(families::ARR_EXPR, &ArrExprRules);
    register_family(families::TENS, &TensRules);
}
