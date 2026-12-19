//! Source control-system two-dimensional layout.
use crate::Expr;
use crate::control::ControlClass as C;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_printing::pretty::PrettyPrinter;
use bela_printing::pretty::stringpict::Pict;
use bela_printing::pretty::stringpict::next;
/// The control classes' `_pretty` (`None`: the generic form).
pub(crate) fn print_control(
    printer: &mut PrettyPrinter<'_>,
    e: &Expr,
    k: C,
    a: &[Expr],
) -> Option<Pict> {
    Some(match k {
        C::StateSpace => {
            let c = e.context();
            let block = bela_matrices::expressions::blockmatrix::new(
                &c,
                vec![
                    vec![a[0].clone(), a[1].clone()],
                    vec![a[2].clone(), a[3].clone()],
                ],
            )
            .unwrap();
            let blocks = bela_matrices::expressions::blockmatrix::blocks_expr(&block).unwrap();
            printer.print(&blocks)
        }
        C::MIMOSeries => {
            let mut terms = Vec::new();
            for arg in a.iter().rev() {
                let mut p = printer.print(arg);
                p.baseline = p.height() / 2;
                if matches!(
                    arg.node(),
                    crate::Node::Compound(crate::control::head::MIMO_PARALLEL, _)
                ) && a.len() > 1
                {
                    p = Pict::laid_atom(p.parens());
                }
                terms.push(p);
            }
            terms[0].mul(&terms[1..])
        }
        C::MIMOParallel => {
            let mut out = printer.print(&a[0]);
            for arg in &a[1..] {
                out = Pict::laid_atom(next(&[(&out).into()]));
                out.baseline = out.height() / 2;
                out = Pict::laid_atom(next(&[(&out).into(), " + ".into()]));
                if matches!(
                    arg.node(),
                    crate::Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, _)
                ) {
                    out.baseline = out.height() - 1;
                }
                let p = printer.print(arg);
                out = Pict::laid_atom(next(&[(&out).into(), (&p).into()]));
            }
            out
        }
        C::MIMOFeedback => {
            let c = e.context();
            let series = c
                .control_new(C::MIMOSeries, vec![a[1].clone(), a[0].clone()])
                .unwrap();
            let p = printer.print(&series);
            let mut f = Pict::laid_atom(next(&[(&p).into()]));
            f = Pict::laid_atom(next(&[
                if a[2] == c.int(-1) {
                    "I + ".into()
                } else {
                    "I - ".into()
                },
                (&f).into(),
            ]));
            f = Pict::laid_atom(f.parens());
            f.baseline = 0;
            f = Pict::laid_atom(f.right1("-1 "));
            f.baseline = f.height() / 2;
            f = f.mul(&[Pict::atom(" ")]);
            if matches!(
                a[0].node(),
                crate::Node::Compound(crate::control::head::TRANSFER_FUNCTION_MATRIX, _)
            ) {
                f.baseline = f.height() - 1;
            }
            let plant = printer.print(&a[0]);
            Pict::laid_atom(next(&[(&f).into(), (&plant).into()]))
        }
        C::TransferFunctionMatrix => {
            let mat = e.context().control_matrix_of(e).unwrap();
            let mut p = printer.print(&mat);
            p.baseline = p.height() - 1;
            Pict::laid_atom(
                p.right(&[if bela_printing::pretty::symbology::use_unicode() {
                    "τ"
                } else {
                    "{t}"
                }
                .into()]),
            )
        }
        C::TransferFunction | C::PIDController => {
            if a[0].is_one() {
                return Some(printer.print(&a[0]).div(&printer.print(&a[1])));
            }
            let c = e.context();
            let inv = c.pow_unevaluated(&a[1], &c.int(-1)).unwrap();
            let product = c.mul_unevaluated(vec![a[0].clone(), inv]).unwrap();
            printer.print_mul(&product)
        }
        C::Series => {
            let terms = a
                .iter()
                .map(|arg| {
                    let p = printer.print(arg);
                    Pict::laid_atom(p.parens())
                })
                .collect::<Vec<_>>();
            terms[0].mul(&terms[1..])
        }
        C::Parallel => {
            let mut out = printer.print(&a[0]);
            for arg in &a[1..] {
                out = Pict::laid_atom(next(&[(&out).into()]));
                out.baseline = out.height() / 2;
                out = Pict::laid_atom(next(&[(&out).into(), " + ".into()]));
                let p = printer.print(arg);
                out = Pict::laid_atom(next(&[(&out).into(), (&p).into()]));
            }
            out
        }
        C::Feedback => {
            if e.context().control_var(e).is_err() {
                return None;
            }
            let (unit, term) = e.context().control_feedback_print_parts(a, false);
            let p = printer.print(&unit);
            let mut den = Pict::laid_atom(next(&[(&p).into()]));
            den.baseline = den.height() / 2;
            den = Pict::laid_atom(next(&[
                (&den).into(),
                if a[2] == e.context().int(-1) {
                    " + ".into()
                } else {
                    " - ".into()
                },
            ]));
            let p = printer.print(&term);
            den = Pict::laid_atom(next(&[(&den).into(), (&p).into()]));
            printer.print(&a[0]).div(&den)
        }
        _ => return None,
    })
}
