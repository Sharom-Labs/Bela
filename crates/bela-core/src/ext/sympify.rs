//! `sympify(text)` of SymPy-syntax text, for kernel code that sympifies
//! strings (the generators of `Domain('QQ[x, y]')`). The parser
//! (`crate::parsing::sympy`, `bela-parsing` after its peel) registers it.

use std::sync::OnceLock;

use crate::error::Result;
use crate::expr::{Context, Expr};

/// `sympify(text)`, with SymPy's errors (`SympifyError` for text that
/// does not parse).
pub type SympifyText = fn(&Context, &str) -> Result<Expr>;

static SYMPIFY: OnceLock<SympifyText> = OnceLock::new();

/// Register the parser (the first registration wins).
pub fn register(f: SympifyText) {
    let _ = SYMPIFY.set(f);
}

/// `sympify(text)` through the registered parser.
pub fn sympify(c: &Context, text: &str) -> Result<Expr> {
    match SYMPIFY.get() {
        Some(f) => f(c, text),
        None => Err(crate::ext::required::missing(
            "bela-parsing",
            &format!("sympify({text:?}): the parser is not installed"),
        )),
    }
}
