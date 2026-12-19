//! The C and C++ printers' methods for the codegen classes
//! (`C89CodePrinter`, `_CXXCodePrinterBase`, `CXX11CodePrinter`).
#[allow(unused_imports)]
use bela_codegen::prelude::*;

use super::super::settings::lookup;
use super::super::{Class, CodePrinter, PrintError, R, State};
use super::{f, has_attr, is_none, str_of};
use crate::expr::{Compound, Context, Expr, Node};
use bela_codegen::CodegenClass;
use bela_codegen::codegen_class;
use bela_codegen::text;

pub(super) fn call(p: &mut CodePrinter, class: Class, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match (class, name) {
        (Class::C89, _) => return c89(p, name, e),
        (Class::CxxBase, "Raise") => p.print(&e.args()[0]).map(|s| format!("throw {s}")),
        (Class::CxxBase, "RuntimeError_") => {
            State::add(&mut p.state.headers, "stdexcept");
            let m = p.print(&e.args()[0]);
            m.map(|m| format!("{}runtime_error({m})", p.s.ns))
        }
        (Class::CxxBase, "using") => using98(p, e),
        (Class::Cxx11, "using") => {
            if is_none(f(e, "alias")) {
                using98(p, e)
            } else {
                let alias = p.print(f(e, "alias"));
                let ty = p.print(f(e, "type"));
                alias.and_then(|a| Ok(format!("using {a} = {}", ty?)))
            }
        }
        _ => return None,
    })
}

/// `_CXXCodePrinterBase._print_using`.
fn using98(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let _ = p;
    if is_none(f(e, "alias")) {
        Ok(format!("using {}", str_of(f(e, "type"))))
    } else {
        Err(PrintError::Value(
            "C++98 does not support type aliases".into(),
        ))
    }
}

fn c89(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match name {
        "Type" => print_type(p, e),
        "Declaration" => declaration(p, f(e, "variable")),
        "Element" => element(p, e),
        "While" => (|| {
            let c = p.print(f(e, "condition"))?;
            let b = p.print(f(e, "body"))?;
            Ok(format!("while ({c}) {{\n{b}\n}}"))
        })(),
        "Scope" => scope(p, e),
        "Print" => print_print(p, e),
        // `return strm.name`
        "Stream" => Ok(str_of(f(e, "name"))),
        "FunctionPrototype" => prototype(p, e),
        "FunctionDefinition" => (|| Ok(format!("{}{}", prototype(p, e)?, scope(p, e)?)))(),
        "Return" => p.print(&e.args()[0]).map(|s| format!("return {s}")),
        "CommaOperator" => p.print_args(e.args(), ", ").map(|s| format!("({s})")),
        "Label" => label(p, e),
        "goto" => Ok(format!("goto {}", str_of(f(f(e, "label"), "name")))),
        "PreIncrement" => p.print(&e.args()[0]).map(|s| format!("++({s})")),
        "PostIncrement" => p.print(&e.args()[0]).map(|s| format!("({s})++")),
        "PreDecrement" => p.print(&e.args()[0]).map(|s| format!("--({s})")),
        "PostDecrement" => p.print(&e.args()[0]).map(|s| format!("({s})--")),
        "struct" | "union" => structure(p, e),
        "BreakToken" => Ok("break".into()),
        "ContinueToken" => Ok("continue".into()),
        "For" => print_for(p, e),
        _ => return None,
    })
}

/// `C89CodePrinter._print_Type`: the type's mapping (else its name), with
/// its headers and macros recorded.
pub(super) fn print_type(p: &mut CodePrinter, t: &Expr) -> R<String> {
    if let Some(h) = lookup(&p.s.types.headers, t).cloned() {
        for x in h {
            State::add(&mut p.state.headers, &x);
        }
    }
    if let Some(m) = lookup(&p.s.types.macros, t).cloned() {
        for x in m {
            State::add(&mut p.state.macros, &x);
        }
    }
    match lookup(&p.s.types.mappings, t) {
        Some(s) => Ok(s.clone()),
        None => p.print(f(t, "name")),
    }
}

/// `C89CodePrinter._print_Declaration` of `Declaration(var)`.
fn declaration(p: &mut CodePrinter, var: &Expr) -> R<String> {
    let ty = f(var, "type");
    if codegen_class(ty) == Some(CodegenClass::Type) && text(f(ty, "name")) == Some("untyped") {
        return Err(PrintError::Value(
            "C does not support untyped variables".into(),
        ));
    }
    let val = f(var, "value").clone();
    let mut result = if codegen_class(var) == Some(CodegenClass::Pointer) {
        let vc = if has_attr(var, "value_const") {
            "const "
        } else {
            ""
        };
        let t = p.print(ty)?;
        let pc = if has_attr(var, "pointer_const") {
            " const"
        } else {
            ""
        };
        let r = if has_attr(var, "restrict") {
            "restrict "
        } else {
            ""
        };
        let s = p.print(f(var, "symbol"))?;
        format!("{vc}{t} *{pc} {r}{s}")
    } else {
        let vc = if has_attr(var, "value_const") {
            "const "
        } else {
            ""
        };
        let t = p.print(ty)?;
        let s = p.print(f(var, "symbol"))?;
        format!("{vc}{t} {s}")
    };
    if !is_none(&val) {
        result += &format!(" = {}", p.print(&val)?);
    }
    Ok(result)
}

/// `C89CodePrinter._print_Element`: `symbol[i][j]`, or the flat index
/// from the strides and offset.
fn element(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let (strides, offset) = (f(e, "strides"), f(e, "offset"));
    let indices = f(e, "indices").args().to_vec();
    let idxs = if is_none(strides) {
        if !is_none(offset) {
            return Err(PrintError::Value(
                "Expected strides when offset is given".into(),
            ));
        }
        let parts: R<Vec<String>> = indices.iter().map(|i| p.print(i)).collect();
        parts?.join("][")
    } else {
        let c = Context::global();
        // sum(i*s for i, s in zip(indices, strides)), from 0
        let mut g = c.zero();
        for (i, s) in indices.iter().zip(strides.args()) {
            g = c.add([g, c.mul([i.clone(), s.clone()])?])?;
        }
        if !is_none(offset) {
            g = c.add([g, offset.clone()])?;
        }
        p.print(&g)?
    };
    Ok(format!("{}[{idxs}]", p.print(f(e, "symbol"))?))
}

/// `C89CodePrinter._print_CodeBlock(expr)`: each statement ended by `;`.
fn code_block(p: &mut CodePrinter, block: &Expr) -> R<String> {
    let mut lines = vec![];
    for a in block.args() {
        let s = p.print(a)?;
        lines.push(p.statement(s)?);
    }
    Ok(lines.join("\n"))
}

/// `_print_Scope(expr)`: the body's code in braces.
fn scope(p: &mut CodePrinter, e: &Expr) -> R<String> {
    Ok(format!("{{\n{}\n}}", code_block(p, f(e, "body"))?))
}

/// `C89CodePrinter._print_Print`.
fn print_print(p: &mut CodePrinter, e: &Expr) -> R<String> {
    State::add(&mut p.state.headers, "stdio.h");
    let file = f(e, "file");
    let fs = f(e, "format_string");
    let fmt = if is_none(fs) {
        "%s\n".to_string()
    } else {
        p.print(fs)?
    };
    let pargs = p.print_args(f(e, "print_args").args(), ", ")?;
    if is_none(file) {
        Ok(format!("printf({fmt}, {pargs})"))
    } else {
        let out = p.print(file)?;
        Ok(format!("fprintf({out}, {fmt}, {pargs})"))
    }
}

/// `C89CodePrinter._print_FunctionPrototype`: `type name(declarations)`.
fn prototype(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let c = Context::global();
    let mut pars = vec![];
    for arg in f(e, "parameters").args() {
        let d = c.codegen(CodegenClass::Declaration, vec![arg.clone()]);
        pars.push(p.print(&d)?);
    }
    let rt = p.print(f(e, "return_type"))?;
    let name = p.print(f(e, "name"))?;
    Ok(format!("{rt} {name}({})", pars.join(", ")))
}

/// `C89CodePrinter._print_Label`.
fn label(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let name = str_of(f(e, "name"));
    let body = f(e, "body");
    if is_none(body) {
        return Ok(format!("{name}:"));
    }
    let code = code_block(p, body)?;
    if body.args().len() == 1 {
        return Ok(format!("{name}:\n{code}"));
    }
    Ok(format!("{name}:\n{{\n{code}\n}}"))
}

/// `C89CodePrinter._print_struct` (and `union`).
fn structure(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let keyword = codegen_class(e).map_or("struct", CodegenClass::name);
    let name = str_of(f(e, "name"));
    let mut lines = vec![];
    for d in f(e, "declarations").args() {
        lines.push(p.print(d)?);
    }
    lines.push(String::new());
    Ok(format!("{keyword} {name} {{\n{}}}", lines.join(";\n")))
}

/// The `(start, stop, step)` of a `For`'s iterable, which must be a
/// `Range`.
pub(super) fn range_args(e: &Expr) -> R<(Expr, Expr, Expr)> {
    let it = f(e, "iterable");
    match it.node() {
        Node::Compound(Compound::Range, a) if a.len() == 3 => {
            Ok((a[0].clone(), a[1].clone(), a[2].clone()))
        }
        _ => Err(PrintError::NotImplemented(
            "Only iterable currently supported is Range".into(),
        )),
    }
}

/// `C89CodePrinter._print_For`.
fn print_for(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let target = p.print(f(e, "target"))?;
    let (start, stop, step) = range_args(e)?;
    let body = p.print(f(e, "body"))?;
    let s = crate::display::to_str;
    Ok(format!(
        "for ({target} = {}; {target} < {}; {target} += {}) {{\n{body}\n}}",
        s(&start),
        s(&stop),
        s(&step)
    ))
}

/// `C89CodePrinter._declare_number_const(name, value)`: the declaration
/// of a `const` variable of the type `real` is an alias of.
pub(crate) fn declare_number_const(p: &mut CodePrinter, name: &str, value: &Expr) -> R<String> {
    let c = Context::global();
    let real = c.codegen_predefined_type("real").expect("real");
    let ty = p.s.types.alias(&real);
    let v = c
        .evalf(value, p.s.decimal_dig, &Default::default())
        .map_err(|err| PrintError::Value(format!("{err:?}")))?;
    let attrs = c.tuple(&[c.codegen(
        CodegenClass::Attribute,
        vec![
            c.codegen_string(CodegenClass::String, "value_const"),
            c.tuple(&[])?,
        ],
    )])?;
    let var = c.codegen(CodegenClass::Variable, vec![c.symbol(name), ty, v, attrs]);
    let d = declaration(p, &var)?;
    p.statement(d)
}
