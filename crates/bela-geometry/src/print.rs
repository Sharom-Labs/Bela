//! Printer rules of the geometric entities (`bela_printing::ext`).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Expr;
use crate::display::StrPrinter;
use crate::ext::families::GEOM;
use bela_printing::ext::PrintRules;
use bela_printing::ext::register_family;

struct GeomRules;

impl PrintRules for GeomRules {
    /// `GeometryEntity.__str__`: the class name and `sstr(args)`.
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let g = super::class(e)?;
        let a = e.args();
        let comma = if a.len() == 1 { "," } else { "" };
        Some(format!("{}({}{comma})", g.name(), p.stringify(a, ", ", 0)))
    }
}

/// Register the printer rules (from `geometry::install`).
pub(super) fn install() {
    register_family(GEOM, &GeomRules);
}
