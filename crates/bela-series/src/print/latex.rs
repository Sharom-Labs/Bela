//! The classes of `sympy.series`: `_print_SeqFormula` (and `SeqPer`,
//! `SeqAdd`, `SeqMul`), `_print_FourierSeries` and
//! `_print_FormalPowerSeries`.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::{SeqItem, SeriesClass};
use bela_core::{Expr, Node};

use bela_printing::latex::LatexPrinter;

/// A `sympy.series` class, or `None` for those printed as `Basic`.
pub(super) fn latex(p: &mut LatexPrinter<'_>, e: &Expr, c: SeriesClass) -> Option<String> {
    let ctx = e.context();
    match c {
        SeriesClass::SeqFormula
        | SeriesClass::SeqPer
        | SeriesClass::SeqAdd
        | SeriesClass::SeqMul => {
            let items = ctx.seq_print_items(e).ok()?;
            let Some(items) = items else {
                let a = e.args();
                let var = crate::sequences::variables(e).pop()?;
                return Some(format!(
                    "\\left\\{{{}\\right\\}}_{{{}={}}}^{{{}}}",
                    p.print(&a[0]),
                    p.print(&var),
                    p.print(&ctx.seq_start(e).ok()?),
                    p.print(&ctx.seq_stop(e).ok()?)
                ));
            };
            let parts: Vec<String> = items
                .iter()
                .map(|i| match i {
                    SeqItem::Dots => r"\ldots".to_string(),
                    SeqItem::Term(t) => p.print(t),
                })
                .collect();
            Some(format!("\\left[{}\\right]", parts.join(", ")))
        }
        SeriesClass::FourierSeries => {
            let r = &e.args()[2].args();
            let zero = |s: &Expr| matches!(s.args().first(), Some(f) if f.is_zero());
            if zero(&r[1]) && zero(&r[2]) {
                return Some(p.print(&r[0]));
            }
            let t = ctx.fourier_truncate(e, crate::TruncateTo::Terms(3)).ok()?;
            Some(format!("{} + \\ldots", print_add_any(p, &t)))
        }
        SeriesClass::FormalPowerSeries => {
            let inf = ctx.fps_infinite(e).ok()?;
            Some(print_add_any(p, &inf))
        }
        _ => None,
    }
}

/// `_print_Add(expr)` of any expression (a single term otherwise).
fn print_add_any(p: &mut LatexPrinter<'_>, e: &Expr) -> String {
    if matches!(e.node(), Node::Add(_)) {
        p.print_add(e, None)
    } else {
        p.print(e)
    }
}
