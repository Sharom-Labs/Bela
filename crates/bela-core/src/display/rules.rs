//! The str, repr and precedence rules of classes defined outside the
//! printers: extension families (`crate::ext`) and subsystems' opaque
//! classes. Subsystems register `bela_printing::ext::PrintRules`, which
//! registers here what the kernel's printers need. A rule gets the concrete
//! printer; `None` leaves the node to the printer's generic code.

use std::sync::OnceLock;

use super::{ReprPrinter, StrPrinter};
use crate::Expr;
use crate::ext::FamilyId;

/// A class's `_sympystr`, `_sympyrepr` and precedence. Each default leaves
/// the node to the printer.
pub trait DisplayRules: Send + Sync + 'static {
    fn str(&self, _p: &mut StrPrinter<'_>, _e: &Expr) -> Option<String> {
        None
    }
    fn repr(&self, _p: &mut ReprPrinter<'_>, _e: &Expr) -> Option<String> {
        None
    }
    /// The class's `precedence` (`PRECEDENCE_VALUES[name]`).
    fn precedence(&self, _e: &Expr) -> Option<u32> {
        None
    }
}

const FAMILIES: usize = 128;
const OPAQUE: usize = 4;

static FAMILY_RULES: [OnceLock<&'static dyn DisplayRules>; FAMILIES] =
    [const { OnceLock::new() }; FAMILIES];
static OPAQUE_RULES: [OnceLock<&'static dyn DisplayRules>; OPAQUE] =
    [const { OnceLock::new() }; OPAQUE];

/// Register the rules of a family (the first registration wins).
pub fn register_family(id: FamilyId, rules: &'static dyn DisplayRules) {
    let _ = FAMILY_RULES[usize::from(id.0)].set(rules);
}

/// Register rules for opaque nodes; the subsystem's rules decide which
/// instances are theirs. Rules are tried in registration order.
pub fn register_opaque(rules: &'static dyn DisplayRules) {
    for slot in &OPAQUE_RULES {
        if slot.set(rules).is_ok() {
            return;
        }
    }
    panic!("too many opaque printer rules");
}

/// The rules of family `id`, if registered.
#[inline]
pub fn family(id: FamilyId) -> Option<&'static dyn DisplayRules> {
    FAMILY_RULES[usize::from(id.0)].get().copied().or_else(|| {
        (id == crate::ext::families::MAT)
            .then_some(&crate::matrix_node::ExplicitDisplay as &dyn DisplayRules)
    })
}

/// The registered opaque-class rules.
pub fn opaque() -> impl Iterator<Item = &'static dyn DisplayRules> {
    OPAQUE_RULES.iter().map_while(|s| s.get().copied())
}
