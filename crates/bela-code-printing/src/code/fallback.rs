//! The methods code printers inherit from `StrPrinter`: the Rust str
//! printer prints the node, and its children print back through the code
//! printer (as `self._print` in an inherited method would).

use std::cell::RefCell;

use super::{CodePrinter, PrintError, R};
use crate::display::StrPrinter;
use crate::display::StrSettings;
use crate::expr::Expr;

impl CodePrinter<'_> {
    /// `ReprPrinter._print_<name>(e)`, its children printed back through
    /// this printer.
    pub(crate) fn repr_method(&mut self, _name: &str, e: &Expr) -> R<String> {
        let level = self.level;
        let err: RefCell<Option<PrintError>> = RefCell::new(None);
        let out = {
            let me = &mut *self;
            let err = &err;
            let mut rp = crate::display::ReprPrinter::new(me.s.order);
            rp.set_hook(Box::new(move |child, _| {
                if err.borrow().is_some() {
                    return Some(String::new());
                }
                me.level = level;
                match me.print(child) {
                    Ok(s) => Some(s),
                    Err(x) => {
                        *err.borrow_mut() = Some(x);
                        Some(String::new())
                    }
                }
            }));
            rp.print_at(e, true)
        };
        self.level = level;
        match err.into_inner() {
            Some(x) => Err(x),
            None => Ok(out),
        }
    }

    /// `StrPrinter._print_<name>(e)`.
    pub(crate) fn str_method(&mut self, name: &str, e: &Expr) -> R<String> {
        match name {
            // `self._print_Integer(Integer(0))`
            "Zero" => return self.call_named("Integer", e),
            // `self._print_tuple(expr)`
            "Tuple" => {
                let items = e.args().iter().cloned().map(super::Item::Expr).collect();
                return self.call_item_named("tuple", &super::Item::PyTuple(items));
            }
            _ => {}
        }
        let settings = StrSettings {
            order: self.s.order,
            full_prec: self.s.full_prec,
            sympyrepr: self.class == super::Class::PyPrinter,
            ..StrSettings::default()
        };
        let rational = std::mem::take(&mut self.rational);
        let level = self.level;
        let err: RefCell<Option<PrintError>> = RefCell::new(None);
        let out = {
            let me = &mut *self;
            let err = &err;
            let mut sp = StrPrinter::new(settings);
            sp.set_rational(rational);
            sp.set_hook(Box::new(move |child, lvl| {
                if err.borrow().is_some() {
                    return Some(String::new());
                }
                me.level = i64::from(lvl) - 1;
                match me.print(child) {
                    Ok(s) => Some(s),
                    Err(x) => {
                        *err.borrow_mut() = Some(x);
                        Some(String::new())
                    }
                }
            }));
            sp.print_at(e, level - 1, true)
        };
        self.level = level;
        match err.into_inner() {
            Some(x) => Err(x),
            None => Ok(out),
        }
    }
}
