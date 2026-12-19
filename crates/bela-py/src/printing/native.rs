//! The str and repr printers on native expressions: the Rust printers of
//! `bela_printing`, with the Python printer's settings and with
//! callbacks for the nodes Python code prints.
//!
//! A node is printed by Python when its class has the printer's
//! `printmethod` (`_sympystr`, `_sympyrepr`), or when a printer subclass
//! defines a `_print_<Class>` method that dispatch reaches before one of
//! the printer's own (see [`super::methods`]). Without either anywhere in
//! the tree the whole tree prints in Rust.

use crate::attr::AttrExt as _;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use pyo3::exceptions::PyValueError;
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyString, PyType};
use bela_core::Expr;
use bela_core::display::PrintOrder;
use bela_core::display::StrHook;
use bela_core::display::StrSettings;
use bela_core::display::TermsHook;

use super::dispatch::{dispatch_classes, print_method, printmethod};
use super::methods::BoundPrintMethod;
use crate::{Out, PyExpr, require};

/// Which of SymPy's printers a printer class is (its `_bela_native`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `StrPrinter`.
    Str,
    /// `StrReprPrinter` (`sstrrepr`).
    StrRepr,
    /// `ReprPrinter`.
    Repr,
    /// `LatexPrinter`.
    Latex,
    /// `PrettyPrinter`.
    Pretty,
    /// A code printer (`CodePrinter` and the classes derived from it).
    Code(bela_code_printing::code::Class),
    /// `MathMLContentPrinter`, or with true `MathMLPresentationPrinter`.
    Mathml(bool),
    /// `SMTLibPrinter`.
    Smtlib,
}

impl Kind {
    pub(crate) fn from_name(name: &str) -> Option<Kind> {
        Some(match name {
            "str" => Kind::Str,
            "strrepr" => Kind::StrRepr,
            "repr" => Kind::Repr,
            "latex" => Kind::Latex,
            "pretty" => Kind::Pretty,
            "mathml_content" => Kind::Mathml(false),
            "mathml_presentation" => Kind::Mathml(true),
            "smtlib" => Kind::Smtlib,
            _ => return super::code::class_of(name).map(Kind::Code),
        })
    }

    pub(crate) fn is_str(self) -> bool {
        matches!(self, Kind::Str | Kind::StrRepr)
    }
}

/// The kind of printer `printer` is, if it prints native expressions.
pub(crate) fn kind_of(printer: &Bound<'_, PyAny>) -> PyResult<Option<Kind>> {
    match printer.get_attr_opt(intern!(printer.py(), "_bela_native"))? {
        Some(k) => Ok(k.extract::<&str>().ok().and_then(Kind::from_name)),
        None => Ok(None),
    }
}

/// The native expression `obj` holds, if it is one.
pub(crate) fn native_expr(obj: &Bound<'_, PyAny>) -> Option<Expr> {
    obj.cast::<PyExpr>().ok().map(|e| e.get().inner.clone())
}

pub(crate) use bela_printing::slim_pr3::native::{Overrides, Root};

/// The order named by a Python `order` setting.
pub(crate) fn parse_order(v: &Bound<'_, PyAny>) -> PyResult<PrintOrder> {
    let name: Option<String> = if v.is_none() {
        None
    } else {
        Some(v.extract()?)
    };
    PrintOrder::from_name(name.as_deref()).ok_or_else(|| {
        PyValueError::new_err(format!(
            "supported monomial orderings are 'lex', 'grlex' and 'grevlex', got {name:?}"
        ))
    })
}

/// The overrides of `cls`, cached on the class.
pub(crate) fn overrides(cls: &Bound<'_, PyType>) -> PyResult<Overrides> {
    let py = cls.py();
    let key = intern!(py, "_bela_overrides");
    let dict = cls.getattr(intern!(py, "__dict__"))?;
    if let Ok(v) = dict.get_item(key) {
        let bits: u8 = v.extract()?;
        return Ok(Overrides {
            methods: bits & 1 != 0,
            terms: bits & 2 != 0,
            compare: bits & 4 != 0,
        });
    }
    let mut o = Overrides::default();
    for klass in cls.getattr(intern!(py, "__mro__"))?.try_iter()? {
        let klass = klass?;
        let module = crate::naming::module_of(&klass)?;
        if module.starts_with("sympy_bela.printing") {
            continue;
        }
        let vars = klass.getattr(intern!(py, "__dict__"))?;
        for item in vars.call_method0(intern!(py, "items"))?.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let Ok(k) = k.extract::<&str>() else { continue };
            if k.starts_with("_print_") && !super::methods::is_builtin(&v) {
                o.methods = true;
            }
            o.terms |= k == "_as_ordered_terms";
            o.compare |= k == "_compare_pretty";
        }
    }
    let bits = u8::from(o.methods) | (u8::from(o.terms) << 1) | (u8::from(o.compare) << 2);
    // Formatting a singleton during deferred import must not mutate a
    // built-in printer class. Subclasses can still cache their overrides.
    if bits != 0 || !crate::naming::module_of(cls.as_any())?.starts_with("sympy_bela.printing.") {
        cls.setattr(key, bits)?;
    }
    Ok(o)
}

/// Whether `e` is a node of one of SymPy's codegen classes.
fn is_native_codegen(e: &Expr) -> bool {
    matches!(e.node(), bela_core::Node::Compound(bela_core::Compound::Ext(h), _)
        if h.family == bela_core::ext::families::CODEGEN)
}

/// Whether Python code prints some node of `e`.
pub(crate) fn needs_hook(printer: &Bound<'_, PyAny>, e: &Expr, o: Overrides) -> PyResult<bool> {
    if o.methods {
        return Ok(true);
    }
    match kind_of(printer)? {
        Some(Kind::Latex) if super::latex::has_python_classes(e) => return Ok(true),
        Some(Kind::Pretty) if super::pretty::has_python_classes(e) => return Ok(true),
        Some(Kind::Mathml(_)) if e.has_opaque() => return Ok(true),
        _ => {}
    }
    let Some(pm) = printmethod(printer)? else {
        return Ok(false);
    };
    let py = printer.py();
    let mut seen: HashMap<usize, bool> = HashMap::new();
    for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
        // SymPy's codegen classes print in Rust (their `_sympystr` is
        // only for direct calls).
        if is_native_codegen(&node) {
            continue;
        }
        let ty = Out(node).into_pyobject(py)?.get_type();
        let has = match seen.get(&(ty.as_ptr() as usize)) {
            Some(&h) => h,
            None => {
                let h = crate::attr::hasattr(ty.as_any(), &pm)?;
                seen.insert(ty.as_ptr() as usize, h);
                h
            }
        };
        if has {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Conservatively require every user printer override and reachable object
/// printmethod to be marked. Built-in dispatch itself remains native.
fn pure_hooks(printer: &Bound<'_, PyAny>, e: &Expr) -> PyResult<bool> {
    let cls = printer.get_type();
    let class_pure = crate::attr::pure_marked(cls.as_any());
    for owner in cls.mro().iter() {
        if crate::naming::module_of(&owner)?.starts_with("sympy_bela.printing") {
            continue;
        }
        for item in owner
            .getattr("__dict__")?
            .call_method0("items")?
            .try_iter()?
        {
            let (name, value): (String, Bound<'_, PyAny>) = item?.extract()?;
            if (name.starts_with("_print_") || name == "_as_ordered_terms")
                && !super::methods::is_builtin(&value)
                && !class_pure
                && !crate::attr::pure_marked(&value)
            {
                return Ok(false);
            }
        }
    }
    if let Some(pm) = printmethod(printer)? {
        for node in bela_core::traverse::post_order(std::slice::from_ref(e)) {
            if is_native_codegen(&node) {
                continue;
            }
            let ty = Out(node).into_pyobject(printer.py())?.get_type();
            if let Some(method) = ty.get_attr_opt(&pm)? {
                if !crate::attr::pure_marked(ty.as_any()) && !crate::attr::pure_marked(&method) {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

pub(crate) type Raised = Rc<RefCell<Option<PyErr>>>;

/// A printed result as a string (`str()` of anything else).
pub(crate) fn as_string(v: &Bound<'_, PyAny>) -> PyResult<String> {
    match v.cast::<PyString>() {
        Ok(s) => Ok(s.to_str()?.to_string()),
        Err(_) => Ok(v.str()?.to_str()?.to_string()),
    }
}

/// The Python printing of node `e`, or None for Rust's.
fn python_print(printer: &Bound<'_, PyAny>, e: &Expr) -> PyResult<Option<String>> {
    let py = printer.py();
    let obj = Out(e.clone()).into_pyobject(py)?;
    if let Some(pm) = printmethod(printer)?
        && !is_native_codegen(e)
        && crate::attr::hasattr(obj.get_type().as_any(), &pm)?
    {
        return as_string(&obj.getattr(&pm)?.call1((printer,))?).map(Some);
    }
    for class in dispatch_classes(&obj.get_type())? {
        if let Some(m) = print_method(printer, &class)? {
            if m.cast::<BoundPrintMethod>().is_ok() {
                return Ok(None);
            }
            return as_string(&m.call1((&obj,))?).map(Some);
        }
    }
    Ok(None)
}

/// The node hook: [`python_print`] at the node's level, with errors kept
/// in `raised` (the Rust printer can't propagate them).
pub(crate) fn node_hook<'a>(printer: Bound<'a, PyAny>, raised: Raised) -> StrHook<'a> {
    Box::new(move |e, level| {
        if raised.borrow().is_some() {
            return Some(String::new());
        }
        let py = printer.py();
        let key = intern!(py, "_print_level");
        let r = printer.getattr(key).and_then(|saved| {
            printer.setattr(key, level)?;
            let r = python_print(&printer, e);
            printer.setattr(key, saved)?;
            r
        });
        r.unwrap_or_else(|err| {
            *raised.borrow_mut() = Some(err);
            Some(String::new())
        })
    })
}

/// The terms hook: the printer's own `_as_ordered_terms`.
pub(crate) fn terms_hook<'a>(
    printer: Bound<'a, PyAny>,
    order: Option<Bound<'a, PyAny>>,
    raised: Raised,
) -> TermsHook<'a> {
    Box::new(move |e| {
        if raised.borrow().is_some() {
            return vec![e.clone()];
        }
        let py = printer.py();
        let r = Out(e.clone()).into_pyobject(py).and_then(|obj| {
            let kwargs = PyDict::new(py);
            kwargs.set_item("order", order.as_ref())?;
            printer
                .call_method(intern!(py, "_as_ordered_terms"), (obj,), Some(&kwargs))?
                .try_iter()?
                .map(|t| require(&t?))
                .collect::<PyResult<Vec<_>>>()
        });
        r.unwrap_or_else(|err| {
            *raised.borrow_mut() = Some(err);
            vec![e.clone()]
        })
    })
}

/// What printing a native expression needs from the Python printer: its
/// settings, whether Python code prints some node, and the term order
/// hook.
pub(crate) struct Prep<'a> {
    pub settings: Bound<'a, PyDict>,
    pub hooked: bool,
    pub terms: Option<TermsHook<'a>>,
    pub order: PrintOrder,
    pub raised: Raised,
}

/// [`Prep`] for printing `e`, the root's `order` overriding the setting.
pub(crate) fn prepare<'a>(
    printer: &Bound<'a, PyAny>,
    e: &Expr,
    root_order: Option<PrintOrder>,
) -> PyResult<Prep<'a>> {
    let py = printer.py();
    let settings = printer.getattr(intern!(py, "_settings"))?;
    let settings = match settings.cast_into::<PyDict>() {
        Ok(dict) => dict,
        Err(other) => py
            .get_type::<PyDict>()
            .call1((other.into_inner(),))?
            .cast_into::<PyDict>()?,
    };
    let o = overrides(&printer.get_type())?;
    let raised: Raised = Default::default();
    let hooked = needs_hook(printer, e, o)?;
    let mut order = match settings.get_item("order")? {
        Some(v) => parse_order(&v)?,
        None => PrintOrder::Default,
    };
    if let Some(r) = root_order {
        order = r;
    }
    let terms = (o.terms || (o.compare && order == PrintOrder::Old))
        .then(|| terms_hook(printer.clone(), None, raised.clone()));
    Ok(Prep {
        settings,
        hooked,
        terms,
        order,
        raised,
    })
}

/// `printer._print(e)` from a method running at `level`, in Rust.
pub(crate) fn print(
    printer: &Bound<'_, PyAny>,
    kind: Kind,
    e: &Expr,
    level: i64,
    root: Root,
) -> PyResult<String> {
    let _digits = super::digits::scope(printer.py())?;
    if let Kind::Code(class) = kind {
        let croot = bela_code_printing::code::Root {
            method: root.method.clone(),
            rational: root.rational,
        };
        let item = bela_code_printing::code::Item::Expr(e.clone());
        return super::code::print_item(printer, class, &item, level, root.skip, &croot);
    }
    let prep = prepare(printer, e, root.order)?;
    if kind == Kind::Latex {
        let ctx = super::latex::Ctx {
            hooked: prep.hooked,
            terms: prep.terms,
            raised: prep.raised,
        };
        return super::latex::print(printer, &prep.settings, e, level, &root, ctx);
    }
    let Prep {
        settings,
        hooked,
        terms,
        order,
        raised,
    } = prep;
    let hook = hooked.then(|| node_hook(printer.clone(), raised.clone()));
    let host = crate::native::PyHost::new(printer.py());
    let c = bela_native::Ctx::new(crate::ctx(), &host);
    let settings = if kind.is_str() {
        // The direct dictionary reader: per-call cost (the shared kernel's
        // generic traversal serves C).
        let mut s = str_settings(&settings, kind)?;
        s.order = order;
        Some(s)
    } else {
        None
    };
    let pure = if kind.is_str() && (hooked || terms.is_some()) {
        pure_hooks(printer, e)?
    } else {
        false
    };
    let result = bela_native::ops::slim_pr3_native::print(
        &c, e, settings, order, level, &root, hook, terms, pure,
    );
    // Deferred recursion and user-callback errors retain their precedence.
    crate::take_callback_error()?;
    match raised.borrow_mut().take() {
        Some(err) => Err(err),
        None => result.map_err(|e| crate::native::error(printer.py(), e)),
    }
}

/// Value conversion only: printer-method behaviour lives in the shared table.
pub(crate) fn shared_method(
    op: &str,
    mode: &str,
    name: &str,
    printer: &Bound<'_, PyAny>,
    expr: &Bound<'_, PyAny>,
) -> PyResult<String> {
    let py = printer.py();
    let args = pyo3::types::PyTuple::new(
        py,
        [
            PyString::new(py, mode).into_any(),
            PyString::new(py, name).into_any(),
            printer.clone(),
            expr.clone(),
        ],
    )?;
    crate::native::call(py, op, &args, None)?.bind(py).extract()
}

/// The printer's settings for the Rust str printer.
fn str_settings(settings: &Bound<'_, PyDict>, kind: Kind) -> PyResult<StrSettings> {
    let mut s = StrSettings {
        str_repr: kind == Kind::StrRepr,
        ..StrSettings::default()
    };
    for (k, v) in settings.iter() {
        if v.is_none() {
            continue;
        }
        match k.extract::<&str>()? {
            "order" => s.order = parse_order(&v)?,
            "full_prec" => {
                s.full_prec = if v.is_instance_of::<PyBool>() {
                    Some(v.is_truthy()?)
                } else {
                    None
                }
            }
            "sympy_integers" => s.sympy_integers = v.is_truthy()?,
            "min" => s.min_fixed = Some(v.extract()?),
            "max" => s.max_fixed = Some(v.extract()?),
            "dps" => s.dps = Some(v.extract()?),
            "abbrev" => s.abbrev = v.is_truthy()?,
            "perm_cyclic" => s.perm_cyclic = v.is_truthy()?,
            _ => {}
        }
    }
    Ok(s)
}
