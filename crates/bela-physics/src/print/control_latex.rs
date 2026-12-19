//! Source control-system LaTeX layout.
use crate::Expr;
use crate::control::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_printing::latex::LatexPrinter;
/// The control classes' `_latex` (`None`: the generic form).
pub(crate) fn print_control(
    printer: &mut LatexPrinter<'_>,
    e: &Expr,
    k: C,
    a: &[Expr],
) -> Option<String> {
    Some(match k {
        C::MIMOParallel => a
            .iter()
            .map(|v| printer.print(v))
            .collect::<Vec<_>>()
            .join(" + "),
        C::MIMOSeries => a
            .iter()
            .rev()
            .map(|v| {
                if matches!(
                    v.node(),
                    crate::Node::Compound(crate::control::head::MIMO_PARALLEL, _)
                ) {
                    printer.parenthesize(v, crate::display::precedence::precedence_traditional(e))
                } else {
                    printer.print(v)
                }
            })
            .collect::<Vec<_>>()
            .join("\\cdot"),
        C::MIMOFeedback => {
            let c = e.context();
            let series = c
                .control_new(C::MIMOSeries, vec![a[1].clone(), a[0].clone()])
                .unwrap();
            format!(
                "\\left(I_{{\\tau}} {} {}\\right)^{{-1}} \\cdot {}",
                if a[2] == c.int(-1) { "+" } else { "-" },
                printer.print(&series),
                printer.print(&a[0])
            )
        }
        C::TransferFunctionMatrix => {
            let mat = e.context().control_matrix_of(e).unwrap();
            format!("{}_\\tau", printer.print(&mat))
        }
        C::TransferFunction | C::PIDController => {
            format!(
                "\\frac{{{}}}{{{}}}",
                printer.print(&a[0]),
                printer.print(&a[1])
            )
        }
        C::Series => a
            .iter()
            .map(|v| printer.parenthesize(v, crate::display::precedence::precedence_traditional(e)))
            .collect::<Vec<_>>()
            .join(" "),
        C::Parallel => a
            .iter()
            .map(|v| printer.print(v))
            .collect::<Vec<_>>()
            .join(" + "),
        C::Feedback => {
            if e.context().control_var(e).is_err() {
                return None;
            }
            let (unit, term) = e.context().control_feedback_print_parts(a, true);
            format!(
                "\\frac{{{}}}{{{} {} {}}}",
                printer.print(&a[0]),
                printer.print(&unit),
                if a[2] == e.context().int(-1) {
                    "+"
                } else {
                    "-"
                },
                printer.print(&term)
            )
        }
        _ => return None,
    })
}
