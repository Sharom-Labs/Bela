//! Runtime settings converted once for both frontends. Collection memoization
//! retains the former adapter's equality callbacks and snapshot timing.
use std::collections::HashMap;
use std::sync::Mutex;
use crate::object::{attr, slot};
use crate::{Args, Ctx, Result, Value};
use crate::op::{Op, Ty, pos};
use bela_core::Expr;
use bela_code_printing::code::{Class, CodeSettings, Known};
use bela_code_printing::code::classes::Family;
use bela_code_printing::code::settings::{Shared, TypeMap, update};
use super::slim_pr1_objects::optional_attr;

type Slots<T> = Mutex<Option<HashMap<(bool, Class, &'static str), (Value, T)>>>;
struct Memo<T>(Slots<T>);
impl<T: Clone> Memo<T> {
    const fn new() -> Self { Self(Mutex::new(None)) }
    fn get(&self, c: &Ctx<'_>, class: Class, name: &'static str, table: &Value,
        convert: impl FnOnce() -> Result<T>) -> Result<T>
    {
        // The generic builtin queries/snapshot codec are requested in the
        // combine notes. No Host/PyHost declaration is edited by this unit.
        if !c.host.builtin_type_is(table, "dict", true)?
            && !c.host.builtin_type_is(table, "set", true)?
        {
            return convert();
        }
        // A native-only caller cannot compare a retained Python snapshot.
        let key = (c.host.exports_containers(), class, name);
        let last = self.0.lock().unwrap_or_else(|e| e.into_inner())
            .as_ref().and_then(|slots| slots.get(&key).cloned());
        // Never retain a lock across equality, conversion or snapshot calls.
        if let Some((seen, value)) = last && c.host.eq(&seen, table)? { return Ok(value); }
        let value = convert()?;
        let snapshot = c.host.builtin_collection_snapshot(table)?;
        let displaced = {
            let mut slots = self.0.lock().unwrap_or_else(|e| e.into_inner());
            slots.get_or_insert_with(HashMap::new).insert(key, (snapshot, value.clone()))
        };
        // Releasing a retained snapshot can run a runtime finalizer.
        drop(displaced);
        Ok(value)
    }
}

static KNOWN: Memo<Shared<(String, Known)>> = Memo::new();
static CONSTANTS: Memo<Shared<(String, String)>> = Memo::new();
static WORDS: Memo<Shared<String>> = Memo::new();
static MACROS: Memo<Shared<(Expr, String)>> = Memo::new();
static EXPRS: Memo<Option<TypeMap<Expr>>> = Memo::new();
static STRINGS: Memo<Option<TypeMap<String>>> = Memo::new();

fn get(c: &Ctx<'_>, mapping: &Value, key: &str) -> Result<Option<Value>> {
    let value = super::slim_pr1_values::dict_call(c, "get",
        vec![mapping.clone(), Value::str(key)])?;
    Ok((!super::slim_pr2_settings::nil(c, &value)).then_some(value))
}
fn text(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match c.string_value(value) { Some(text) => Ok(text), None => c.host.to_str(value) }
}
fn integer(c: &Ctx<'_>, value: &Value) -> Result<i64> {
    c.host.index_integer(value)?.to_i64().ok_or_else(||
        bela_core::Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn each(c: &Ctx<'_>, value: &Value, mut f: impl FnMut(Value) -> Result<()>) -> Result<()> {
    let iterator = c.host.iterator(value)?;
    while let Some(value) = c.host.next_object(&iterator)? { f(value)?; }
    Ok(())
}
fn read_table<T>(c: &Ctx<'_>, value: &Value, convert: impl Fn(&Value) -> Result<T>) -> Result<Option<TypeMap<T>>> {
    let Some(iterator) = c.host.builtin_dict_iterator(value)? else { return Ok(None); };
    let mut out = Vec::new();
    while let Some(pair) = c.host.next_object(&iterator)? {
        let pair = c.host.tuple_items(&pair)?;
        let Ok(key) = c.host.convert(c.core, &pair[0]) else { continue; };
        out.push((key, convert(&pair[1])?));
    }
    Ok(Some(out))
}
fn read<T>(c: &Ctx<'_>, printer: &Value, name: &str,
    convert: impl Fn(&Value) -> Result<T>) -> Result<Option<TypeMap<T>>>
{
    let Some(value) = optional_attr(c, printer, name)? else { return Ok(None); };
    read_table(c, &value, convert)
}
fn read_memo<T: Clone>(c: &Ctx<'_>, memo: &Memo<Option<TypeMap<T>>>, class: Class,
    printer: &Value, name: &'static str, convert: impl Fn(&Value) -> Result<T>) -> Result<Option<TypeMap<T>>>
{
    let Some(value) = optional_attr(c, printer, name)? else { return Ok(None); };
    memo.get(c, class, name, &value, || read_table(c, &value, convert))
}
fn str_list(c: &Ctx<'_>, value: &Value) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if !super::slim_pr2_settings::nil(c, &value) { each(c, value, |value| { out.push(text(c, &value)?); Ok(()) })?; }
    Ok(out)
}
fn types(c: &Ctx<'_>, printer: &Value, class: Class, settings: &mut CodeSettings) -> Result<()> {
    let t = &mut settings.types;
    if let Some(aliases) = read_memo(c, &EXPRS, class, printer, "type_aliases", |value| c.host.convert(c.core, value))? {
        t.aliases.clear(); update(&mut t.aliases, aliases);
    }
    if let Some(mappings) = read_memo(c, &STRINGS, class, printer, "type_mappings", |value| text(c, value))? {
        t.mappings = mappings;
    }
    if class != Class::Fortran {
        if let Some(headers) = read(c, printer, "type_headers", |value| str_list(c, value))? { t.headers = headers; }
        if let Some(macros) = read(c, printer, "type_macros", |value| str_list(c, value))? { t.macros = macros; }
        if let Some(suffixes) = read_memo(c, &STRINGS, class, printer, "type_func_suffixes", |value| text(c, value))? {
            t.func_suffixes = suffixes;
        }
        if let Some(suffixes) = read_memo(c, &STRINGS, class, printer, "type_literal_suffixes", |value| text(c, value))? {
            t.literal_suffixes = suffixes;
        }
        if let Some(suffixes) = read_memo(c, &STRINGS, class, printer, "type_math_macro_suffixes", |value| text(c, value))? {
            t.math_macro_suffixes = suffixes;
        }
        bela_code_printing::code::codegen::types::apply_real(settings);
    }
    Ok(())
}

pub fn code_settings(c: &Ctx<'_>, printer: &Value, class: Class) -> Result<CodeSettings> {
    let mut settings = bela_code_printing::code::defaults(class);
    let source = attr::get(c, printer, "_settings")?;
    if !c.host.builtin_type_is(&source, "dict", false)? {
        return Err(bela_core::Error::Type(format!("'{}' object is not an instance of 'dict'", c.host.type_name(&source))).into());
    }
    if let Some(order) = get(c, &source, "order")? {
        settings.order = bela_code_printing::code::slim_pr1::print_order(Some(&c.string(&order, "order")?))?;
    }
    settings.full_prec = match get(c, &source, "full_prec")? {
        Some(value) if c.host.builtin_type_is(&value, "bool", false)? => Some(c.host.truthy(&value)?),
        _ => None,
    };
    if let Some(value) = get(c, &source, "precision")? { settings.precision = integer(c, &value)?; }
    let flag = |name: &str, default: bool| -> Result<bool> {
        match get(c, &source, name)? { Some(value) => c.host.truthy(&value), None => Ok(default) }
    };
    settings.inline = flag("inline", false)?;
    settings.human = flag("human", true)?;
    settings.strict = flag("strict", false)?;
    settings.allow_unknown_functions = flag("allow_unknown_functions", false)?;
    settings.error_on_reserved = flag("error_on_reserved", false)?;
    settings.fully_qualified_modules = flag("fully_qualified_modules", true)?;
    settings.contract = flag("contract", true)?;
    if let Some(value) = get(c, &source, "reserved_word_suffix")? { settings.reserved_word_suffix = c.host.to_str(&value)?; }
    if let Some(value) = get(c, &source, "dereference")? {
        let iterator = c.host.iterator(&value)?;
        loop {
            match c.host.next_object(&iterator) {
                Ok(Some(value)) => if let Ok(value) = c.host.convert(c.core, &value) { settings.dereference.push(value); },
                Ok(None) => break,
                Err(_) => continue,
            }
        }
    }
    settings.known_functions = match optional_attr(c, printer, "known_functions")? {
        Some(value) => KNOWN.get(c, class, "known_functions", &value, || {
            let Some(iterator) = c.host.builtin_dict_iterator(&value)? else { return Ok(Shared::default()); };
            let mut out = Vec::new();
            while let Some(pair) = c.host.next_object(&iterator)? {
                let pair = c.host.tuple_items(&pair)?;
                let key = c.string(&pair[0], "key")?;
                let value = if c.host.builtin_type_is(&pair[1], "str", false)? {
                    Known::Name(c.string(&pair[1], "name")?)
                } else { Known::Conditional };
                out.push((key, value));
            }
            Ok(out.into())
        })?,
        None => Shared::default(),
    };
    if let Some(value) = optional_attr(c, printer, "known_constants")?
        && c.host.builtin_type_is(&value, "dict", false)?
    {
        settings.known_constants = CONSTANTS.get(c, class, "known_constants", &value, || {
            let iterator = c.host.builtin_dict_iterator(&value)?.expect("dictionary");
            let mut out = Vec::new();
            while let Some(pair) = c.host.next_object(&iterator)? {
                let pair = c.host.tuple_items(&pair)?;
                out.push((c.string(&pair[0], "key")?, c.host.to_str(&pair[1])?));
            }
            Ok(out.into())
        })?;
    }
    if let Some(value) = optional_attr(c, printer, "reserved_words")? {
        settings.reserved_words = WORDS.get(c, class, "reserved_words", &value, || {
            let iterator = c.host.iterator(&value)?;
            let mut words = Vec::new();
            loop {
                match c.host.next_object(&iterator) {
                    Ok(Some(value)) => if let Ok(word) = c.string(&value, "word") { words.push(word); },
                    Ok(None) => break,
                    Err(_) => continue,
                }
            }
            Ok(words.into())
        })?;
    }
    if class == Class::Glsl {
        // The old adapter used subscription with every error ignored, rather
        // than dict.get; do not replace these probes with the helper above.
        let get = |name: &str| slot::get_item(c, &source, &Value::str(name)).ok();
        let flag = |name: &str, default: bool| -> Result<bool> {
            match get(name) { Some(value) => c.host.truthy(&value), None => Ok(default) }
        };
        let g = &mut settings.glsl;
        g.use_operators = flag("use_operators", true)?;
        g.mat_nested = flag("mat_nested", false)?;
        g.mat_transpose = flag("mat_transpose", false)?;
        g.glsl_types = flag("glsl_types", true)?;
        if let Some(value) = get("mat_separator") { g.mat_separator = c.host.to_str(&value)?; }
        if let Some(value) = get("array_type") { g.array_type = c.host.to_str(&value)?; }
        if let Some(value) = get("zero") {
            g.zero = if c.host.builtin_type_is(&value, "int", false)? {
                bela_core::display::strings::py_float_repr(c.host.float(&value)?)
            } else { c.host.to_str(&value)? };
        }
    }
    let version_key = match class { Class::Tensorflow => Some("tensorflow_version"), Class::Torch => Some("torch_version"), _ => None };
    if let Some(key) = version_key {
        settings.tensor.version = match optional_attr(c, printer, key)? {
            Some(value) if c.host.truthy(&value)? => Some(c.host.to_str(&value)?), _ => None,
        };
        if class == Class::Torch {
            if let Some(value) = optional_attr(c, printer, "requires_grad")? { settings.tensor.requires_grad = c.host.truthy(&value)?; }
            if let Some(value) = optional_attr(c, printer, "dtype")? { settings.tensor.dtype = c.host.to_str(&value)?; }
        }
    }
    if class.family() == Family::Fortran {
        types(c, printer, Class::Fortran, &mut settings)?;
        let source = attr::get(c, printer, "_settings")?;
        settings.free_form = super::slim_pr1_text::free_form(c, printer)?;
        if let Ok(value) = slot::get_item(c, &source, &Value::str("standard"))
            && let Ok(value) = integer(c, &value) { settings.fortran_standard = value; }
        if let Ok(value) = slot::get_item(c, &source, &Value::str("name_mangling")) { settings.name_mangling = c.host.eq_bool(&value, true)?; }
    }
    if class.family() == Family::C {
        types(c, printer, Class::C89, &mut settings)?;
        if let Some(value) = optional_attr(c, printer, "_ns")? { settings.ns = c.host.to_str(&value)?; }
        if let Some(value) = optional_attr(c, printer, "standard")? { settings.standard = c.host.to_str(&value)?; }
        if let Some(value) = optional_attr(c, printer, "math_macros")?
            && c.host.builtin_type_is(&value, "dict", false)?
        {
            settings.math_macros = MACROS.get(c, Class::C89, "math_macros", &value, || {
                let iterator = c.host.builtin_dict_iterator(&value)?.expect("dictionary");
                let mut out = Vec::new();
                while let Some(pair) = c.host.next_object(&iterator)? {
                    let pair = c.host.tuple_items(&pair)?;
                    if let Ok(key) = c.host.convert(c.core, &pair[0])
                        && let Ok(value) = c.host.to_str(&pair[1]) { out.push((key, value)); }
                }
                Ok(out.into())
            })?;
        }
    }
    if let Some(value) = optional_attr(c, printer, "language")? { settings.language = c.host.to_str(&value)?; }
    Ok(settings)
}

fn helper(c: &Ctx<'_>, a: &Args, method: &str) -> Result<Value> {
    use bela_code_printing::code::{CodePrinter, PrintError};
    let printer = a.value(0);
    let class = super::slim_pr1_text::class_of(c, &printer)?;
    let settings = code_settings(c, &printer, class)?;
    let mut engine = CodePrinter::new(class, settings);
    let arg = a.value(1);
    let result = match method {
        "statement" => engine.statement(c.host.to_str(&arg)?).map(|s| Value::str(&s)),
        "comment" => engine.comment(&c.host.to_str(&arg)?).map(|s| Value::str(&s)),
        _ => engine.format_lines_list(super::slim_pr1_text::lines(c, &arg)?)
            .map(|lines| Value::List(lines.iter().map(|line| Value::str(line)).collect())),
    };
    // These three engine methods only fail with NotImplemented. Keep the
    // complete error, rather than stringify a potentially foreign exception.
    result.map_err(|error| match error {
        PrintError::NotImplemented(message) => bela_core::Error::NotImplemented(message).into(),
        PrintError::Other(error) => error.into(),
        _ => bela_core::Error::Unsupported("unexpected code layout error".into()).into(),
    })
}

pub static STATEMENT: Op = Op::method(
    "CodePrinter._get_statement", "sympy.printing.codeprinter.CodePrinter._get_statement", "CodePrinter",
    &[pos("self", Ty::Any), pos("codestring", Ty::Any)], Ty::Str,
    |c, a| helper(c, a, "statement"),
).borrow_objects();
pub static COMMENT: Op = Op::method(
    "CodePrinter._get_comment", "sympy.printing.codeprinter.CodePrinter._get_comment", "CodePrinter",
    &[pos("self", Ty::Any), pos("text", Ty::Any)], Ty::Str,
    |c, a| helper(c, a, "comment"),
).borrow_objects();
pub static FORMAT: Op = Op::method(
    "CodePrinter._format_code", "sympy.printing.codeprinter.CodePrinter._format_code", "CodePrinter",
    &[pos("self", Ty::Any), pos("lines", Ty::Any)], Ty::Any,
    |c, a| helper(c, a, "format"),
).borrow_objects();

crate::register_ops! { STATEMENT, COMMENT, FORMAT }
