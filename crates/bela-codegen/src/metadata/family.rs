//! Minimal token metadata and standalone display; no engine installation.
use super::{CodegenClass as C, codegen_class};
use crate::display::rules::DisplayRules;
use crate::display::{ReprPrinter, StrPrinter};
use crate::ext::{ClassId, ExtFamily, ExtHead, families, flags};
use crate::{Compound, Context, Expr, Result};
use std::sync::Once;

impl C {
    pub fn of(k: Compound) -> Option<Self> {
        let Compound::Ext(h) = k else {
            return None;
        };
        let id = crate::ext::family(h.family).token_class(h)?;
        (id.family == families::CODEGEN)
            .then(|| Self::ALL.get(id.index as usize).copied())
            .flatten()
    }
    pub fn head(self) -> Compound {
        install();
        let bits = if self.is_expr() {
            flags::FIXED_COMMUTATIVITY | flags::MAYBE_NC
        } else {
            0
        };
        // Hiding SymPy args must NOT hide structural/hash payloads.
        Compound::Ext(ExtHead::new(families::CODEGEN, self as u16, bits))
    }
}

struct Family;
fn class(h: ExtHead) -> C {
    C::ALL[h.index as usize]
}
impl ExtFamily for Family {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }
    fn mro(&self, h: ExtHead) -> Option<Vec<&'static str>> {
        Some(class(h).mro().to_vec())
    }
    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        Ok(cx.intern(crate::Node::Compound(class(h).head(), args.into())))
    }
    fn facts(&self, _h: ExtHead) -> Option<&'static [(crate::assume::Fact, bool)]> {
        Some(&[])
    }
    fn token_class(&self, h: ExtHead) -> Option<ClassId> {
        Some(ClassId {
            family: families::CODEGEN,
            index: h.index,
        })
    }
    fn hides_sympy_args(&self, h: ExtHead) -> bool {
        class(h).hides_args()
    }
}

struct Display;
impl DisplayRules for Display {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let c = codegen_class(e)?;
        let a = e.args();
        if c.is_list() {
            return Some(format!("[{}]", p.stringify(a, ", ", 0)));
        }
        if c.is_literal() {
            return Some(p.print_inner(&a[0]));
        }
        Some(
            super::print::print_node(p, e, ", ")
                .unwrap_or_else(|| format!("{}({})", c.name(), p.print_args(a))),
        )
    }
    fn repr(&self, p: &mut ReprPrinter<'_>, e: &Expr) -> Option<String> {
        let c = codegen_class(e)?;
        if c.is_literal() {
            let f = p.repr(&e.args()[0]);
            return Some(format!(
                "{}{}",
                c.name(),
                f.strip_prefix("Float").unwrap_or(&f)
            ));
        }
        Some(
            super::print::print_node(p, e, ", ")
                .unwrap_or_else(|| format!("{}({})", c.name(), p.reprs(e.args()))),
        )
    }
}

pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::ext::register(families::CODEGEN, &Family);
        crate::display::rules::register_family(families::CODEGEN, &Display);
    });
}

#[cfg(test)]
#[path = "family/tests.rs"]
mod tests;
