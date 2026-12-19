//! `CodePrinter`'s methods for the codegen classes.

use super::super::{CodePrinter, R};
use super::{f, str_of};
use crate::expr::Expr;
use bela_codegen::CodegenClass;
use bela_codegen::text;

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match name {
        // str(string)
        "String" => Ok(text(e).unwrap_or("").to_string()),
        "QuotedString" => Ok(format!("\"{}\"", text(e).unwrap_or(""))),
        "Comment" => p.comment(text(e).unwrap_or("")),
        "AugmentedAssignment" => aug_assign(p, e),
        "FunctionCall" => function_call(p, e),
        "Variable" => p.print(f(e, "symbol")),
        _ => return None,
    })
}

/// `CodePrinter._print_AugmentedAssignment`: `lhs op rhs` as a
/// statement.
fn aug_assign(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let l = p.print(&e.args()[0])?;
    let r = p.print(&e.args()[1])?;
    let op = bela_codegen::codegen_class(e)
        .and_then(CodegenClass::op)
        .unwrap_or_default();
    p.statement(format!("{l} {op} {r}"))
}

/// `CodePrinter._print_FunctionCall`: `name(args)`.
fn function_call(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = str_of(f(e, "name"));
    let args = f(e, "function_args").args().to_vec();
    if p.class.family() == super::super::classes::Family::Fortran
        && args.iter().any(bela_codegen::token::is_none_token)
    {
        let (required, formals): (usize, &[&str]) = match name.to_ascii_lowercase().as_str() {
            "reshape" => (2, &["source", "shape", "pad", "order"]),
            "lbound" | "ubound" | "size" => (1, &["array", "dim", "kind"]),
            "shape" => (1, &["source", "kind"]),
            _ => (0, &[]),
        };
        if args.len() >= required
            && args.len() <= formals.len()
            && !args
                .iter()
                .take(required)
                .any(bela_codegen::token::is_none_token)
        {
            let mut rendered = Vec::new();
            let mut keyword = false;
            for (arg, formal) in args.iter().zip(formals) {
                if bela_codegen::token::is_none_token(arg) {
                    keyword = true;
                    continue;
                }
                let value = p.print(arg)?;
                rendered.push(if keyword {
                    format!("{formal}={value}")
                } else {
                    value
                });
            }
            return Ok(format!("{name}({})", rendered.join(", ")));
        }
    }
    Ok(format!("{name}({})", p.print_args(&args, ", ")?))
}
