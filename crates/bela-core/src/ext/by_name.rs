//! SymPy's `name(*args, **kwargs)` by class or function name, for kernel
//! code that builds objects named in text (the `parse_expr` parser). The
//! by-name API (`bela-api`) registers the implementation.

use std::sync::OnceLock;

use crate::error::Result;
use crate::expr::{Context, Expr};

/// `call(context, name, args, kwargs)`; `Ok(None)` for a call with no
/// expression result.
pub type ByNameCall = fn(&Context, &str, &[Expr], &[(&str, Expr)]) -> Result<Option<Expr>>;

static CALL: OnceLock<ByNameCall> = OnceLock::new();

/// Register the by-name API (the first registration wins).
pub fn register(call: ByNameCall) {
    let _ = CALL.set(call);
}

/// `name(*args, **kwargs)` through the registered by-name API.
pub fn call(
    c: &Context,
    name: &str,
    args: &[Expr],
    kwargs: &[(&str, Expr)],
) -> Result<Option<Expr>> {
    match CALL.get() {
        Some(f) => f(c, name, args, kwargs),
        None => Err(crate::ext::required::missing(
            "bela-api",
            &format!("{name}(...): the by-name API is not installed"),
        )),
    }
}
