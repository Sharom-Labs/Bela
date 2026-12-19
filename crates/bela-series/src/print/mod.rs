//! Series printer rules, installed from the subsystem rather than the kernel.
mod latex;
mod pretty;

use bela_core::display::rules::DisplayRules;
use bela_core::ext::families::SERIES;
use bela_core::{
    Expr,
    display::{ReprPrinter, StrPrinter},
};
use bela_printing::ext::PrintRules;
use bela_printing::latex::LatexPrinter;
use bela_printing::pretty::{PrettyPrinter, stringpict::Pict};

struct SeriesRules;

impl PrintRules for SeriesRules {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        crate::display::SeriesDisplay.str(p, e)
    }

    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        crate::display::SeriesDisplay.repr(p, e)
    }

    fn latex(&self, p: &mut LatexPrinter<'_>, e: &Expr) -> Option<String> {
        latex::latex(p, e, crate::SeriesClass::of_expr(e)?)
    }

    fn pretty(&self, p: &mut PrettyPrinter<'_>, e: &Expr) -> Option<Pict> {
        pretty::pretty(p, e, crate::SeriesClass::of_expr(e)?)
    }
}

pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| bela_printing::ext::register_family(SERIES, &SeriesRules));
}
