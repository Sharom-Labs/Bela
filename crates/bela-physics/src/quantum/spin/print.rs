//! The printed forms of `WignerD`.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Expr;
use crate::quantum::print::{PrettyPrint, Print};
use bela_printing::pretty::Part;
use bela_printing::pretty::Pict;
use bela_printing::pretty::binding;

fn small(e: &Expr) -> bool {
    e.args()[3].is_zero() && e.args()[5].is_zero()
}

/// `WignerD._latex`.
pub(crate) fn wigner_d_latex(e: &Expr, p: Print<'_>) -> String {
    let a = e.args();
    if small(e) {
        return format!(
            "d^{{{}}}_{{{},{}}}\\left({}\\right)",
            p(&a[0]),
            p(&a[1]),
            p(&a[2]),
            p(&a[4])
        );
    }
    format!(
        "D^{{{}}}_{{{},{}}}\\left({},{},{}\\right)",
        p(&a[0]),
        p(&a[1]),
        p(&a[2]),
        p(&a[3]),
        p(&a[4]),
        p(&a[5])
    )
}

fn form(l: (String, i64)) -> Pict {
    Pict::laid_form(l, binding::ATOM)
}

/// `WignerD._pretty`.
pub(crate) fn wigner_d_pretty(e: &Expr, p: PrettyPrint<'_>) -> Pict {
    let a = e.args();
    let top = p(&a[0]);
    let bot = p(&a[1]);
    let bot = form(bot.right(&[Part::Str(",")]));
    let mp = p(&a[2]);
    let bot = form(bot.right(&[Part::Pict(&mp)]));
    let pad = top.width().max(bot.width());
    let mut top = form(top.left(&[Part::Str(" ")]));
    let mut bot = form(bot.left(&[Part::Str(" ")]));
    if pad > top.width() {
        top = form(top.right(&[Part::Str(&" ".repeat((pad - top.width()) as usize))]));
    }
    if pad > bot.width() {
        bot = form(bot.right(&[Part::Str(&" ".repeat((pad - bot.width()) as usize))]));
    }
    let (args, s) = if small(e) {
        (
            p(&a[4]),
            Pict::new(&format!("d{}", " ".repeat(pad as usize)), 0),
        )
    } else {
        let x = p(&a[3]);
        let x = form(x.right(&[Part::Str(",")]));
        let b = p(&a[4]);
        let x = form(x.right(&[Part::Pict(&b)]));
        let x = form(x.right(&[Part::Str(",")]));
        let g = p(&a[5]);
        let x = form(x.right(&[Part::Pict(&g)]));
        (x, Pict::new(&format!("D{}", " ".repeat(pad as usize)), 0))
    };
    let args = form(args.parens());
    let s = form(s.above(&[Part::Pict(&top)]));
    let s = form(s.below(&[Part::Pict(&bot)]));
    form(s.right(&[Part::Pict(&args)]))
}
