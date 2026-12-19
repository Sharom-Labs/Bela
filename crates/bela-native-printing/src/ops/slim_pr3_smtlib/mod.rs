//! SMTLibPrinter methods and its table codec, through the existing host protocol.
use super::slim_pr3_support::*;
use super::printing_smtlib_tier3::{Registry, mapping};
use crate::object::{attr, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
use bela_core::{Error, Expr};
use bela_core::display::StrHook;
use bela_printing::smtlib::{self as smt, SmtError, SmtlibPrinter, SmtlibSettings, SymbolTable, Table, TypeKey};

fn not_implemented(c: &Ctx<'_>, x: &Value) -> NativeError {
    let repr = c.host.repr(x).unwrap_or_default();
    let class = c.host.class_of(x).and_then(|v| c.host.repr(&v)).unwrap_or_default();
    Error::NotImplemented(format!("Cannot convert `{repr}` of type `{class}` to SMT.")).into()
}
pub struct PrinterState { registry: Registry, settings: SmtlibSettings, table: SymbolTable }
pub fn state(c: &Ctx<'_>, p: &Value) -> Result<PrinterState> {
    let mut reg = Registry::default();
    let precision = get(c, p, "_precision")?;
    let precision = if c.host.truthy(&precision)? { Some(c.index(&precision, "precision")?) } else { None };
    let mut types = Table::default();
    for (k, v) in mapping(c, &get(c, p, "_known_types")?)? { types.insert(reg.type_key(c, &k)?, as_string(c, &v)?); }
    let mut constants = Table::default();
    for (k, v) in mapping(c, &get(c, p, "_known_constants")?)? {
        if let Some(e) = c.host.native_expression(&k)? { constants.insert(e, if c.host.truthy(&v)? { as_string(c, &v)? } else { String::new() }); }
    }
    let mut functions = Table::default();
    for (k, v) in mapping(c, &get(c, p, "_known_functions")?)? { functions.insert(reg.key(c, &k)?, as_string(c, &v)?); }
    let raw_table = get(c, p, "symbol_table")?;
    let table = if c.host.same_object(&raw_table, &Value::None) { SymbolTable::default() } else { reg.table(c, &raw_table)? };
    Ok(PrinterState { registry: reg, settings: SmtlibSettings { precision, known_types: types, known_constants: constants, known_functions: functions }, table })
}
fn error(c: &Ctx<'_>, reg: &Registry, e: SmtError) -> NativeError {
    match e {
        SmtError::NotImplemented(e) => not_implemented(c, &Value::Expr(e)),
        SmtError::NoArgs(v) => {
            let name = reg.sym_value(c, &v).map(|v| c.host.type_name(&v)).unwrap_or_default();
            Error::Attribute(format!("'{name}' object has no attribute '__args__'")).into()
        }
        e => reg.error(c, e),
    }
}
pub fn print_native<'a>(c: &Ctx<'_>, printer: &Value, e: &Expr, level: i64, method: Option<&str>, hook: Option<StrHook<'a>>) -> Result<String> {
    print_state(c, state(c, printer)?, e, level, method, hook)
}
pub fn print_state<'a>(c: &Ctx<'_>, state: PrinterState, e: &Expr, level: i64, method: Option<&str>, hook: Option<StrHook<'a>>) -> Result<String> {
    let PrinterState { registry: reg, settings, table } = state;
    let mut p = SmtlibPrinter::new(settings, table);
    if let Some(hook) = hook { p.set_hook(hook); }
    p.print_at(e, level, method.is_some(), method).map_err(|e| error(c, &reg, e))
}
fn defaults(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    let types = dict(c)?;
    for (key, op) in smt::default_known_types().0 {
        let name = match key { TypeKey::Bool => "bool", TypeKey::Int => "int", TypeKey::Float => "float", TypeKey::Other(_) => unreachable!() };
        let class = c.host.module_value("builtins", name, Value::Class(name.into()))?;
        slot::set_item(c, &types, class, Value::str(&op))?;
    }
    let functions = dict(c)?;
    for (i, (name, op)) in smt::DEFAULT_FUNCTIONS.iter().enumerate() {
        let class = c.host.module_value("sympy", name, Value::Class((*name).into()))?;
        slot::set_item(c, &functions, class, Value::str(op))?;
        if i == 6 {
            for (p, op) in smt::DEFAULT_PREDICATES { slot::set_item(c, &functions, Value::Expr(c.core.predicate(*p)), Value::str(op))?; }
        }
    }
    let out = dict(c)?;
    for (key, value) in [("precision", Value::None), ("known_types", types), ("known_constants", dict(c)?), ("known_functions", functions)] {
        slot::set_item(c, &out, Value::str(key), value)?;
    }
    Ok(out)
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (printer, table) = (a.value(0), a.value(1));
    let table = if c.host.truthy(&table)? { table } else { dict(c)? };
    attr::set(c, &printer, "symbol_table", table)?;
    let settings = get(c, &printer, "_settings")?;
    attr::set(c, &printer, "_precision", item(c, &settings, &Value::str("precision"))?)?;
    for (name, key) in [("_known_types", "known_types"), ("_known_constants", "known_constants"), ("_known_functions", "known_functions")] {
        let d = dict(c)?;
        method(c, &d, "update", vec![item(c, &settings, &Value::str(key))?])?;
        attr::set(c, &printer, name, d.clone())?;
        if name != "_known_functions" {
            let iterator = c.host.iterator(&method(c, &d, "values", vec![])?)?;
            while let Some(v) = c.host.next_item(&iterator)? {
                if !smt::is_legal_name(&as_string(c, &v)?) { return Err(NativeError::raised(c, "builtins", "AssertionError", vec![])); }
            }
        }
    }
    Ok(Value::None)
}
pub fn checked_name(c: &Ctx<'_>, name: &str) -> Result<String> {
    if smt::is_legal_name(name) { Ok(name.to_owned()) }
    else { Err(NativeError::raised(c, "builtins", "AssertionError", vec![])) }
}
fn print_op(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let e = c.convert(&a.value(1))?;
    let level = c.index(&a.value(2), "level")?;
    let method = a.value(3);
    let method = if c.host.same_object(&method, &Value::None) { None } else { Some(c.string(&method, "method")?) };
    Ok(Value::str(&print_native(c, &a.value(0), &e, level, method.as_deref(), None)?))
}
fn legal(c: &Ctx<'_>, a: &Args) -> Result<Value> { Ok(Value::Bool(smt::is_legal_name(&text_arg(c, &a.value(0), "s")?))) }
fn sexpr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (p, op, args) = (a.value(0), text_arg(c, &a.value(1), "op")?, a.value(2));
    let iterator = c.host.iterator(&args)?;
    let mut parts = Vec::new();
    while let Some(x) = c.host.next_item(&iterator)? {
        parts.push(if instance(c, &x, "builtins", "str")? { as_string(c, &x)? } else { print(c, &p, &x)? });
    }
    Ok(Value::str(&format!("({op} {})", parts.join(" "))))
}
fn empty(c: &Ctx<'_>, a: &Args) -> Result<Value> { Err(not_implemented(c, &a.value(0))) }
pub static DEFAULTS: Op = Op::function("slim_pr3_smtlib_defaults", "sympy_bela._runtime.slim_pr3_smtlib_defaults", &[], Ty::Any, defaults);
pub static INIT: Op = Op::function("slim_pr3_smtlib_init", "sympy_bela._runtime.slim_pr3_smtlib_init", &[pos("printer", Ty::Any), pos("symbol_table", Ty::Any)], Ty::Any, init).borrow_objects();
pub static LEGAL: Op = Op::function("slim_pr3_smtlib_legal", "sympy_bela._runtime.slim_pr3_smtlib_legal", &[pos("s", Ty::Str)], Ty::Any, legal).borrow_objects();
pub static SEXPR: Op = Op::function("slim_pr3_smtlib_sexpr", "sympy_bela._runtime.slim_pr3_smtlib_sexpr", &[pos("printer", Ty::Any), pos("op", Ty::Str), pos("args", Ty::Any)], Ty::Str, sexpr).borrow_objects();
pub static EMPTY: Op = Op::function("slim_pr3_smtlib_empty", "sympy_bela._runtime.slim_pr3_smtlib_empty", &[pos("expr", Ty::Any)], Ty::Any, empty).borrow_objects();
pub static PRINT: Op = Op::function("slim_pr3_smtlib_print", "sympy_bela._runtime.slim_pr3_smtlib_print", &[pos("printer", Ty::Any), pos("expr", Ty::Any), pos("level", Ty::Int), pos("method", Ty::Any)], Ty::Str, print_op).borrow_objects();
crate::register_ops! { DEFAULTS, INIT, LEGAL, SEXPR, EMPTY, PRINT, }
