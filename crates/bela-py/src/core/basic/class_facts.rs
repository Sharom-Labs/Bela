//! The class-level assumptions of `Basic` subclasses, as SymPy sets them
//! up for each class: `default_assumptions` (the deduced closure of the
//! `is_<fact>` attributes the class and its bases declare), a class
//! attribute for each fact it decides, and an `is_<fact>` property
//! (answered by the engine) for every other fact.

use crate::attr::AttrExt as _;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyBool, PyDict, PyInt, PyString, PyTuple, PyType};
use bela_core::assume::{Fact, NUM_FACTS};

use super::vars;
use crate::PyExpr;
use crate::core::classes;

/// The getter of the `is_<fact>` property: the engine's answer for an
/// expression, None for anything else.
#[pyclass(frozen, module = "sympy_bela.core.assumptions")]
struct FactGetter {
    fact: Fact,
}

#[pymethods]
impl FactGetter {
    fn __call__(&self, obj: &Bound<'_, PyAny>) -> PyResult<Option<bool>> {
        let Ok(e) = obj.cast::<PyExpr>() else {
            return Ok(None);
        };
        let r = bela_core::assume::ask(&e.get().inner, self.fact);
        crate::take_callback_error()?;
        Ok(r)
    }

    fn __repr__(&self) -> String {
        format!("<is_{} getter>", self.fact.name())
    }
}

/// The `is_<fact>` properties, one per fact, shared by every class.
fn properties(py: Python<'_>) -> PyResult<&[Py<PyAny>]> {
    static CELL: PyOnceLock<Vec<Py<PyAny>>> = PyOnceLock::new();
    CELL.get_or_try_init(py, || {
        let property = classes::py_property(py)?;
        Fact::ALL
            .iter()
            .map(|&fact| {
                let getter = Bound::new(py, FactGetter { fact })?;
                let doc = format!(
                    "Whether the object is {}: True, False or None.",
                    fact.name()
                );
                Ok(property
                    .call1((getter, py.None(), py.None(), doc))?
                    .unbind())
            })
            .collect::<PyResult<Vec<_>>>()
    })
    .map(Vec::as_slice)
}

/// Whether `value` is bela's own `is_<fact>` property (not one a user
/// class defines).
pub(crate) fn is_fact_property(value: &Bound<'_, PyAny>, fact: Fact) -> PyResult<bool> {
    Ok(value.is(properties(value.py())?[fact as usize].bind(value.py())))
}

/// The `is_<fact>` attribute names, interned.
pub(crate) fn attr_names(py: Python<'_>) -> &[Py<PyString>; NUM_FACTS] {
    static CELL: PyOnceLock<[Py<PyString>; NUM_FACTS]> = PyOnceLock::new();
    CELL.get_or_init(py, || {
        Fact::ALL.map(|f| PyString::intern(py, &format!("is_{}", f.name())).unbind())
    })
}

fn std_fact_kb(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static CELL: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    CELL.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            py.import("sympy_bela.core.facts")?
                .getattr("StdFactKB")?
                .unbind(),
        )
    })
    .map(|o| o.bind(py).clone())
}

/// A declared `is_<fact>` value: a bool (an int counts as one) or None;
/// anything else (a property, a method) declares nothing.
fn declared(v: &Bound<'_, PyAny>) -> PyResult<Option<Option<bool>>> {
    if v.is_none() {
        Ok(Some(None))
    } else if v.is_instance_of::<PyBool>() || v.is_instance_of::<PyInt>() {
        Ok(Some(Some(v.is_truthy()?)))
    } else {
        Ok(None)
    }
}

fn set_class_attr(
    cls: &Bound<'_, PyType>,
    name: &Bound<'_, PyAny>,
    v: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = cls.py();
    py.get_type::<PyType>()
        .getattr(pyo3::intern!(py, "__setattr__"))?
        .call1((cls, name, v))
        .map(drop)
}

/// The operators SymPy defines on `Expr` but not on `Basic`.
const EXPR_OPERATORS: &[&str] = &[
    "__add__",
    "__radd__",
    "__sub__",
    "__rsub__",
    "__mul__",
    "__rmul__",
    "__truediv__",
    "__rtruediv__",
    "__floordiv__",
    "__rfloordiv__",
    "__mod__",
    "__rmod__",
    "__divmod__",
    "__rdivmod__",
    "__pow__",
    "__rpow__",
    "__lt__",
    "__gt__",
    "__le__",
    "__ge__",
];

/// For a `Basic` subclass that is no `Expr`: the operators of a foreign
/// (non-bela) base, which SymPy's `Basic` (without operators of its own)
/// leaves in effect but bela's native base would shadow.
fn foreign_operators(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    let ours = |c: &Bound<'_, PyAny>| -> PyResult<bool> {
        if c.is(py.get_type::<PyExpr>()) {
            return Ok(true);
        }
        // where bela defines it (a class renamed after SymPy's has SymPy's
        // `__module__`)
        Ok(crate::naming::module_of(c)?.starts_with("sympy_bela"))
    };
    // (the engine's own classes, created while the core loads, never are)
    if ours(cls.as_any())? || cls.is_subclass(&classes::expr(py)?)? {
        return Ok(());
    }
    let mro: Vec<Bound<'_, PyAny>> = cls
        .getattr(pyo3::intern!(py, "__mro__"))?
        .try_iter()?
        .collect::<PyResult<_>>()?;
    let object = py.get_type::<pyo3::types::PyAny>();
    for name in EXPR_OPERATORS {
        let mut shadowed = false;
        for c in &mro {
            if c.is(&object) {
                break;
            }
            if !vars(c)?.contains(*name)? {
                continue;
            }
            if ours(c)? {
                shadowed = true;
                continue;
            }
            if shadowed {
                let f = vars(c)?.get_item(*name)?;
                set_class_attr(cls, PyString::new(py, name).as_any(), &f)?;
            }
            break;
        }
    }
    Ok(())
}

/// Set up the class-level assumptions of a new `Basic` subclass (called by
/// `Basic.__init_subclass__`, and for `Basic` itself):
///
/// - `_explicit_class_assumptions`: the `is_<fact>` values declared by the
///   bases (the first base winning) and then by the class;
/// - `default_assumptions`: their deduced closure, a `StdFactKB`;
/// - `is_<fact>` for each fact in it, as a class attribute;
/// - the engine's `is_<fact>` property for a fact a base decided that the
///   class leaves open, and for any fact no base has an attribute for.
///
/// As in SymPy, a decided fact replaces whatever the class defines for it
/// (a property, say); an undecided one is left alone.
#[pyfunction]
#[pyo3(name = "_prepare_class")]
pub(crate) fn prepare_class(cls: &Bound<'_, PyType>) -> PyResult<()> {
    let py = cls.py();
    foreign_operators(cls)?;
    let own = vars(cls)?;
    let names = attr_names(py);
    let explicit = pyo3::intern!(py, "_explicit_class_assumptions");
    let defaults = pyo3::intern!(py, "default_assumptions");
    let bases = cls.getattr(pyo3::intern!(py, "__bases__"))?;
    let bases = bases.cast::<PyTuple>()?;

    let defs = PyDict::new(py);
    for base in bases.iter().rev() {
        if let Ok(a) = base.getattr(explicit)
            && let Ok(a) = a.cast::<PyDict>()
        {
            defs.update(a.as_mapping())?;
        }
    }
    let mut own_values = [false; NUM_FACTS];
    let mut own_other = [false; NUM_FACTS];
    for (i, f) in Fact::ALL.iter().enumerate() {
        // (a membership test first: a missing key's KeyError costs more)
        let name = names[i].bind(py);
        if !own.contains(name)? {
            continue;
        }
        let Some(v) = own.get_item(name).ok() else {
            continue;
        };
        match declared(&v)? {
            Some(d) => {
                own_values[i] = true;
                defs.set_item(f.name(), d)?;
            }
            None => own_other[i] = true,
        }
    }
    set_class_attr(cls, explicit, &defs)?;
    let kb = std_fact_kb(py)?.call1((&defs,))?;
    set_class_attr(cls, defaults, &kb)?;

    let kb = kb.cast::<PyDict>()?;
    let mut decided = [false; NUM_FACTS];
    for (k, v) in kb.iter() {
        let Some(f) = Fact::from_name(k.extract::<&str>()?) else {
            continue;
        };
        decided[f as usize] = true;
        set_class_attr(cls, names[f as usize].bind(py), &v)?;
    }
    let properties = properties(py)?;
    let mut from_bases = [false; NUM_FACTS];
    for base in bases.iter() {
        if let Ok(d) = base.getattr(defaults)
            && let Ok(d) = d.cast::<PyDict>()
        {
            for k in d.keys() {
                if let Some(f) = Fact::from_name(k.extract::<&str>()?) {
                    from_bases[f as usize] = true;
                }
            }
        }
    }
    for (i, prop) in properties.iter().enumerate() {
        let name = names[i].bind(py);
        let unset_inherited = from_bases[i] && !decided[i] && !own_values[i] && !own_other[i];
        if unset_inherited || (!decided[i] && !cls.has_attr(name)?) {
            set_class_attr(cls, name, prop.bind(py))?;
        }
    }
    Ok(())
}

/// `FactKB.deduce_all_facts(facts)`: add to the dict `kb` the deduced
/// closure of the known facts of `facts` (a mapping or `(fact, value)`
/// pairs), and its unknown (None) facts not already decided.
#[pyfunction]
#[pyo3(name = "_kb_deduce")]
fn kb_deduce(kb: &Bound<'_, PyDict>, facts: &Bound<'_, PyAny>) -> PyResult<()> {
    let py = kb.py();
    let items = if facts.is_instance_of::<PyDict>() || facts.has_attr("items")? {
        facts.call_method0(pyo3::intern!(py, "items"))?
    } else {
        facts.clone()
    };
    let closure = |known: &[(Fact, bool)]| {
        bela_core::assume::class_closure(known)
            .map_err(|e| crate::core::symbol::assumption_error(py, crate::err(e)))
    };
    // The facts already known, then the new ones in order, as SymPy tells
    // them: an unknown (None) fact may not follow facts that decide it.
    let mut known: Vec<(Fact, bool)> = vec![];
    for (k, v) in kb.iter() {
        if let (Ok(name), false) = (k.extract::<&str>(), v.is_none())
            && let Some(f) = Fact::from_name(name)
        {
            known.push((f, v.is_truthy()?));
        }
    }
    let mut unknown: Vec<Bound<'_, PyAny>> = vec![];
    for item in items.try_iter()? {
        let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
        let f = k.extract::<&str>().ok().and_then(Fact::from_name);
        match (f, v.is_none()) {
            (Some(f), true) => {
                if closure(&known)?.iter().any(|(g, _)| *g == f) {
                    let msg = format!("{}, {}=None", kb_str(kb)?, f.name());
                    let cls = py
                        .import("sympy_bela.core.facts")?
                        .getattr("InconsistentAssumptions")?;
                    return Err(PyErr::from_value(cls.call1((msg,))?));
                }
                unknown.push(k);
            }
            (None, true) => unknown.push(k),
            (Some(f), false) => known.push((f, v.is_truthy()?)),
            // A fact bela doesn't deduce from (polar): kept as given.
            (None, false) => kb.set_item(k, v.is_truthy()?)?,
        }
    }
    let closed = closure(&known)?;
    for (f, v) in closed {
        kb.set_item(f.name(), v)?;
    }
    for k in unknown {
        if !kb.contains(&k)? {
            kb.set_item(k, py.None())?;
        }
    }
    Ok(())
}

/// `str(FactKB)`: the facts sorted, one per line.
#[pyfunction]
#[pyo3(name = "_kb_str")]
fn kb_str(kb: &Bound<'_, PyDict>) -> PyResult<String> {
    let mut items: Vec<(String, String)> = kb
        .iter()
        .map(|(k, v)| Ok((k.str()?.to_string(), v.str()?.to_string())))
        .collect::<PyResult<_>>()?;
    items.sort();
    let lines: Vec<String> = items.iter().map(|(k, v)| format!("\t{k}: {v}")).collect();
    Ok(format!("{{\n{}}}", lines.join(",\n")))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(prepare_class, m)?)?;
    m.add_function(wrap_pyfunction!(kb_deduce, m)?)?;
    m.add_function(wrap_pyfunction!(kb_str, m)?)?;
    Ok(())
}
