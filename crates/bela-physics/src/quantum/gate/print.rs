//! The gates' printing: `Gate._sympystr`, `_latex` and `_pretty`, and the
//! overrides of `CGate` and `UGate` (`CNotGate` prints as a plain gate).
#[allow(unused_imports)]
use crate::prelude::*;

use super::gate_name;
use crate::Expr;
use crate::quantum::print::{
    PrettyPrint, Print, join, label, parens, rf, seq_pretty, subscript_pretty,
};
use crate::quantum::registry::{QInfo, QRole};
use bela_printing::pretty::Part;
use bela_printing::pretty::Pict;

/// Which class's printing a gate uses.
#[derive(PartialEq)]
enum Style {
    Gate,
    CGate,
    UGate,
}

fn style(i: &QInfo) -> Style {
    for r in &i.roles {
        match r {
            QRole::CNotGate | QRole::Gate => return Style::Gate,
            QRole::CGate => return Style::CGate,
            QRole::UGate => return Style::UGate,
            _ => {}
        }
    }
    Style::Gate
}

/// The controls of a controlled gate (`tuple(label[0])`).
fn controls(e: &Expr) -> Vec<Expr> {
    e.args()
        .first()
        .map(|c| c.args().to_vec())
        .unwrap_or_default()
}

/// `_print_label(printer)`.
fn print_label(e: &Expr, i: &QInfo, p: Print<'_>) -> String {
    if style(i) == Style::CGate {
        let c = join(&controls(e), ",", p);
        let g = e.args().get(1).map(&mut *p).unwrap_or_default();
        return format!("({c}),{g}");
    }
    join(&label(e), ",", p)
}

/// `str(gate)`.
pub(crate) fn gate_str(e: &Expr, i: &QInfo, p: Print<'_>) -> String {
    format!("{}({})", gate_name(i, false), print_label(e, i, p))
}

/// `latex(gate)`.
pub(crate) fn gate_latex(e: &Expr, i: &QInfo, p: Print<'_>) -> String {
    let name = gate_name(i, true);
    match style(i) {
        Style::CGate => {
            let c = join(&controls(e), ",", p);
            let g = e.args().get(1).map(&mut *p).unwrap_or_default();
            format!("{name}_{{{c}}}{{\\left({g}\\right)}}")
        }
        Style::UGate => {
            let t = e
                .args()
                .first()
                .map(|t| t.args().to_vec())
                .unwrap_or_default();
            format!("{name}_{{{}}}", join(&t, ",", p))
        }
        Style::Gate => format!("{name}_{{{}}}", print_label(e, i, p)),
    }
}

/// `pretty(gate)`.
pub(crate) fn gate_pretty(e: &Expr, i: &QInfo, p: PrettyPrint<'_>) -> Pict {
    let name = Pict::new(&gate_name(i, false), 0);
    let seq = |items: &[Expr], p: PrettyPrint<'_>| {
        if items.is_empty() {
            Pict::atom("")
        } else {
            seq_pretty(items, ",", p)
        }
    };
    match style(i) {
        Style::CGate => {
            let c = seq(&controls(e), p);
            let g = match e.args().get(1) {
                Some(g) => p(g),
                None => Pict::atom(""),
            };
            let first = subscript_pretty(&name, &c);
            let g = parens(&g, "(", ")");
            rf(&first, &[Part::Pict(&g)])
        }
        Style::UGate => {
            let t = e
                .args()
                .first()
                .map(|t| t.args().to_vec())
                .unwrap_or_default();
            subscript_pretty(&name, &seq(&t, p))
        }
        Style::Gate => subscript_pretty(&name, &seq(&label(e), p)),
    }
}
