//! `FCodePrinter`'s methods for the codegen classes, and the `_fcode` of
//! the Fortran functions (`isign`, ..., `literal_dp`).
#[allow(unused_imports)]
use bela_codegen::prelude::*;

use super::super::settings::lookup;
use super::super::{CodePrinter, PrintError, R};
use super::{f, has_attr, is_none, str_of};
use crate::expr::{Context, Expr, Node};
use bela_codegen::CodegenClass;
use bela_codegen::codegen_class;
use bela_codegen::text;
use bela_codegen::types::attr_params;

pub(super) fn call(p: &mut CodePrinter, name: &str, e: &Expr) -> Option<R<String>> {
    Some(match name {
        "AugmentedAssignment" => (|| {
            let l = p.print(&e.args()[0])?;
            let op = codegen_class(e)
                .and_then(CodegenClass::binop)
                .unwrap_or_default();
            let r = p.print(&e.args()[1])?;
            p.statement(format!("{l} = {l} {op} {r}"))
        })(),
        "sum_" | "product_" => reduction(p, e),
        "Do" => print_do(p, e),
        "ImpliedDoLoop" => (|| {
            let step = f(e, "step");
            let mut s = format!(
                "({}, {} = {}, {}",
                p.print(f(e, "expr"))?,
                p.print(f(e, "counter"))?,
                p.print(f(e, "first"))?,
                p.print(f(e, "last"))?
            );
            if !step.is_one() {
                s += &format!(", {}", p.print(step)?);
            }
            Ok(s + ")")
        })(),
        "For" => (|| {
            let target = p.print(f(e, "target"))?;
            let (start, stop, step) = super::c::range_args(e)?;
            let body = p.print(f(e, "body"))?;
            let c = Context::global();
            let stop = c.sub(&stop, &c.one())?;
            let s = crate::display::to_str;
            Ok(format!(
                "do {target} = {}, {}, {}\n{body}\nend do",
                s(&start),
                s(&stop),
                s(&step)
            ))
        })(),
        "Type" => print_type(p, e),
        "Element" => (|| {
            let sym = p.print(f(e, "symbol"))?;
            let idxs = p.print_args(f(e, "indices").args(), ", ")?;
            Ok(format!("{sym}({idxs})"))
        })(),
        // str(ext)
        "Extent" => Ok(crate::display::to_str(e)),
        "Declaration" => declaration(p, f(e, "variable")),
        "While" => (|| {
            let c = p.print(f(e, "condition"))?;
            let b = p.print(f(e, "body"))?;
            Ok(format!("do while ({c})\n{b}\nend do"))
        })(),
        "GoTo" => goto(p, e),
        "Program" => (|| {
            let n = p.print(f(e, "name"))?;
            let b = p.print(f(e, "body"))?;
            Ok(format!("program {n}\n{b}\nend program\n"))
        })(),
        "Module" => (|| {
            let n = p.print(f(e, "name"))?;
            let d = p.print(f(e, "declarations"))?;
            let defs = p.print(f(e, "definitions"))?;
            Ok(format!(
                "module {n}\n{d}\n\ncontains\n\n{defs}\nend module\n"
            ))
        })(),
        // `strm.name == 'stdout'` compares a String with a str: never true.
        "Stream" => Ok(str_of(f(e, "name"))),
        "Print" => print_print(p, e),
        "Return" => (|| {
            let rn = p
                .result_name
                .clone()
                .unwrap_or_else(|| "sympy_result".into());
            Ok(format!("{rn} = {}", p.print(&e.args()[0])?))
        })(),
        "FortranReturn" => {
            // `if arg`: `none` is a true object.
            p.print(&e.args()[0]).map(|s| format!("return {s}"))
        }
        "FunctionPrototype" => (|| {
            let entity = format!("{} function ", p.print(f(e, "return_type"))?);
            let head = head(p, &entity, e)?;
            Ok(format!("interface\n{head}\nend function\nend interface"))
        })(),
        "FunctionDefinition" => function_definition(p, e),
        "Subroutine" => (|| {
            let head = head(p, "subroutine ", e)?;
            let body = p.print(f(e, "body"))?;
            Ok(format!("{head}\n{body}\nend subroutine\n"))
        })(),
        "SubroutineCall" => (|| {
            let n = p.print(f(e, "name"))?;
            let a = p.print_args(f(e, "subroutine_args").args(), ", ")?;
            Ok(format!("call {n}({a})"))
        })(),
        "use_rename" => (|| {
            let (a, b) = (p.print(&e.args()[0])?, p.print(&e.args()[1])?);
            Ok(format!("{a} => {b}"))
        })(),
        "use" => (|| {
            let mut r = format!("use {}", p.print(f(e, "namespace"))?);
            let rename = f(e, "rename");
            if !is_none(rename) {
                r += &format!(", {}", p.print_args(rename.args(), ", ")?);
            }
            let only = f(e, "only");
            if !is_none(only) {
                r += &format!(", only: {}", p.print_args(only.args(), ", ")?);
            }
            Ok(r)
        })(),
        "BreakToken" => Ok("exit".into()),
        "ContinueToken" => Ok("cycle".into()),
        "ArrayConstructor" => (|| {
            let items = p.print_args(f(e, "elements").args(), ", ")?;
            Ok(if p.s.fortran_standard >= 2003 {
                format!("[{items}]")
            } else {
                format!("(/{items}/)")
            })
        })(),
        _ => return None,
    })
}

/// `FCodePrinter._print_sum_` (and `product_`).
fn reduction(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let mut params = p.print(f(e, "array"))?;
    let dim = f(e, "dim");
    if !is_none(dim) {
        params += &format!(", {}", p.print(dim)?);
    }
    let mask = f(e, "mask");
    if !is_none(mask) {
        params += &format!(", mask={}", p.print(mask)?);
    }
    let name = codegen_class(e).map_or("sum_", CodegenClass::name);
    Ok(format!("{}({params})", name.trim_end_matches('_')))
}

/// `FCodePrinter._print_Do`.
fn print_do(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let concurrent = matches!(
        f(e, "concurrent").node(),
        Node::Special(crate::Special::True)
    );
    let step = f(e, "step");
    let mut s = format!(
        "do {}{} = {}, {}",
        if concurrent { "concurrent " } else { "" },
        p.print(f(e, "counter"))?,
        p.print(f(e, "first"))?,
        p.print(f(e, "last"))?
    );
    if !step.is_one() {
        s += &format!(", {}", p.print(step)?);
    }
    Ok(format!("{s}\n{}\nend do\n", p.print(f(e, "body"))?))
}

/// `FCodePrinter._print_Type`: the alias's mapping (else its name), with
/// its modules recorded.
fn print_type(p: &mut CodePrinter, t: &Expr) -> R<String> {
    let t = p.s.types.alias(t);
    if let Some(uses) = lookup(&p.s.types.modules, &t).cloned() {
        // `for k, v in module_uses`: iterating the dict unpacks its keys.
        for (k, _) in uses {
            let chars: Vec<char> = k.chars().collect();
            if chars.len() != 2 {
                return Err(PrintError::Value(format!(
                    "too many values to unpack (expected 2, got {})",
                    chars.len()
                )));
            }
            let (m, n) = (chars[0].to_string(), chars[1].to_string());
            if !p.state.module_uses.contains(&(m.clone(), n.clone())) {
                p.state.module_uses.push((m, n));
            }
        }
    }
    match lookup(&p.s.types.mappings, &t) {
        Some(s) => Ok(s.clone()),
        None => Ok(str_of(f(&t, "name"))),
    }
}

/// `FCodePrinter._print_Declaration` of `Declaration(var)`.
fn declaration(p: &mut CodePrinter, var: &Expr) -> R<String> {
    let val = f(var, "value").clone();
    let dim = attr_params(var, "dimension");
    let intents: Vec<bool> = ["intent_in", "intent_out", "intent_inout"]
        .iter()
        .map(|n| has_attr(var, n))
        .collect();
    let intent = match intents.iter().filter(|b| **b).count() {
        0 => String::new(),
        1 => {
            let i = intents.iter().position(|b| *b).expect("one");
            format!(", intent({})", ["in", "out", "inout"][i])
        }
        _ => {
            return Err(PrintError::Value(
                "Multiple intents specified for <sympy.printing.fortran.FCodePrinter>".into(),
            ));
        }
    };
    if codegen_class(var) == Some(CodegenClass::Pointer) {
        return Err(PrintError::NotImplemented(
            "Pointers are not available by default in Fortran.".into(),
        ));
    }
    if p.s.fortran_standard >= 90 {
        let t = p.print(f(var, "type"))?;
        let vc = if has_attr(var, "value_const") {
            ", parameter"
        } else {
            ""
        };
        let dim = match dim {
            Some(d) if !d.args().is_empty() => {
                format!(", dimension({})", p.print_args(d.args(), ", ")?)
            }
            _ => String::new(),
        };
        let alloc = if has_attr(var, "allocatable") {
            ", allocatable"
        } else {
            ""
        };
        let s = p.print(f(var, "symbol"))?;
        let mut result = format!("{t}{vc}{dim}{intent}{alloc} :: {s}");
        if !is_none(&val) {
            result += &format!(" = {}", p.print(&val)?);
        }
        return Ok(result);
    }
    // `value_const in var.attrs or val`: a value other than zero (`none`
    // being a true object).
    if has_attr(var, "value_const") || !val.is_zero() {
        return Err(PrintError::NotImplemented(
            "F77 init./parameter statem. req. multiple lines.".into(),
        ));
    }
    let t = p.print(f(var, "type"))?;
    let s = p.print(f(var, "symbol"))?;
    Ok(format!("{t} {s}"))
}

/// `FCodePrinter._print_GoTo`: a computed goto when there is an
/// expression (`none` counts as one, being a true object).
fn goto(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let expr = f(e, "expr");
    if !expr.is_zero() {
        let labels = p.print_args(f(e, "labels").args(), ", ")?;
        return Ok(format!("go to ({labels}), {}", p.print(expr)?));
    }
    let labels = f(e, "labels").args();
    if labels.len() != 1 {
        return Err(PrintError::Value(format!(
            "too many values to unpack (expected 1, got {})",
            labels.len()
        )));
    }
    Ok(format!("go to {}", p.print(&labels[0])?))
}

/// `FCodePrinter._print_Print`.
fn print_print(p: &mut CodePrinter, e: &Expr) -> R<String> {
    let iolist = p.print_args(f(e, "print_args").args(), ", ")?;
    let fs = f(e, "format_string");
    if is_none(fs) {
        return Ok(format!("print *, {iolist}"));
    }
    let file = f(e, "file");
    let out = match codegen_class(file) {
        Some(CodegenClass::Stream) => match text(f(file, "name")) {
            Some("stderr") => "0",
            Some("stdout") => "6",
            _ => "*",
        },
        _ => "*",
    };
    let fmt = p.print(fs)?;
    Ok(format!(
        "write({out}, fmt=\"{fmt}\", advance=\"no\"), {iolist}"
    ))
}

/// `FCodePrinter._head(entity, fp)`: the line opening a function or
/// subroutine and the declarations of its parameters.
fn head(p: &mut CodePrinter, entity: &str, fp: &Expr) -> R<String> {
    let bind = match attr_params(fp, "bind_C") {
        None => String::new(),
        Some(params) => match params.args().first() {
            Some(n) => format!(" bind(C, name=\"{}\")", str_of(n)),
            None => " bind(C)".into(),
        },
    };
    let name = p.print(f(fp, "name"))?;
    let params = f(fp, "parameters").args().to_vec();
    let mut names = vec![];
    for a in &params {
        names.push(p.print(f(a, "symbol"))?);
    }
    let c = Context::global();
    let mut decls = vec![];
    for a in &params {
        let d = c.codegen(CodegenClass::Declaration, vec![a.clone()]);
        decls.push(p.print(&d)?);
    }
    Ok(format!(
        "{entity}{name}({}){bind}\n{}",
        names.join(", "),
        decls.join("\n")
    ))
}

/// `FCodePrinter._print_FunctionDefinition`, `Return` assigning the
/// function's name.
fn function_definition(p: &mut CodePrinter, fd: &Expr) -> R<String> {
    let prefix = if has_attr(fd, "elemental") {
        "elemental "
    } else if has_attr(fd, "pure") {
        "pure "
    } else {
        ""
    };
    let entity = format!("{} function ", p.print(f(fd, "return_type"))?);
    let saved = p.result_name.replace(str_of(f(fd, "name")));
    let r = (|| {
        let head = head(p, &entity, fd)?;
        let body = p.print(f(fd, "body"))?;
        Ok(format!("{prefix}{head}\n{body}\nend function\n"))
    })();
    p.result_name = saved;
    r
}

/// `_literal._fcode`: the value with `_decimals` digits as a Fortran
/// literal (`1d0`, `-2.5e-3`).
fn literal(e: &Expr, c: CodegenClass) -> String {
    let (token, decimals) = match c {
        CodegenClass::LiteralSp => ("e", 9),
        _ => ("d", 17),
    };
    let v = e.args()[0].as_number().map_or(0.0, crate::Number::to_f64);
    // '%.{decimals}e' % self
    let s = format!("{v:.decimals$e}");
    let (mantissa, ex) = s.split_once('e').unwrap_or((&s, "0"));
    let mantissa = mantissa.trim_matches('0').trim_end_matches('.');
    let (sgn, num) = match ex.strip_prefix('-') {
        Some(n) => ("-", n),
        None => ("", ex.trim_start_matches('+')),
    };
    let num = num.trim_start_matches('0');
    format!(
        "{}{token}{sgn}{}",
        if mantissa.is_empty() { "0" } else { mantissa },
        if num.is_empty() { "0" } else { num }
    )
}

/// The `_fcode` of a Fortran function (`isign(x, y)`, ...): its name
/// applied to its arguments, if the standard has it; and of a literal.
pub(crate) fn ffunction(p: &mut CodePrinter, e: &Expr) -> Option<R<String>> {
    if let Some(c) = codegen_class(e).filter(|c| c.is_literal()) {
        return Some(Ok(literal(e, c)));
    }
    let Node::Func(func, args) = e.node() else {
        return None;
    };
    let required = func.fortran_standard()?;
    let name = func.name();
    Some((|| {
        if p.s.fortran_standard < required {
            return Err(PrintError::NotImplemented(format!(
                "{name} requires Fortran {required} or newer"
            )));
        }
        Ok(format!("{name}({})", p.print_args(args, ", ")?))
    })())
}
