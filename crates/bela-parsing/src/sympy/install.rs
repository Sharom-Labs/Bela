//! Registering the parser with the kernel (`crate::ext::sympify`), for
//! kernel code that sympifies text.

use super::{Fail, parse_expr};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `sympify(text)` with SymPy's errors, as `Domain.preprocess` sympifies
/// the generators of a domain name.
fn sympify(c: &Context, text: &str) -> Result<Expr> {
    parse_expr(c, text).map_err(|e| match e {
        Fail::Core(e) => e,
        other => Error::Sympify(format!("SympifyError: {other}")),
    })
}

/// Register the parser (idempotent); the bindings call it at start-up.
pub fn install() {
    crate::ext::sympify::register(sympify);
}
