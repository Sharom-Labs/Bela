//! SymPy's `PythonPrinter` (`python`): `srepr` but for sums, products,
//! powers, integers, infinities, symbols and functions, which print as
//! `str` does; it records the symbols and functions it prints.

use super::{CodePrinter, R, State};
use crate::expr::{Expr, Node};

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "Symbol" => {
            let s = crate::display::to_str(e);
            State::add(&mut p.state.symbols, &s);
            match e.node() {
                Node::Symbol(sym) => Ok(sym.name().to_string()),
                _ => Ok(s),
            }
        }
        "Function" => {
            let f = super::base::func_name(e);
            State::add(&mut p.state.functions, &f);
            p.str_method("Function", e)
        }
        _ => p.str_method(name, e),
    }
}
