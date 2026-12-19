//! The classes of `sympy.series`: `_print_SeqFormula` (and `SeqPer`,
//! `SeqAdd`, `SeqMul`), `_print_FourierSeries` and
//! `_print_FormalPowerSeries`.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::{SeqItem, SeriesClass};
use bela_core::{Expr, Node};

use bela_printing::pretty::stringpict::Pict;
use bela_printing::pretty::{Obj, PrettyError, PrettyPrinter};

fn dots(p: &PrettyPrinter<'_>) -> &'static str {
    if p.unicode() { "\u{2026}" } else { "..." }
}

/// A `sympy.series` class, or `None` for those printed as `Basic`.
pub(super) fn pretty(p: &mut PrettyPrinter<'_>, e: &Expr, c: SeriesClass) -> Option<Pict> {
    let ctx = e.context();
    match c {
        SeriesClass::SeqFormula
        | SeriesClass::SeqPer
        | SeriesClass::SeqAdd
        | SeriesClass::SeqMul => {
            let Some(items) = ctx.seq_print_items(e).ok()? else {
                p.fail(PrettyError::NotImplemented(
                    "Pretty printing of sequences with symbolic bound not implemented".into(),
                ));
                return Some(Pict::atom(""));
            };
            let dots = dots(p);
            let objs: Vec<Obj> = items
                .into_iter()
                .map(|i| match i {
                    SeqItem::Dots => Obj::Str(dots.to_string()),
                    SeqItem::Term(t) => Obj::Expr(t),
                })
                .collect();
            Some(p.seq(&objs, Some("["), Some("]")))
        }
        SeriesClass::FourierSeries => {
            let r = &e.args()[2].args();
            let zero = |s: &Expr| matches!(s.args().first(), Some(f) if f.is_zero());
            if zero(&r[1]) && zero(&r[2]) {
                return Some(p.print(&r[0]));
            }
            let t = ctx.fourier_truncate(e, crate::TruncateTo::Terms(3)).ok()?;
            let picture = print_add_any(p, &t);
            let d = Pict::atom(dots(p));
            Some(picture.add(&[d]))
        }
        SeriesClass::FormalPowerSeries => {
            let inf = ctx.fps_infinite(e).ok()?;
            Some(print_add_any(p, &inf))
        }
        _ => None,
    }
}

/// `_print_Add(expr)` of any expression (a single term otherwise).
fn print_add_any(p: &mut PrettyPrinter<'_>, e: &Expr) -> Pict {
    if matches!(e.node(), Node::Add(_)) {
        p.print_add(e, None)
    } else {
        p.print(e)
    }
}
