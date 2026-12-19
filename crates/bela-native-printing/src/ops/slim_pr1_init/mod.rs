//! Code-printer initialization policy, after the host's Printer base setup.
//! Python class creation and cached runtime class-data allocation are adapters.
use crate::object::{attr, callable, dict, slot};
use super::slim_pr1_values::{dictionary, mutable_dict, empty_set, set_class};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
use crate::{Ctx, Result, Value};
use bela_code_printing::code::{Class, Known};
use bela_code_printing::code::classes::Family;
use super::slim_pr1_objects::optional_attr;

pub struct Seeds {
    pub words: Option<Value>,
    pub functions: Value,
    pub always: Value,
}
fn dcall(c: &Ctx<'_>, name: &str, args: Vec<Value>) -> Result<Value> {
    super::slim_pr1_values::dict_call(c, name, args)
}
fn checked_dict(c: &Ctx<'_>, value: Value) -> Result<Value> {
    if c.host.builtin_type_is(&value, "dict", false)? { return Ok(value); }
    Err(bela_core::Error::Type(format!("'{}' object is not an instance of 'dict'", c.host.type_name(&value))).into())
}
fn update(c: &Ctx<'_>, target: &Value, source: Value) -> Result<()> {
    dcall(c, "update", vec![target.clone(), checked_dict(c, source)?])?;
    Ok(())
}
fn put(c: &Ctx<'_>, target: &Value, key: &str, value: Value) -> Result<()> {
    dcall(c, "__setitem__", vec![target.clone(), Value::str(key), value])?;
    Ok(())
}
fn get(c: &Ctx<'_>, target: &Value, key: &str, default: Value) -> Result<Value> {
    super::slim_pr2_settings::plain(c, dcall(c, "get", vec![target.clone(), Value::str(key), default])?)
}
fn set_defaultdict(c: &Ctx<'_>) -> Result<Value> {
    let class = c.host.module_value("collections", "defaultdict", Value::None)?;
    if class.is_none() {
        return Ok(Value::Shared(dict::new_default(Value::Builtin("set")).object()));
    }
    c.host.call_kw_preserving(&class, vec![set_class(c)?], vec![])
}
fn strings_dict(c: &Ctx<'_>, values: Vec<(String, String)>) -> Result<Value> {
    dictionary(c, values.iter().map(|(key, value)| (Value::str(key), Value::str(value))).collect())
}
fn user_item(c: &Ctx<'_>, given: &Value, key: &str) -> Option<Value> {
    if given.is_none() { return None; }
    slot::get_item(c, given, &Value::str(key)).ok().filter(|v| !v.is_none())
}

pub fn entry(c: &Ctx<'_>, class: Class, value: Value, always: &Value) -> Result<Value> {
    if class != Class::Mathematica || c.host.builtin_type_is(&value, "list", false)? {
        return Ok(value);
    }
    // A fresh list, preserving the condition callable and name identities.
    c.host.list_value(&Value::List(vec![Value::Tuple(vec![always.clone(), value])]))
}
fn native_seeds(c: &Ctx<'_>, class: Class) -> Result<Seeds> {
    use std::sync::OnceLock;
    static ALWAYS_VALUE: OnceLock<Value> = OnceLock::new();
    let always = ALWAYS_VALUE.get_or_init(|| callable::bound(Value::None, &ALWAYS)).clone();
    let defaults = bela_code_printing::code::defaults(class);
    let words = if defaults.reserved_words.is_empty() { None } else {
        Some(Value::FrozenSet(defaults.reserved_words.iter().map(|word| Value::str(word)).collect()))
    };
    let functions = dictionary(c, vec![])?;
    for (name, value) in defaults.known_functions.iter() {
        if let Known::Name(value) = value {
            put(c, &functions, name, entry(c, class, Value::str(value), &always)?)?;
        }
    }
    Ok(Seeds { words, functions, always })
}

fn finish_simple(c: &Ctx<'_>, printer: &Value, class: Class, given: &Value, seeds: Option<Seeds>) -> Result<()> {
    let seeds = match seeds { Some(seeds) => seeds, None => native_seeds(c, class)? };
    if let Some(words) = seeds.words {
        let words = if c.host.exports_containers() {
            c.host.call_kw_preserving(&set_class(c)?, vec![words], vec![])?
        } else {
            Value::Shared(crate::object::set::from_iterable(c, crate::object::set::Flavor::Set, &words)?.object())
        };
        attr::set(c, printer, "reserved_words", words)?;
    }
    let functions = dcall(c, "copy", vec![seeds.functions])?;
    if class == Class::Rust {
        let class = c.host.class_of(printer)?;
        update(c, &functions, attr::get(c, &class, "_rust_conditional")?)?;
    }
    if let Some(user) = user_item(c, given, "user_functions") {
        let user = checked_dict(c, user)?;
        let iterator = c.host.builtin_dict_iterator(&user)?.expect("dictionary");
        while let Some(pair) = c.host.next_object(&iterator)? {
            let pair = c.host.tuple_items(&pair)?;
            let value = entry(c, class, pair[1].clone(), &seeds.always)?;
            dcall(c, "__setitem__", vec![functions.clone(), pair[0].clone(), value])?;
        }
    }
    attr::set(c, printer, "known_functions", functions)
}
fn finish_c(c: &Ctx<'_>, printer: &Value, given: &Value) -> Result<()> {
    let class = c.host.class_of(printer)?;
    let functions = dictionary(c, vec![])?;
    update(c, &functions, attr::get(c, &class, "_kf")?)?;
    if let Some(user) = user_item(c, given, "user_functions") { update(c, &functions, user)?; }
    attr::set(c, printer, "known_functions", functions)?;
    let dereference = empty_set(c)?;
    // Missing/errors in subscription are ignored, but None is not filtered:
    // the old adapter attempted to iterate an explicitly supplied None.
    if !given.is_none() && let Ok(values) = slot::get_item(c, given, &Value::str("dereference")) {
        let iterator = c.host.iterator(&values)?;
        while let Some(value) = c.host.next_object(&iterator)? { attr::call(c, &dereference, "add", vec![value])?; }
    }
    attr::set(c, printer, "_dereference", dereference)?;
    for name in ["headers", "libraries", "macros"] { attr::set(c, printer, name, empty_set(c)?)?; }
    Ok(())
}
fn finish_fortran(c: &Ctx<'_>, printer: &Value, given: &Value) -> Result<()> {
    let functions = dictionary(c, vec![])?;
    for (name, value) in bela_code_printing::code::fortran::known_functions() {
        if let Known::Name(value) = value { put(c, &functions, &name, Value::str(&value))?; }
    }
    if let Some(user) = user_item(c, given, "user_functions") { update(c, &functions, user)?; }
    attr::set(c, printer, "known_functions", functions)?;
    let settings = attr::get(c, printer, "_settings")?;
    let standard = slot::get_item(c, &settings, &Value::str("standard"))?;
    let number = c.host.index_integer(&standard).ok().and_then(|value| value.to_i64());
    if !number.is_some_and(|number| bela_code_printing::code::fortran::STANDARDS.contains(&number)) {
        return Err(bela_core::Error::InvalidArgument(format!("Unknown Fortran standard: {}", c.host.to_str(&standard)?)).into());
    }
    attr::set(c, printer, "module_uses", set_defaultdict(c)?)
}

pub fn finish(c: &Ctx<'_>, printer: &Value, class: Class, given: &Value, seeds: Option<Seeds>) -> Result<Option<Value>> {
    let source = attr::get(c, printer, "_settings")?;
    let promote = !c.host.exports_containers() && matches!(&source, Value::Dict(_));
    let settings = checked_dict(c, mutable_dict(c, source)?)?;
    if promote { attr::set(c, printer, "_settings", settings.clone())?; }
    if get(c, &settings, "strict", Value::None)?.is_none() {
        let human = get(c, &settings, "human", Value::Bool(true))?;
        put(c, &settings, "strict", Value::Bool(c.host.eq_bool(&human, true)?))?;
    }
    if !attr::has(c, printer, "reserved_words")? { attr::set(c, printer, "reserved_words", empty_set(c)?)?; }
    if bela_code_printing::code::language_and_printmethod(class).is_some() {
        return finish_simple(c, printer, class, given, seeds).map(|()| None);
    }
    if class.family() == Family::Fortran { return finish_fortran(c, printer, given).map(|()| None); }
    if class.family() == Family::C { return finish_c(c, printer, given).map(|()| None); }
    if !bela_code_printing::code::python::is_python(class) { return Ok(None); }
    let standard = get(c, &settings, "standard", Value::None)?;
    let standard = if standard.is_none() { "python3".to_string() } else { c.string(&standard, "standard")? };
    bela_code_printing::code::slim_pr1::validate_python_standard(&standard)?;
    attr::set(c, printer, "standard", Value::str(&standard))?;
    attr::set(c, printer, "module_imports", set_defaultdict(c)?)?;
    let user = |key: &str| -> Option<Value> {
        if given.is_none() { None } else {
            attr::call(c, given, "get", vec![Value::str(key)]).ok().filter(|value| !super::slim_pr2_settings::nil(c, &value))
        }
    };
    let class_value = c.host.class_of(printer)?;
    let functions = dictionary(c, vec![])?;
    if matches!(class, Class::NumPy | Class::SciPy | Class::CuPy | Class::Jax) {
        update(c, &functions, strings_dict(c, bela_code_printing::code::python::tables::instance_functions(Class::Python))?)?;
    }
    update(c, &functions, attr::get(c, &class_value, "_kf")?)?;
    if let Some(user) = user("user_functions") { update(c, &functions, user)?; }
    attr::set(c, printer, "known_functions", functions)?;
    let constants = dictionary(c, vec![])?;
    update(c, &constants, attr::get(c, &class_value, "_kc")?)?;
    if let Some(user) = user("user_constants") { update(c, &constants, user)?; }
    attr::set(c, printer, "known_constants", constants)?;
    Ok(matches!(class, Class::Tensorflow | Class::Torch).then_some(settings))
}

pub fn tensor_fields(c: &Ctx<'_>, printer: &Value, class: Class, settings: &Value) -> Result<Option<(&'static str, Value)>> {
    let key = match class { Class::Tensorflow => "tensorflow_version", Class::Torch => "torch_version", _ => return Ok(None) };
    let version = get(c, settings, key, Value::None)?;
    if class == Class::Torch {
        attr::set(c, printer, "requires_grad", get(c, settings, "requires_grad", Value::None)?)?;
        attr::set(c, printer, "dtype", get(c, settings, "dtype", Value::None)?)?;
    }
    Ok(Some((key, version)))
}

fn marker(c: &Ctx<'_>) -> Result<Value> {
    if c.host.exports_containers() { c.host.list_value(&Value::List(vec![])) } else {
        Ok(Value::Shared(crate::object::list::new(vec![]).object()))
    }
}
fn lookup(c: &Ctx<'_>, mapping: &Value, name: &str) -> Result<Option<Value>> {
    let missing = marker(c)?;
    let value = get(c, mapping, name, missing.clone())?;
    Ok((!c.host.same_object(&value, &missing)).then_some(value))
}

/// The constructors consume these entries from the caller's actual dict,
/// before Printer.__init__ sees it. Dict-subclass overrides are bypassed.
pub fn prepare(c: &Ctx<'_>, printer: &Value, class: Class, given: &Value) -> Result<()> {
    if !matches!(class.family(), Family::C | Family::Fortran) { return Ok(()); }
    let given = if c.host.builtin_type_is(given, "dict", false)? { Some(given) } else { None };
    if class.family() == Family::Fortran {
        attr::set(c, printer, "mangled_symbols", dictionary(c, vec![])?)?;
        attr::set(c, printer, "used_name", c.host.list_value(&Value::List(vec![]))?)?;
    } else if super::slim_pr2_settings::nil(c, &attr::get(c, printer, "math_macros")?) {
        let macros = match given.map(|given| lookup(c, given, "math_macros")).transpose()?.flatten() {
            Some(value) => {
                dcall(c, "__delitem__", vec![given.expect("given").clone(), Value::str("math_macros")])?;
                value
            }
            None => dictionary(c, bela_code_printing::code::c::tables::math_macros().into_iter()
                .map(|(key, value)| (Value::Expr(key), Value::str(&value))).collect())?,
        };
        attr::set(c, printer, "math_macros", macros)?;
    }
    for name in bela_code_printing::code::slim_pr1::type_table_names(class) {
        let target = dictionary(c, vec![])?;
        let class_value = c.host.class_of(printer)?;
        if let Some(table) = optional_attr(c, &class_value, name)?
            && c.host.builtin_type_is(&table, "dict", false)? { update(c, &target, table)?; }
        if let Some(given) = given && let Some(value) = lookup(c, given, name)? {
            dcall(c, "__delitem__", vec![given.clone(), Value::str(name)])?;
            let items = attr::call(c, &value, "items", vec![])?;
            let iterator = c.host.iterator(&items)?;
            while let Some(pair) = c.host.next_object(&iterator)? {
                let pair = super::slim_pr1_callbacks::fixed_tuple(c, &pair, 2)?;
                dcall(c, "__setitem__", vec![target.clone(), pair[0].clone(), pair[1].clone()])?;
            }
        }
        attr::set(c, printer, name, target)?;
    }
    Ok(())
}

pub static PREPARE: Op = Op::function(
    "_slim_pr1_init_prepare", "sympy_bela._runtime._slim_pr1_init_prepare",
    &[pos("printer", Ty::Any), opt("settings", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let printer = a.value(0);
        let class = super::slim_pr1_text::class_of(c, &printer)?;
        let given = mutable_dict(c, a.value(1))?;
        prepare(c, &printer, class, &given)?;
        Ok(given)
    },
).borrow_objects();

pub static FINISH: Op = Op::function(
    "_slim_pr1_init_finish", "sympy_bela._runtime._slim_pr1_init_finish",
    &[pos("printer", Ty::Any), opt("settings", Ty::Any, Lit::None)], Ty::Any,
    |c, a| {
        let printer = a.value(0);
        let class = super::slim_pr1_text::class_of(c, &printer)?;
        if let Some(settings) = finish(c, &printer, class, &a.value(1), None)?
            && let Some((key, version)) = tensor_fields(c, &printer, class, &settings)? { attr::set(c, &printer, key, version)?; }
        Ok(Value::None)
    },
).borrow_objects();
static ALWAYS: Op = Op::function(
    "_slim_pr1_always", "sympy_bela._runtime._slim_pr1_always",
    &[varargs("args", Ty::Any)], Ty::Truthy, |_, _| Ok(Value::Bool(true)),
);
crate::register_ops! { PREPARE, FINISH, ALWAYS }
