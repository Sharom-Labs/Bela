//! Str/repr printer invocation shared by runtime adapters.
use bela_core::display::{PrintOrder, ReprPrinter, StrHook, StrPrinter, StrSettings, TermsHook};
use bela_core::{Expr, Result};

#[derive(Clone, Debug, Default)]
pub struct Root {
    pub skip: bool,
    pub rational: bool,
    pub order: Option<PrintOrder>,
    pub method: Option<String>,
    pub exp: Option<String>,
    pub bold: bool,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Overrides {
    pub methods: bool,
    pub terms: bool,
    pub compare: bool,
}

pub fn print<'a>(
    e: &Expr,
    settings: Option<StrSettings>,
    order: PrintOrder,
    level: i64,
    root: &Root,
    hook: Option<StrHook<'a>>,
    terms: Option<TermsHook<'a>>,
    pure: bool,
) -> Result<String> {
    if let Some(settings) = settings {
        let mut p = StrPrinter::new(settings);
        p.set_rational(root.rational);
        if hook.is_some() || terms.is_some() {
            p.set_pure_hooks(pure);
        }
        if let Some(hook) = hook {
            p.set_hook(hook);
        }
        if let Some(terms) = terms {
            p.set_terms_hook(terms);
        }
        p.print_checked_at(e, level, root.skip)
    } else {
        let mut p = ReprPrinter::new(order);
        if let Some(hook) = hook {
            p.set_hook(hook);
        }
        if let Some(terms) = terms {
            p.set_terms_hook(terms);
        }
        Ok(p.print_at(e, root.skip))
    }
}
