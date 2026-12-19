//! Kernel str/repr rules; the full printer crate forwards to the same rules.
use crate::Expr;
#[allow(unused_imports)]
use crate::prelude::*;
use bela_core::display::rules::DisplayRules;
use bela_core::display::{ReprPrinter, StrPrinter};

use super::SeriesClass;

pub struct SeriesDisplay;

impl DisplayRules for SeriesDisplay {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let c = SeriesClass::of_expr(e)?;
        if e.args().is_empty() && c == SeriesClass::EmptySequence {
            Some(c.name().into())
        } else {
            Some(format!("{}({})", c.name(), p.stringify(e.args(), ", ", 0)))
        }
    }

    fn repr(&self, _p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        (SeriesClass::of_expr(e)? == SeriesClass::EmptySequence).then(|| "EmptySequence".into())
    }
}
