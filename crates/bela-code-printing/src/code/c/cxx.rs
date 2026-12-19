//! `_CXXCodePrinterBase`: the C++ printers' own methods.

use super::super::{CodePrinter, R, State};
use crate::expr::{Expr, Func};
use crate::order::sympy_args;

pub(super) fn base(p: &mut CodePrinter, name: &str, e: &Expr) -> R<String> {
    match name {
        "Max" | "Min" => {
            State::add(&mut p.state.headers, "algorithm");
            let args = sympy_args(e);
            if args.len() == 1 {
                return p.print(&args[0]);
            }
            let (op, f) = if name == "Max" {
                ("max", Func::Max)
            } else {
                ("min", Func::Min)
            };
            // `Max(*expr.args[1:])`, evaluated.
            let rest = e.context().func(f, &args[1..])?;
            let ns = p.s.ns.clone();
            Ok(format!(
                "{ns}{op}({}, {})",
                p.print(&args[0])?,
                p.print(&rest)?
            ))
        }
        _ => p.not_supported(e),
    }
}
