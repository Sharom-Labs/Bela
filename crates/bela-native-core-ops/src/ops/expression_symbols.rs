//! Scope queries on the native expression view.
use crate::op::{Op, Ty, posonly};
use crate::Value;
use bela_core::build::freeargs::binding_symbols;

pub static FREE_SYMBOLS: Op = Op::function(
    "native.free_symbols",
    "sympy_bela.Expression.free_symbols",
    &[posonly("expression", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        let symbols = c.core.free_symbols_sorted(&e);
        Ok(Value::FrozenSet(symbols.into_iter().map(Value::Expr).collect()))
    },
);

pub static BOUND_SYMBOLS: Op = Op::function(
    "native.bound_symbols",
    "sympy_bela.Expression.bound_symbols",
    &[posonly("expression", Ty::Basic)],
    Ty::Any,
    |c, a| {
        let e = a.expr(c, 0)?;
        // The kernel returns a binder list (e.g. repeated integration
        // variables are preserved there). Publish a set in both adapters.
        let mut symbols = binding_symbols(&e)?;
        symbols.sort_unstable();
        symbols.dedup();
        Ok(Value::FrozenSet(symbols.into_iter().map(Value::Expr).collect()))
    },
);

crate::register_ops! { FREE_SYMBOLS, BOUND_SYMBOLS }
