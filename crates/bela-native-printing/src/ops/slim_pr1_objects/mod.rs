//! Host-bound code-printer algorithms through the generic object protocol.
//! Keep callbacks interleaved with attribute/subscription operations exactly
//! as in the former adapter; never eagerly collect a caller's iterator.
use crate::object::{attr, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Ctx, NativeError, Result, Value};
use bela_code_printing::code::slim_pr1::{self, ObjectMethod};

pub fn optional_attr(c: &Ctx<'_>, object: &Value, name: &str) -> Result<Option<Value>> {
    match attr::get(c, object, name) {
        Ok(value) => Ok(Some(value)),
        Err(error) if crate::exception_class(&error) == Some("AttributeError") => Ok(None),
        Err(error) => Err(error),
    }
}

pub fn module_format(c: &Ctx<'_>, printer: &Value, fqn: &str, register: bool) -> Result<String> {
    let parts: Vec<&str> = fqn.split('.').collect();
    if register && parts.len() > 1
        && let Some(imports) = optional_attr(c, printer, "module_imports")?
    {
        let module = Value::str(&parts[..parts.len() - 1].join("."));
        let names = slot::get_item(c, &imports, &module)?;
        attr::call(c, &names, "add", vec![Value::str(parts[parts.len() - 1])])?;
    }
    let settings = attr::get(c, printer, "_settings")?;
    if !c.host.instance_of(&settings, &Value::Class("builtins.dict".into()))? {
        return Err(bela_core::Error::Type(format!(
            "'{}' object is not an instance of 'dict'", c.host.type_name(&settings)
        )).into());
    }
    // PyDict::get_item did not invoke a dict subclass's __getitem__ or
    // __missing__. An explicit builtin get retains that policy.
    let full = super::slim_pr1_values::dict_call(c, "get",
        vec![settings, Value::str("fully_qualified_modules"), Value::Bool(true)])?;
    Ok(slim_pr1::module_name(fqn, c.host.truthy(&full)?))
}

fn print(c: &Ctx<'_>, printer: &Value, object: &Value) -> Result<String> {
    let result = attr::call(c, printer, "_print", vec![object.clone()])?;
    match c.string_value(&result) {
        Some(text) => Ok(text),
        None => c.host.to_str(&result),
    }
}
fn np(c: &Ctx<'_>, printer: &Value, name: &str) -> Result<String> {
    let class = super::slim_pr1_text::class_of(c, printer)?;
    let module = bela_code_printing::code::python::numpy_module(class);
    module_format(c, printer, &format!("{module}.{name}"), true)
}
fn known(c: &Ctx<'_>, printer: &Value, object: &Value) -> Result<Value> {
    let functions = attr::get(c, printer, "known_functions")?;
    attr::call(c, &functions, "get", vec![Value::str(&c.host.type_name(object))])
}

pub fn call(c: &Ctx<'_>, method: ObjectMethod, printer: &Value, object: &Value) -> Result<String> {
    use ObjectMethod::*;
    match method {
        Blacklisted => Err(bela_core::Error::Type(format!(
            "numexpr cannot be used with {}", c.host.type_name(object)
        )).into()),
        ForwardMatrix => {
            let value = attr::call(c, printer, "_print_MatrixBase", vec![object.clone()])?;
            match c.string_value(&value) {
                Some(text) => Ok(text),
                None => c.host.to_str(&value),
            }
        }
        AsImmutable => {
            let immutable = attr::call(c, object, "as_immutable", vec![])?;
            print(c, printer, &immutable)
        }
        PythonMatrix => {
            let name = c.host.type_name(object).to_string();
            let function = known(c, printer, object)?;
            let function = if function.is_none() { name } else { c.host.to_str(&function)? };
            let rows = attr::call(c, object, "tolist", vec![])?;
            Ok(format!("{function}({})", print(c, printer, &rows)?))
        }
        NumpyMatrix => {
            let shape = attr::get(c, object, "shape")?;
            if slot::contains(c, &shape, &Value::int(0))? {
                return Ok(format!("{}({})", np(c, printer, "zeros")?, print(c, printer, &shape)?));
            }
            let known = known(c, printer, object)?;
            let function = if known.is_none() { np(c, printer, "array")? } else { c.host.to_str(&known)? };
            let rows = attr::call(c, object, "tolist", vec![])?;
            Ok(format!("{function}({})", print(c, printer, &rows)?))
        }
        NumpyArray => {
            let rank = attr::call(c, object, "rank", vec![])?;
            // This was an i64 extraction, not a symbolic equality/truth test.
            let rank = c.host.index_integer(&rank)?.to_i64().ok_or_else(||
                bela_core::Error::Overflow("Python int too large to convert to C long".into()))?;
            if rank == 0 {
                let item = slot::get_item(c, object, &Value::Tuple(vec![]))?;
                return Ok(format!("{}({})", np(c, printer, "array")?, print(c, printer, &item)?));
            }
            let shape = attr::get(c, object, "shape")?;
            if slot::contains(c, &shape, &Value::int(0))? {
                return Ok(format!("{}({})", np(c, printer, "zeros")?, print(c, printer, &shape)?));
            }
            let rows = attr::call(c, object, "tolist", vec![])?;
            Ok(format!("{}({})", np(c, printer, "array")?, print(c, printer, &rows)?))
        }
        NumpySeq => {
            let iterator = c.host.iterator(object)?;
            let mut parts = Vec::new();
            while let Some(item) = c.host.next_object(&iterator)? {
                parts.push(print(c, printer, &item)?);
            }
            Ok(format!("({},)", parts.join(", ")))
        }
        NotSupported => {
            let settings = attr::get(c, printer, "_settings")?;
            let strict = match slot::get_item(c, &settings, &Value::str("strict")) {
                Ok(value) => c.host.truthy(&value)?,
                Err(_) => false,
            };
            if strict {
                let message = format!(
                    "Unsupported by {}: {}\nSet the printer option 'strict' to False in order to generate partially printed code.",
                    c.host.type_repr(printer), c.host.type_repr(object)
                );
                return Err(NativeError::raised(c, "sympy.printing.codeprinter",
                    "PrintMethodNotImplementedError", vec![Value::str(&message)]));
            }
            if let Some(unsupported) = optional_attr(c, printer, "_not_supported")? {
                let _ = attr::call(c, &unsupported, "add", vec![object.clone()]);
            }
            let printed = attr::call(c, printer, "emptyPrinter", vec![object.clone()])?;
            c.host.to_str(&printed)
        }
    }
}

pub static MODULE_FORMAT: Op = Op::method(
    "AbstractPythonCodePrinter._module_format",
    "sympy.printing.pycode.AbstractPythonCodePrinter._module_format",
    "AbstractPythonCodePrinter",
    &[pos("self", Ty::Any), pos("fqn", Ty::Str), opt("register", Ty::Truthy, Lit::Bool(true))], Ty::Str,
    |c, a| Ok(Value::str(&module_format(c, &a.value(0), &c.string(&a.value(1), "fqn")?, c.host.truthy(&a.value(2))?)?)),
).borrow_objects();

pub static OBJECT_PRINT: Op = Op::function(
    "_slim_pr1_object_print", "sympy_bela._runtime._slim_pr1_object_print",
    &[pos("printer", Ty::Any), pos("expr", Ty::Any), pos("name", Ty::Str)], Ty::Str,
    |c, a| {
        let printer = a.value(0);
        let class = super::slim_pr1_text::class_of(c, &printer)?;
        let name = c.string(&a.value(2), "name")?;
        let method = slim_pr1::object_method(class, &name).ok_or_else(||
            bela_core::Error::Attribute(format!("no object printer {name:?}")))?;
        Ok(Value::str(&call(c, method, &printer, &a.value(1))?))
    },
).borrow_objects();

crate::register_ops! { MODULE_FORMAT, OBJECT_PRINT }
