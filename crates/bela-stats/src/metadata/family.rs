//! Stats class metadata: family 92 keeps every original enum payload.
use super::{DomainForm, StatsClass as C, class_of};
use crate::display::{StrPrinter, rules::DisplayRules};
use crate::ext::{ExtFamily, ExtHead, FamilyId, families, flags};
use crate::{Compound, Context, Expr, Result};
use std::sync::Once;

impl C {
    pub fn of(k: Compound) -> Option<Self> {
        match k {
            Compound::Ext(h) if h.family == families::STATS => {
                Self::ALL.get(h.index as usize).copied()
            }
            _ => None,
        }
    }
    pub fn head(self) -> Compound {
        install();
        let bits = flags::DOIT
            | if self.is_expr() {
                flags::EXPR
            } else {
                flags::BASIC
            };
        Compound::Ext(ExtHead::new(families::STATS, self as u16, bits))
    }
}
fn class(h: ExtHead) -> C {
    C::ALL[h.index as usize]
}
struct Family;
impl ExtFamily for Family {
    fn name(&self, h: ExtHead) -> &'static str {
        class(h).name()
    }
    fn rebuild(&self, cx: &Context, h: ExtHead, args: Vec<Expr>) -> Result<Expr> {
        super::rebuild(cx, class(h), args)
    }
    fn doit(&self, cx: &Context, e: &Expr, args: Vec<Expr>) -> Option<Result<Expr>> {
        let c = class_of(e)?;
        let rebuilt = cx.rebuild_raw(e.node(), args.clone());
        Some(super::doit(cx, c, &rebuilt, args))
    }
    fn seed_facts(&self, e: &Expr) -> Option<Vec<(crate::assume::Fact, bool)>> {
        Some(super::class_facts(class_of(e)?, e.args()))
    }
    fn fact(&self, e: &Expr, f: crate::assume::Fact) -> Option<Option<bool>> {
        super::fact_handler(class_of(e)?, e.args(), f)
    }
    fn is_matrix(&self, h: ExtHead) -> bool {
        class(h).is_matrix()
    }
    fn shape(&self, e: &Expr) -> Option<Result<crate::ext::ShapeAttr>> {
        class_of(e)?
            .is_matrix()
            .then(|| super::matrix_shape(e).map(|(r, c)| Some(Some(vec![r, c]))))
    }
    fn arithmetic_family(&self, h: ExtHead) -> FamilyId {
        if class(h).is_matrix() {
            families::MAT
        } else {
            h.family
        }
    }
    fn is_random_symbol(&self, h: ExtHead) -> bool {
        class(h).is_random_symbol()
    }
    fn is_boolean(&self, h: ExtHead) -> bool {
        class(h).is_boolean()
    }
    fn has_getitem(&self, h: ExtHead) -> bool {
        class(h) == C::JointRandomSymbol
    }
    fn diff_wrt(&self, h: ExtHead) -> Option<bool> {
        class(h).is_random_symbol().then_some(true)
    }
    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        let c = class_of(e)?;
        if !c.is_random_symbol() {
            return None;
        }
        let mut symbols = vec![e.clone()];
        if c == C::RandomIndexedSymbol {
            if let Some(key) = super::ris_key(e) {
                symbols.extend(e.context().free_symbols(&key));
            }
        }
        Some(symbols)
    }
}
struct Display;
impl DisplayRules for Display {
    fn str(&self, p: &mut StrPrinter<'_>, e: &Expr) -> Option<String> {
        let c = class_of(e)?;
        let a = e.args();
        if c.is_random_symbol() {
            return Some(match a[0].node() {
                crate::Node::Symbol(s) => s.name().to_string(),
                _ => p.print(&a[0]),
            });
        }
        if c.is_domain() {
            return Some(match super::domain_form(e) {
                DomainForm::Boolean(b) => format!("Domain: {}", p.print(&b)),
                DomainForm::Set(syms, set) => {
                    format!("Domain: {} in {}", p.print(&syms), p.print(&set))
                }
                DomainForm::Symbols(syms) => format!("Domain on {}", p.print(&syms)),
            });
        }
        Some(format!("{}({})", c.name(), p.stringify(a, ", ", 0)))
    }
}
/// Only metadata: constructors separately register their evaluated operations.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::ext::register(families::STATS, &Family);
        crate::display::rules::register_family(families::STATS, &Display);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_payloads_match_the_frozen_head_ledger() {
        crate::test_support::install_subsystems();
        let ledger = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../bela-core/src/expr/compound_golden.txt"
        ));
        let entries: Vec<_> = ledger
            .lines()
            .filter(|s| s.starts_with("Stats::"))
            .collect();
        assert_eq!(entries.len(), C::ALL.len());
        for (i, c) in C::ALL.iter().enumerate() {
            let mut parts = entries[i].split('\t');
            assert_eq!(parts.next().unwrap(), format!("Stats::{c:?}"));
            let expected = u64::from_str_radix(parts.next().unwrap(), 16).unwrap();
            assert_eq!(c.head().code(), expected);
            assert_eq!(C::of(c.head()), Some(*c));
            assert_eq!(c.head().legacy_index(), 92);
        }
    }

    #[test]
    fn joint_and_indexed_roles_are_not_conflated() {
        crate::test_support::install_subsystems();
        for c in C::ALL {
            let Compound::Ext(h) = c.head() else {
                unreachable!()
            };
            assert_eq!(Family.is_random_symbol(h), c.is_random_symbol());
            assert_eq!(Family.has_getitem(h), *c == C::JointRandomSymbol);
            assert_eq!(Family.is_matrix(h), c.is_matrix());
            assert_eq!(Family.is_boolean(h), c.is_boolean());
            assert_eq!(h.public_args(), None);
        }
    }
}
