//! The printer methods of the physics classes (`bela_printing::ext`).
#[allow(unused_imports)]
use crate::prelude::*;

mod control_latex;
mod control_pretty;

use super::control::ControlClass;
use super::secondquant::SqClass;
use super::units::UnitClass;
use crate::display::ReprPrinter;
use crate::display::StrPrinter;
use crate::display::to_str;
use crate::{Compound, Expr, Node};
use bela_printing::ext::PrintRules;
use bela_printing::ext::register_family;
use bela_printing::ext::register_opaque;
use bela_printing::latex::LatexPrinter;
use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::stringpict::Pict;

struct Units;
struct Control;
struct SecondQuant;
struct Quantum;

fn stored(e: &Expr) -> &[Expr] {
    match e.node() {
        Node::Compound(_, a) => a,
        _ => &[],
    }
}

fn head(e: &Expr) -> Compound {
    match e.node() {
        Node::Compound(k, _) => *k,
        _ => unreachable!("a compound node"),
    }
}

impl PrintRules for Units {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let a = stored(e);
        Some(match UnitClass::of_expr(e)? {
            UnitClass::Dimension => {
                let visible = if matches!(a[1].node(), Node::Symbol(_)) {
                    a
                } else {
                    &a[..1]
                };
                format!("Dimension({})", p.print_args(visible))
            }
            UnitClass::Quantity | UnitClass::PhysicalConstant => {
                p.print(&a[usize::from(p.settings().abbrev)])
            }
            _ => p.print_compound(head(e), e.args()),
        })
    }

    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        Some(match UnitClass::of_expr(e)? {
            UnitClass::Quantity | UnitClass::PhysicalConstant => to_str(&stored(e)[0]),
            c => format!("{}({})", c.name(), p.reprs(e.args())),
        })
    }

    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        let a = stored(e);
        Some(match UnitClass::of_expr(e)? {
            UnitClass::Prefix => {
                if let Node::Symbol(s) = a[4].node() {
                    s.name().to_owned()
                } else {
                    format!("\\text{{{}}}", to_str(&a[1]))
                }
            }
            UnitClass::Quantity | UnitClass::PhysicalConstant => {
                if let Node::Symbol(s) = a[2].node()
                    && !s.name().is_empty()
                {
                    s.name().to_owned()
                } else {
                    format!("\\text{{{}}}", to_str(&a[1]))
                }
            }
            _ => p.print_compound(e, head(e), e.args(), None),
        })
    }

    fn pretty(&self, _p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        let a = stored(e);
        Some(match UnitClass::of_expr(e)? {
            UnitClass::Prefix => Pict::atom(&to_str(&e.args()[1])),
            UnitClass::Quantity | UnitClass::PhysicalConstant if matches!(a[0].node(), Node::Symbol(s) if s.name() == "degree") => {
                Pict::atom("°")
            }
            _ => Pict::atom(&to_str(e)),
        })
    }
}

impl PrintRules for Control {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let a = stored(e);
        Some(match ControlClass::of_expr(e)? {
            ControlClass::PIDController => {
                let args = [
                    a[3].clone(),
                    a[4].clone(),
                    a[5].clone(),
                    a[6].clone(),
                    a[2].clone(),
                ];
                format!("PIDController({})", p.stringify(&args, ", ", 0))
            }
            c => format!(
                "{}({})",
                c.name(),
                p.stringify(
                    if c == ControlClass::TransferFunctionMatrix {
                        &a[..1]
                    } else if c == ControlClass::StateSpace {
                        &a[..4]
                    } else {
                        a
                    },
                    ", ",
                    0
                )
            ),
        })
    }

    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        let c = ControlClass::of_expr(e)?;
        Some(format!("{}({})", c.name(), p.reprs(e.args())))
    }

    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        control_latex::print_control(p, e, ControlClass::of_expr(e)?, stored(e))
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        control_pretty::print_control(p, e, ControlClass::of_expr(e)?, stored(e))
    }
}

impl PrintRules for SecondQuant {
    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        e.context()
            .sq_latex(e, &mut |x: &Expr| p.print(x))
            .ok()
            .flatten()
    }

    /// SymPy's pretty printer has no method for these classes, which are
    /// plain `Expr`s (except `Commutator`, a `Function`): its
    /// `emptyPrinter` draws `str(expr)`, with the classes' own `__str__`
    /// (`f+(i)`, `:...:`).
    fn pretty(&self, _p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        if SqClass::of_expr(e)? == SqClass::Commutator {
            return None;
        }
        let text = match e.context().sq_text(e, false) {
            Ok(Some(t)) => t,
            _ => to_str(e),
        };
        Some(Pict::atom(&text))
    }
}

impl PrintRules for Quantum {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        super::quantum::print::text(e, false, &mut |x| p.print(x))
    }

    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        super::quantum::print::text(e, true, &mut |x| p.repr(x))
    }

    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        super::quantum::print::latex(e, &mut |x| p.print(x))
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        super::quantum::info(e)?;
        let unicode = p.unicode();
        Some(
            super::quantum::print::pretty(e, unicode, &mut |x| p.print(x))
                .unwrap_or_else(|| Pict::atom(&to_str(e))),
        )
    }
}

/// Register the physics printer rules.
pub(super) fn install() {
    use crate::ext::families;
    register_family(families::UNITS, &Units);
    register_family(families::CONTROL, &Control);
    register_family(families::SECOND_QUANT, &SecondQuant);
    register_opaque(&Quantum);
}
