//! Printer rules of classes defined outside the printers: extension
//! families (`bela_core::ext`) and subsystems' opaque classes. A rule gets the
//! concrete printer, so it prints children and uses settings as the
//! printer's own methods do; `None` leaves the node to the printer's
//! generic code. Printers consult the rules at the place where the classes'
//! own methods would sit in SymPy's dispatch.
//!
//! The str, repr and precedence lookups belong to the kernel's printers
//! (`crate::display::rules`): registering here registers those there too.

use std::sync::OnceLock;

use super::latex::LatexPrinter;
use super::pretty::PrettyPrinter;
use super::pretty::stringpict::Pict;
use super::{ReprPrinter, StrPrinter};
use crate::Expr;
use crate::display::rules::{self as kernel, DisplayRules};
use bela_core::ext::FamilyId;

/// A class's printer methods (`_sympystr`, `_sympyrepr`, `_latex`,
/// `_pretty`). Each default leaves the node to the printer.
pub trait PrintRules: Send + Sync + 'static {
    fn str(&self, _p: &mut StrPrinter<'_>, _e: &Expr) -> Option<String> {
        None
    }
    fn repr(&self, _p: &mut ReprPrinter<'_>, _e: &Expr) -> Option<String> {
        None
    }
    fn latex(&self, _p: &mut LatexPrinter<'_>, _e: &Expr) -> Option<String> {
        None
    }
    fn pretty(&self, _p: &mut PrettyPrinter<'_>, _e: &Expr) -> Option<Pict> {
        None
    }
    /// The class's `precedence` (`PRECEDENCE_VALUES[name]`).
    fn precedence(&self, _e: &Expr) -> Option<u32> {
        None
    }
}

/// The kernel's view of a registration: its str, repr and precedence.
struct Forward(&'static dyn PrintRules);

impl DisplayRules for Forward {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        self.0.str(p, e)
    }
    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        self.0.repr(p, e)
    }
    fn precedence(&self, e: &Expr) -> Option<u32> {
        self.0.precedence(e)
    }
}

fn forward(rules: &'static dyn PrintRules) -> &'static dyn DisplayRules {
    Box::leak(Box::new(Forward(rules)))
}

const FAMILIES: usize = 128;
const OPAQUE: usize = 4;

static FAMILY_RULES: [OnceLock<&'static dyn PrintRules>; FAMILIES] =
    [const { OnceLock::new() }; FAMILIES];
static OPAQUE_RULES: [OnceLock<&'static dyn PrintRules>; OPAQUE] =
    [const { OnceLock::new() }; OPAQUE];

/// Register the printer rules of a family (the first registration wins).
pub fn register_family(id: FamilyId, rules: &'static dyn PrintRules) {
    if FAMILY_RULES[usize::from(id.0)].set(rules).is_ok() {
        kernel::register_family(id, forward(rules));
    }
}

/// Register printer rules for opaque nodes; the subsystem's rules decide
/// which instances are theirs. Rules are tried in registration order.
pub fn register_opaque(rules: &'static dyn PrintRules) {
    for slot in &OPAQUE_RULES {
        if slot.set(rules).is_ok() {
            kernel::register_opaque(forward(rules));
            return;
        }
    }
    panic!("too many opaque printer rules");
}

/// The rules of family `id`, if registered.
#[inline]
pub fn family(id: FamilyId) -> Option<&'static dyn PrintRules> {
    FAMILY_RULES[usize::from(id.0)].get().copied()
}

/// The registered opaque-class rules.
pub fn opaque() -> impl Iterator<Item = &'static dyn PrintRules> {
    OPAQUE_RULES.iter().map_while(|s| s.get().copied())
}
