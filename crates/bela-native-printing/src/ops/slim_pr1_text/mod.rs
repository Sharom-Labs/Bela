//! Code-printer text helpers. Runtime-sensitive conversions live here, not
//! in either language adapter; formatting itself lives in bela-printing.
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_code_printing::code::slim_pr1::{self, Indent};

pub fn free_form(c: &Ctx<'_>, printer: &Value) -> Result<bool> {
    let settings = attr::get(c, printer, "_settings")?;
    let format = slot::get_item(c, &settings, &Value::str("source_format"))?;
    match c.string_value(&format).as_deref() {
        Some("free") => Ok(true),
        Some("fixed") => Ok(false),
        _ => Err(bela_core::Error::InvalidArgument(format!(
            "Unknown source format: {}", c.host.to_str(&format)?
        )).into()),
    }
}

pub(super) fn lines(c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
    // Match the old PyO3 Vec<String> conversion, not list(value). In
    // particular generators/dicts are not sequences, str is rejected, and
    // __len__ runs (its exception is ignored) before __iter__.
    if c.string_value(value).is_some() {
        return Err(bela_core::Error::Type("Can't extract `str` to `Vec`".into()).into());
    }
    // Required generic protocol query is recorded in the PR1 combine notes;
    // the combine owner adds the Host hook, not this parallel unit.
    if !c.host.sequence_protocol(value)? {
        return Err(bela_core::Error::Type(format!(
            "'{}' object is not an instance of 'Sequence'", c.host.type_name(value)
        )).into());
    }
    let _ = c.host.sequence_len(value);
    // Extract one item at a time: don't run a later iterator callback before
    // diagnosing an invalid earlier line.
    let iterator = c.host.iterator(value)?;
    let mut lines = Vec::new();
    while let Some(line) = c.host.next_object(&iterator)? {
        lines.push(c.string(&line, "lines")?);
    }
    Ok(lines)
}

fn strings(lines: Vec<String>) -> Value {
    Value::List(lines.iter().map(|line| Value::str(line)).collect())
}

fn indent(c: &Ctx<'_>, value: &Value, style: Indent) -> Result<Value> {
    if let Some(text) = c.string_value(value) {
        let lines = text.split_inclusive('\n').map(str::to_string).collect();
        return Ok(Value::str(&slim_pr1::indent(style, lines).concat()));
    }
    Ok(strings(slim_pr1::indent(style, lines(c, value)?)))
}

fn indent_c(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    indent(c, &a.value(1), Indent::C)
}
fn indent_rust(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    indent(c, &a.value(1), Indent::Rust)
}
pub fn class_of(c: &Ctx<'_>, printer: &Value) -> Result<bela_code_printing::code::Class> {
    let kind = match attr::get(c, printer, "_bela_native") {
        Ok(value) => value,
        Err(error) if crate::exception_class(&error) == Some("AttributeError") => Value::None,
        Err(error) => return Err(error),
    };
    c.string_value(&kind).as_deref().and_then(slim_pr1::class_of)
        .ok_or_else(|| bela_core::Error::Type("not a code printer".into()).into())
}
fn indent_matlab(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let julia = class_of(c, &a.value(0))? == bela_code_printing::code::Class::Julia;
    indent(c, &a.value(1), Indent::Matlab { julia })
}
fn indent_fortran(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let free = free_form(c, &a.value(0))?;
    indent(c, &a.value(1), Indent::Fortran { free })
}

pub static C_INDENT: Op = Op::method(
    "C89CodePrinter.indent_code", "sympy.printing.c.C89CodePrinter.indent_code", "C89CodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_c,
).borrow_objects();
pub static GLSL_INDENT: Op = Op::method(
    "GLSLPrinter.indent_code", "sympy.printing.glsl.GLSLPrinter.indent_code", "GLSLPrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_c,
).borrow_objects();
pub static JS_INDENT: Op = Op::method(
    "JavascriptCodePrinter.indent_code", "sympy.printing.jscode.JavascriptCodePrinter.indent_code", "JavascriptCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_c,
).borrow_objects();
pub static R_INDENT: Op = Op::method(
    "RCodePrinter.indent_code", "sympy.printing.rcode.RCodePrinter.indent_code", "RCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_c,
).borrow_objects();
pub static RUST_INDENT: Op = Op::method(
    "RustCodePrinter.indent_code", "sympy.printing.rust.RustCodePrinter.indent_code", "RustCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_rust,
).borrow_objects();
pub static JULIA_INDENT: Op = Op::method(
    "JuliaCodePrinter.indent_code", "sympy.printing.julia.JuliaCodePrinter.indent_code", "JuliaCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_matlab,
).borrow_objects();
pub static OCTAVE_INDENT: Op = Op::method(
    "OctaveCodePrinter.indent_code", "sympy.printing.octave.OctaveCodePrinter.indent_code", "OctaveCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_matlab,
).borrow_objects();
pub static FORTRAN_INDENT: Op = Op::method(
    "FCodePrinter.indent_code", "sympy.printing.fortran.FCodePrinter.indent_code", "FCodePrinter",
    &[pos("self", Ty::Any), pos("code", Ty::Any)], Ty::Any, indent_fortran,
).borrow_objects();
pub static FORTRAN_WRAP: Op = Op::method(
    "FCodePrinter._wrap_fortran", "sympy.printing.fortran.FCodePrinter._wrap_fortran", "FCodePrinter",
    &[pos("self", Ty::Any), pos("lines", Ty::Any)], Ty::Any,
    |c, a| {
        let lines = lines(c, &a.value(1))?;
        Ok(strings(bela_code_printing::code::fortran::format::wrap_fortran(free_form(c, &a.value(0))?, lines)))
    },
).borrow_objects();
pub static FORTRAN_PAD: Op = Op::method(
    "FCodePrinter._pad_leading_columns", "sympy.printing.fortran.FCodePrinter._pad_leading_columns", "FCodePrinter",
    &[pos("self", Ty::Any), pos("lines", Ty::Any)], Ty::Any,
    |c, a| {
        let lines = lines(c, &a.value(1))?;
        Ok(strings(bela_code_printing::code::fortran::format::pad_leading_columns(free_form(c, &a.value(0))?, lines)))
    },
).borrow_objects();

pub static FORTRAN_LEAD: Op = Op::function(
    "_slim_pr1_fortran_lead", "sympy_bela._runtime._slim_pr1_fortran_lead",
    &[pos("printer", Ty::Any)], Ty::Any,
    |c, a| {
        let lead = bela_code_printing::code::fortran::format::lead(free_form(c, &a.value(0))?);
        Ok(Value::Dict(vec![
            (Value::str("code"), Value::str(lead.code)),
            (Value::str("cont"), Value::str(lead.cont)),
            (Value::str("comment"), Value::str(lead.comment)),
        ]))
    },
).borrow_objects();
pub static KNOWN_TABLES: Op = Op::function(
    "_slim_pr1_known_tables", "sympy_bela._runtime._slim_pr1_known_tables",
    &[pos("kind", Ty::Str)], Ty::Any,
    |c, a| {
        let (functions, constants) = slim_pr1::known_tables(&c.string(&a.value(0), "kind")?)?;
        let dict = |entries: Vec<(String, String)>| Value::Dict(entries.iter()
            .map(|(key, value)| (Value::str(key), Value::str(value))).collect());
        Ok(Value::Tuple(vec![dict(functions), dict(constants)]))
    },
);

crate::register_ops! {
    C_INDENT, GLSL_INDENT, JS_INDENT, R_INDENT, RUST_INDENT,
    JULIA_INDENT, OCTAVE_INDENT, FORTRAN_INDENT, FORTRAN_WRAP, FORTRAN_PAD,
    FORTRAN_LEAD, KNOWN_TABLES
}
