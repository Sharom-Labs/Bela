//! SymPy's code printers for Python: the Rust printers of
//! `bela_code_printing::code`, with the printer instance's settings and
//! tables, callbacks for what Python code prints, and the printers'
//! methods for Python objects.
//!
//! - [`init`]: the classes' attributes, `__init__`, and the Rust settings
//!   read from an instance.
//! - [`doprint`]: `doprint` and the conversion of its arguments.
//! - [`objects`]: the methods for Python objects (mutable matrices,
//!   arrays, containers).
//!
//! What printing records (`module_imports`, `_not_supported`,
//! `_number_symbols`) is written to the instance's attributes after each
//! call into Rust, so that Python methods printing through `self._print`
//! add to the same record.

mod c_init;
pub(crate) mod doprint;
mod fortran_init;
mod indexed;
pub(crate) mod init;
pub(crate) mod objects;
mod python_printer;
pub(crate) mod rust_init;
mod simple_init;
mod tensor_init;
mod type_tables;

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyNotImplementedError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use bela_code_printing::code::Ask;
use bela_code_printing::code::Class;
use bela_code_printing::code::CodeHook;
use bela_code_printing::code::CodePrinter;
use bela_code_printing::code::CodeSettings;
use bela_code_printing::code::Item;
use bela_code_printing::code::Known;
use bela_code_printing::code::PrintError;
use bela_code_printing::code::Root;
use bela_code_printing::code::State;
use bela_core::Expr;

use super::dispatch::{dispatch_classes, print_method, printmethod};
use super::methods::is_builtin;
use super::native::{Raised, as_string, native_expr, overrides};
use crate::Out;

/// The printer kinds of the code printers (their `_bela_native`).
pub(crate) use bela_code_printing::code::slim_pr1::class_of;

/// Makes `cls` the code printer `class`: its `_print_<name>` methods (and
/// `None` for the hidden ones) and class attributes.
pub(crate) fn install(cls: &Bound<'_, pyo3::types::PyType>, class: Class) -> PyResult<()> {
    let py = cls.py();
    for name in class.all_names() {
        let m = Py::new(py, super::methods::PrintMethod::new(name))?;
        cls.setattr(format!("_print_{name}").as_str(), m)?;
    }
    for c in class.chain() {
        for name in c.names() {
            if bela_code_printing::code::resolve(class, name).is_none() {
                cls.setattr(format!("_print_{name}").as_str(), py.None())?;
            }
        }
    }
    if bela_code_printing::code::resolve(class, "Heaviside").is_none() {
        cls.setattr("_print_Heaviside", py.None())?;
    }
    init::set_class_attrs(cls, class)?;
    if class == Class::Lambda {
        super::shared::register_lambda_printer(cls)?;
    }
    Ok(())
}

/// `CodePrinter.__init__(settings)`.
#[pyfunction]
#[pyo3(signature = (printer, settings=None))]
pub(crate) fn _code_init(
    printer: &Bound<'_, PyAny>,
    settings: Option<&Bound<'_, PyAny>>,
) -> PyResult<()> {
    let class = doprint::class_of_printer(printer)?;
    init::init(printer, class, settings)
}

/// The printer's `_get_statement(s)`, `_get_comment(s)` and
/// `_format_code(lines)`.
#[pyfunction]
pub(crate) fn _code_helper<'py>(
    printer: &Bound<'py, PyAny>,
    method: &str,
    arg: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    if matches!(
        method,
        "rate_index_position"
            | "sort_optimized"
            | "expression_indices"
            | "loop_opening_ending"
            | "doprint_loops"
    ) {
        return indexed::helper(printer, method, arg);
    }
    let py = printer.py();
    let class = doprint::class_of_printer(printer)?;
    let raised: Raised = Default::default();
    let mut p = printer_for(printer, class, &Item::Str(String::new()), &raised)?;
    let fail = |e| error(printer, e, &raised);
    Ok(match method {
        "statement" => {
            let s = p.statement(arg.str()?.to_string()).map_err(fail)?;
            PyString::new(py, &s).into_any()
        }
        "comment" => {
            let s = p.comment(arg.str()?.to_str()?).map_err(fail)?;
            PyString::new(py, &s).into_any()
        }
        _ => {
            let lines: Vec<String> = arg.extract()?;
            let v = p.format_lines_list(lines).map_err(fail)?;
            PyList::new(py, v)?.into_any()
        }
    })
}

/// `AbstractPythonCodePrinter._hprint_Pow(expr, rational=False,
/// sqrt='math.sqrt')`.
#[pyfunction]
#[pyo3(signature = (printer, expr, rational=false, sqrt="math.sqrt"))]
pub(crate) fn _code_hprint_pow(
    printer: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
    rational: bool,
    sqrt: &str,
) -> PyResult<String> {
    let e = native_expr(expr).ok_or_else(|| {
        pyo3::exceptions::PyAttributeError::new_err(format!(
            "'{}' object has no attribute 'exp'",
            expr.get_type()
                .name()
                .map(|n| n.to_string())
                .unwrap_or_default()
        ))
    })?;
    let class = doprint::class_of_printer(printer)?;
    let raised: Raised = Default::default();
    let mut p = printer_for(printer, class, &Item::Expr(e.clone()), &raised)?;
    let r = bela_code_printing::code::python::hprint_pow_method(&mut p, &e, rational, sqrt);
    sync(printer, p.take_state())?;
    r.map_err(|err| error(printer, err, &raised))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(doprint::_code_doprint, m)?)?;
    m.add_function(wrap_pyfunction!(_code_init, m)?)?;
    m.add_function(wrap_pyfunction!(_code_helper, m)?)?;
    m.add_function(wrap_pyfunction!(_code_hprint_pow, m)?)?;
    m.add_function(wrap_pyfunction!(rust_init::_rust_float_head, m)?)?;
    m.add_function(wrap_pyfunction!(rust_init::_rust_prepare, m)?)?;
    Ok(())
}

/// The Python error for a printing failure.
pub(crate) fn error(printer: &Bound<'_, PyAny>, error: PrintError, raised: &Raised) -> PyErr {
    if matches!(error, PrintError::Hook) {
        return raised
            .borrow_mut()
            .take()
            .unwrap_or_else(|| PyValueError::new_err("printing failed"));
    }
    if let PrintError::Other(error) = error {
        return crate::err(error);
    }
    if let PrintError::KeyObject(expression) = error {
        return match Out(expression).into_pyobject(printer.py()) {
            Ok(object) => pyo3::exceptions::PyKeyError::new_err(object.unbind()),
            Err(error) => error,
        };
    }
    let value = crate::native::convert::retained_value(printer);
    let error = match crate::native::with_ctx(printer.py(), |c| {
        Ok(bela_native::ops::slim_pr1_render::error(c, &value, error))
    }) {
        Ok(error) => error,
        Err(error) => return error,
    };
    // Runtime exception construction (including the historical fallback)
    // belongs to the adapter; the kernel supplies the class and message.
    if let bela_native::NativeError::Raised {
        class: "PrintMethodNotImplementedError",
        message,
        ..
    } = error
    {
        return not_implemented_error(printer.py(), message);
    }
    crate::native::error(printer.py(), error)
}

/// `PrintMethodNotImplementedError(msg)`.
pub(crate) fn not_implemented_error(py: Python<'_>, msg: String) -> PyErr {
    match py
        .import("sympy_bela.printing.codeprinter")
        .and_then(|m| m.getattr("PrintMethodNotImplementedError"))
    {
        Ok(cls) => match cls.call1((msg.clone(),)) {
            Ok(inst) => PyErr::from_value(inst),
            Err(e) => e,
        },
        Err(_) => PyNotImplementedError::new_err(msg),
    }
}

/// Writes what printing recorded to the instance's attributes.
pub(crate) fn sync(printer: &Bound<'_, PyAny>, state: State) -> PyResult<()> {
    let value = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_state::sync(c, &value, state)
    })
}

/// What Python code may print in `item`.
#[derive(Clone, Copy)]
struct Needs {
    /// A node (a subclass's method, an object's `printmethod`, a function
    /// with an implementation).
    nodes: bool,
    /// A conditional `known_functions` entry.
    conditional: bool,
}

fn needs_hook(printer: &Bound<'_, PyAny>, item: &Item, s: &CodeSettings) -> PyResult<Needs> {
    let conditional = s
        .known_functions
        .iter()
        .any(|(_, k)| *k == Known::Conditional);
    let mut needs = Needs {
        nodes: true,
        conditional,
    };
    if overrides(&printer.get_type())?.methods || overrides_empty(printer)? {
        return Ok(needs);
    }
    let py = printer.py();
    let pm = printmethod(printer)?;
    let mut roots = Vec::new();
    collect_exprs(item, &mut roots);
    let mut seen = std::collections::HashSet::new();
    for node in bela_core::traverse::post_order(&roots) {
        use bela_core::Node;
        let user = match node.node() {
            Node::Apply(..) | Node::Opaque(..) => true,
            Node::Symbol(s) => s.subclass().is_some(),
            _ => false,
        };
        if !user && pm.is_none() {
            continue;
        }
        // Runtime print hooks may also be attached to a registered native
        // class (e.g. MatPow). Inspect its live type without boxing the node.
        let ty = crate::wrappers::class_of(py, &node);
        if seen.insert((ty.as_ptr(), user))
            && ((user && ty.has_attr(intern!(py, "_imp_"))?)
                || pm
                    .as_ref()
                    .map(|name| ty.has_attr(name))
                    .transpose()?
                    .unwrap_or(false))
        {
            return Ok(needs);
        }
    }
    needs.nodes = false;
    Ok(needs)
}

use bela_code_printing::code::slim_pr1::collect_exprs;

/// Whether the printer's class overrides `emptyPrinter`.
fn overrides_empty(printer: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = printer.py();
    let m = printer.get_type().getattr(intern!(py, "emptyPrinter"))?;
    let module: String = m
        .get_attr_opt(intern!(py, "__module__"))?
        .and_then(|m| m.extract().ok())
        .unwrap_or_default();
    Ok(!module.starts_with("sympy_bela."))
}

/// The Python printing of node `e`, or None for Rust's.
fn python_print(printer: &Bound<'_, PyAny>, e: &Expr) -> PyResult<Option<String>> {
    let py = printer.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    if let Some(pm) = printmethod(printer)?
        && obj.get_type().has_attr(&pm)?
    {
        return as_string(&obj.getattr(&pm)?.call1((printer,))?).map(Some);
    }
    for class in dispatch_classes(&obj.get_type())? {
        if let Some(m) = print_method(printer, &class)? {
            if m.is_none() {
                continue;
            }
            if is_builtin(&m) {
                return Ok(None);
            }
            return as_string(&m.call1((&obj,))?).map(Some);
        }
    }
    Ok(None)
}

/// Retain the runtime printer while shared kernels invoke user callbacks.
fn function_hook(
    printer: &Bound<'_, PyAny>,
    e: &Expr,
    method: &str,
    name: &str,
) -> PyResult<Option<String>> {
    let value = crate::native::convert::retained_value(printer);
    crate::native::with_ctx(printer.py(), |c| {
        bela_native::ops::slim_pr1_callbacks::function_hook(
            c,
            &value,
            &bela_native::Value::Expr(e.clone()),
            method,
            name,
        )
    })
}

/// A subclass's `_print_Derivative_<f>(args, orders)`.
fn derivative(printer: &Bound<'_, PyAny>, e: &Expr, method: &str) -> PyResult<Option<String>> {
    let py = printer.py();
    let Some(m) = printer.get_attr_opt(method)? else {
        return Ok(None);
    };
    if m.is_none() || is_builtin(&m) {
        return Ok(None);
    }
    let obj = &e.args()[0];
    let args: Vec<Out> = bela_core::order::sympy_args(obj)
        .into_iter()
        .map(Out)
        .collect();
    let orders: Vec<Out> = derivative_orders(e).into_iter().map(Out).collect();
    let s = m.call1((PyTuple::new(py, args)?, PyList::new(py, orders)?))?;
    as_string(&s).map(Some)
}

use bela_code_printing::code::slim_pr1::derivative_orders;

/// A subclass's override of `_print_<name>`, called with `e`.
fn method_override(printer: &Bound<'_, PyAny>, e: &Expr, name: &str) -> PyResult<Option<String>> {
    let Some(m) = printer.get_attr_opt(format!("_print_{name}").as_str())? else {
        return Ok(None);
    };
    if m.is_none() || is_builtin(&m) {
        return Ok(None);
    }
    as_string(&m.call1((Out(e.clone()),))?).map(Some)
}

/// The node hook: Python's answer to `ask` at the node's level, with
/// errors kept in `raised`.
fn hook<'a>(printer: Bound<'a, PyAny>, raised: Raised, needs: Needs) -> CodeHook<'a> {
    Box::new(move |e, level, ask| {
        if raised.borrow().is_some() {
            return Err(PrintError::Hook);
        }
        if !needs.nodes && !matches!(ask, Ask::Known(_) | Ask::Choose(_) | Ask::Styled(_)) {
            return Ok(None);
        }
        let py = printer.py();
        let key = intern!(py, "_print_level");
        let r = printer.getattr(key).and_then(|saved| {
            printer.setattr(key, level)?;
            let r = match ask {
                Ask::Node => python_print(&printer, e),
                Ask::Derivative(m) => derivative(&printer, e, m),
                Ask::Known(name) => function_hook(&printer, e, "conditional", name),
                Ask::Implemented => function_hook(&printer, e, "implemented", ""),
                Ask::ImplementedAny => function_hook(&printer, e, "implemented_any", ""),
                Ask::Method(name) => method_override(&printer, e, name),
                Ask::Choose(name) => function_hook(&printer, e, "choose", name),
                Ask::Styled(name) => function_hook(&printer, e, "styled", name),
                Ask::Empty => {
                    if overrides_empty(&printer)? {
                        let s =
                            printer.call_method1(intern!(py, "emptyPrinter"), (Out(e.clone()),))?;
                        as_string(&s).map(Some)
                    } else {
                        Ok(None)
                    }
                }
            };
            printer.setattr(key, saved)?;
            r
        });
        r.map_err(|err| {
            *raised.borrow_mut() = Some(err);
            PrintError::Hook
        })
    })
}

/// A Rust printer for the instance, with its hook when Python prints
/// some node of `item`.
pub(crate) fn printer_for<'a>(
    printer: &Bound<'a, PyAny>,
    class: Class,
    item: &Item,
    raised: &Raised,
) -> PyResult<CodePrinter<'a>> {
    let mut s = init::code_settings(printer, class)?;
    indexed::load_layouts(printer.py(), item, &mut s, class)?;
    let needs = needs_hook(printer, item, &s)?;
    let mut p = CodePrinter::new(class, s);
    p.set_indexed_hook(indexed::hook(printer.clone(), raised.clone()));
    if class == Class::Fortran {
        fortran_init::load_state(printer, p.state_mut())?;
    }
    if needs.nodes || needs.conditional {
        p.set_hook(hook(printer.clone(), raised.clone(), needs));
    }
    Ok(p)
}

/// `printer._print(item)` (or the root's method) from a method running at
/// `level`, in Rust.
pub(crate) fn print_item(
    printer: &Bound<'_, PyAny>,
    class: Class,
    item: &Item,
    level: i64,
    skip: bool,
    root: &Root,
) -> PyResult<String> {
    let raised: Raised = Default::default();
    let mut p = printer_for(printer, class, item, &raised)?;
    let r = p.print_root(item, level, skip, root);
    sync(printer, p.take_state())?;
    r.map_err(|e| error(printer, e, &raised))
}

/// `printer._print_<name>(expr, **kwargs)`, a method of a code printer:
/// None when the method doesn't print `expr` and dispatch continues.
pub(crate) fn call<'py>(
    class: Class,
    name: &str,
    printer: &Bound<'py, PyAny>,
    expr: &Bound<'py, PyAny>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = printer.py();
    let level: i64 = printer.getattr(intern!(py, "_print_level"))?.extract()?;
    let done = |s: String| Ok(Some(PyString::new(py, &s).into_any()));
    if doprint::as_dict(expr)?.is_some()
        && let Some(item) = py_item(expr)
    {
        return done(print_item(
            printer,
            class,
            &item,
            level - 1,
            true,
            &Root::default(),
        )?);
    }
    if let Some(e) = native_expr(expr) {
        let rational = match kwargs {
            Some(k) => k
                .get_item("rational")?
                .is_some_and(|r| r.is_truthy().unwrap_or(false)),
            None => false,
        };
        let root = Root {
            method: Some(name.to_string()),
            rational,
        };
        return done(print_item(
            printer,
            class,
            &Item::Expr(e),
            level - 1,
            true,
            &root,
        )?);
    }
    if let Some(f) = objects::method(class, name) {
        return done(f(printer, expr)?);
    }
    if let Some(item) = py_item(expr) {
        return done(print_item(
            printer,
            class,
            &item,
            level - 1,
            true,
            &Root::default(),
        )?);
    }
    // The Python objects' methods of `StrPrinter`, or of `ReprPrinter`
    // for `PythonPrinter`.
    let base = match bela_code_printing::code::resolve(class, name) {
        Some(Class::Repr) => super::native::Kind::Repr,
        _ => super::native::Kind::Str,
    };
    if let Some(f) = super::containers::method(base, name) {
        return done(f(printer, expr)?);
    }
    Ok(None)
}

/// A Python object as an [`Item`], when everything in it is native.
pub(crate) fn py_item(obj: &Bound<'_, PyAny>) -> Option<Item> {
    let value = crate::native::convert::retained_value(obj);
    crate::native::with_ctx(obj.py(), |c| {
        Ok(bela_native::ops::slim_pr1_arguments::py_item(c, &value))
    })
    .ok()
    .flatten()
}
