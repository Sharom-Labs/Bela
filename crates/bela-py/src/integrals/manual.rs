//! Bindings for `bela_integrals::manual` (`manualintegrate`), used
//! by `python/sympy_bela/integrals/manualintegrate.py`.
#[allow(unused_imports)]
use bela_integrals::prelude::*;

use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::{PyList, PyTuple};
use bela_integrals::manual::Field;
use bela_integrals::manual::Rule;

use crate::{Out, ctx, err, require, take_callback_error};

/// A `Rule` of `integral_steps`; the Python rule classes wrap it.
#[pyclass(frozen, name = "ManualRule", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyRule {
    pub(crate) inner: Rule,
}

fn field_to_py<'py>(py: Python<'py>, f: &Field<'_>) -> PyResult<Bound<'py, PyAny>> {
    Ok(match f {
        Field::Expr(e) => Out((*e).clone()).into_pyobject(py)?,
        Field::None => py.None().into_bound(py),
        Field::Rule(r) => rule_to_py(py, r)?,
        Field::Rules(rs) => {
            let v = rs
                .iter()
                .map(|r| rule_to_py(py, r))
                .collect::<PyResult<Vec<_>>>()?;
            PyList::new(py, v)?.into_any()
        }
        Field::Exprs(es) => {
            let v = es
                .iter()
                .map(|e| Out(e.clone()).into_pyobject(py))
                .collect::<PyResult<Vec<_>>>()?;
            PyList::new(py, v)?.into_any()
        }
        Field::Pairs(ps) => {
            let v = ps
                .iter()
                .map(|(r, c)| {
                    let items = [rule_to_py(py, r)?, Out(c.clone()).into_pyobject(py)?];
                    Ok(PyTuple::new(py, items)?.into_any())
                })
                .collect::<PyResult<Vec<_>>>()?;
            PyList::new(py, v)?.into_any()
        }
    })
}

/// A rule as an instance of its Python class (`sympy_bela.integrals.
/// manualintegrate._wrap`).
pub(crate) fn rule_to_py<'py>(py: Python<'py>, r: &Rule) -> PyResult<Bound<'py, PyAny>> {
    let native = Bound::new(py, PyRule { inner: r.clone() })?;
    let m = py.import("sympy_bela.integrals.manualintegrate")?;
    m.getattr("_wrap")?.call1((native,))
}

#[pymethods]
impl PyRule {
    /// The class name, as `type(rule).__name__`.
    #[getter]
    fn name(&self) -> &'static str {
        self.inner.name()
    }

    /// The dataclass field names, in order.
    fn field_names(&self) -> Vec<&'static str> {
        self.inner.fields().into_iter().map(|(k, _)| k).collect()
    }

    /// The value of field `name`.
    fn field<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let fields = self.inner.fields();
        let Some((_, f)) = fields.iter().find(|(k, _)| *k == name) else {
            return Err(PyAttributeError::new_err(format!(
                "'{}' object has no attribute '{name}'",
                self.inner.name()
            )));
        };
        field_to_py(py, f)
    }

    /// The dataclass `repr`.
    fn repr(&self) -> String {
        self.inner.repr_with(&|e| e.to_string())
    }

    /// Dataclass equality: the same class and equal fields.
    fn equals(&self, other: &PyRule) -> bool {
        self.inner == other.inner
    }
}

/// The native rule of a Python rule dataclass: the class (or the nearest
/// rule class it derives from) and its fields, converted recursively.
pub(crate) fn native_of(obj: &Bound<'_, PyAny>) -> PyResult<Rule> {
    let name = obj
        .get_type()
        .getattr("_bela_manual_rule")?
        .extract::<String>()?;
    native_named(obj, &name)
}

pub(crate) fn native_named(obj: &Bound<'_, PyAny>, name: &str) -> PyResult<Rule> {
    let value = crate::native::convert::retained_value(obj);
    crate::native::with_ctx(obj.py(), |c| {
        bela_native::ops::slim_ca1_integrals::rule_named(c, &value, name)
    })
}

/// The dataclass fields after `integrand, variable` of each concrete rule
/// class: `[(name, [field, ...]), ...]`.
#[pyfunction]
fn _rule_schemas() -> Vec<(&'static str, Vec<&'static str>)> {
    use bela_integrals::manual::construct::class_names;
    use bela_integrals::manual::construct::schema;
    class_names()
        .map(|n| {
            let fields = schema(n).unwrap_or_default();
            (n, fields.iter().map(|(f, _)| *f).collect())
        })
        .collect()
}

/// `_parts_rule(integrand, symbol)`: `(u, dv, v, du, v_step)` or None.
#[pyfunction]
fn _parts_rule<'py>(
    py: Python<'py>,
    f: &Bound<'py, PyAny>,
    x: &Bound<'py, PyAny>,
) -> PyResult<Option<Bound<'py, PyTuple>>> {
    let (f, x) = (require(f)?, require(x)?);
    let r = py.detach(|| ctx().parts_rule_inner(&f, &x));
    take_callback_error()?;
    let Some((u, dv, v, du, step)) = r.map_err(err)? else {
        return Ok(None);
    };
    let items = [
        Out(u).into_pyobject(py)?,
        Out(dv).into_pyobject(py)?,
        Out(v).into_pyobject(py)?,
        Out(du).into_pyobject(py)?,
        rule_to_py(py, &step)?,
    ];
    Ok(Some(PyTuple::new(py, items)?))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyRule>()?;
    m.add_function(wrap_pyfunction!(_rule_schemas, m)?)?;

    m.add_function(wrap_pyfunction!(_parts_rule, m)?)?;
    Ok(())
}
