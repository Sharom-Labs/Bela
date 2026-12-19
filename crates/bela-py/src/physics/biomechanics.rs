//! Remaining curve-printer bindings. Public evaluation and derivative
//! methods use the shared native operation table.
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple, PyType};
use bela_physics::biomechanics::Curve;

/// The curve whose formulas `cls` (a curve class or a subclass of one)
/// uses.
fn curve_of(cls: &Bound<'_, PyType>) -> PyResult<Curve> {
    for c in cls.getattr("__mro__")?.try_iter()? {
        let c = c?;
        let name: String = c.getattr("__name__")?.extract()?;
        let module: String = c.getattr("__module__")?.extract()?;
        if module.ends_with("physics.biomechanics.curve")
            && let Some(curve) = Curve::from_name(&name)
        {
            return Ok(curve);
        }
    }
    Err(PyTypeError::new_err(format!(
        "{} is not a characteristic curve",
        cls.name()?
    )))
}

/// `CharacteristicCurveFunction`'s methods: `op` is
/// - `"latex"`: `obj._latex(printer)`;
/// - `"code"`: `obj._print_code(printer)`, the code of
///   `obj.doit(deep=False, evaluate=False)` parenthesized as an atom.
#[pyfunction]
#[pyo3(signature = (op, obj, *extra))]
fn _biomechanics_curve<'py>(
    op: &str,
    obj: &Bound<'py, PyAny>,
    extra: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    if op == "code" {
        // `self.doit(...)`: a subclass may define its own.
        let printer = extra.get_item(0)?;
        let kwargs = PyDict::new(py);
        kwargs.set_item("deep", false)?;
        kwargs.set_item("evaluate", false)?;
        let e = obj.call_method("doit", (), Some(&kwargs))?;
        let atom = py
            .import("sympy_bela.printing.precedence")?
            .getattr("PRECEDENCE")?
            .get_item("Atom")?;
        let p = printer.call_method1("parenthesize", (e, atom))?;
        return printer.call_method1("_print", (p,));
    }
    let curve = curve_of(&obj.get_type())?;
    match op {
        "latex" => {
            let printer = extra.get_item(0)?;
            let arg = obj.getattr("args")?.get_item(0)?;
            let s: String = printer.call_method1("_print", (arg,))?.extract()?;
            Ok(curve.latex(&s).into_pyobject(py)?.into_any())
        }
        _ => Err(PyValueError::new_err(op.to_string())),
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_biomechanics_curve, m)?)?;
    Ok(())
}
