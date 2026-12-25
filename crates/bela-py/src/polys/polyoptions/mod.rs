//! `sympy.polys.polyoptions`: the options of `Poly` and the polynomial
//! functions. Each option (`Expand`, `Gens`, `Domain`, ...) is an object
//! with SymPy's `preprocess`, `postprocess` and `default`; `Options` (a
//! `dict` subclass shell in `python/sympy_bela/polys/polyoptions.py`) is built
//! and queried by the functions here.

mod process;
mod table;

pub use process::domain as domain_preprocess;
pub use process::is_domain;

use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyTuple};
use table::{OPTIONS, Spec};

pub(crate) fn invoke<'py>(
    py: Python<'py>,
    op: &'static bela_native::Op,
    values: Vec<bela_native::Value>,
) -> PyResult<Bound<'py, PyAny>> {
    invoke_kw(py, op, values, vec![])
}
pub(crate) fn invoke_kw<'py>(
    py: Python<'py>,
    op: &'static bela_native::Op,
    values: Vec<bela_native::Value>,
    keywords: Vec<(String, bela_native::Value)>,
) -> PyResult<Bound<'py, PyAny>> {
    let result = invoke_value(py, op, values, keywords)?;
    crate::native::convert::to_py(py, result, None)
}
pub(crate) fn invoke_value(
    py: Python<'_>,
    op: &'static bela_native::Op,
    values: Vec<bela_native::Value>,
    keywords: Vec<(String, bela_native::Value)>,
) -> PyResult<bela_native::Value> {
    let host = crate::native::PyHost::new(py);
    let ctx = bela_native::Ctx::new(crate::ctx(), &host);
    let args = bela_native::bind(op, values, keywords).map_err(|e| crate::native::error(py, e))?;
    op.run(&ctx, &args).map_err(|e| crate::native::error(py, e))
}
fn name(spec: &Spec) -> bela_native::Value {
    bela_native::Value::str(spec.name)
}
/// One option class of `sympy.polys.polyoptions`.
#[pyclass(
    frozen,
    name = "Option",
    module = "sympy_bela._sympy_bela.polys.polyoptions"
)]
pub struct PyOption {
    spec: &'static Spec,
}

#[pymethods]
impl PyOption {
    #[getter]
    fn option(&self) -> &'static str {
        self.spec.name
    }

    #[getter(is_Flag)]
    fn is_flag(&self) -> bool {
        self.spec.flag
    }

    #[getter]
    fn requires(&self) -> Vec<&'static str> {
        self.spec.requires.to_vec()
    }

    #[getter]
    fn excludes(&self) -> Vec<&'static str> {
        self.spec.excludes.to_vec()
    }

    #[getter]
    fn after(&self) -> Vec<&'static str> {
        self.spec.after.to_vec()
    }

    #[getter]
    fn before(&self) -> Vec<&'static str> {
        vec![]
    }

    #[getter]
    fn __name__(&self) -> &'static str {
        self.spec.class
    }

    fn default<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        invoke(
            py,
            &bela_native::ops::slim_po1::slim_po1_options::OPTION_DEFAULT,
            vec![name(self.spec)],
        )
    }

    fn preprocess<'py>(&self, value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        invoke(
            value.py(),
            &bela_native::ops::slim_po1::slim_po1_options::OPTION_PREPROCESS,
            vec![
                name(self.spec),
                crate::native::convert::retained_value(value),
            ],
        )
    }

    fn postprocess(&self, options: &Bound<'_, PyAny>) -> PyResult<()> {
        invoke(
            options.py(),
            &bela_native::ops::slim_po1::slim_po1_options::OPTION_POSTPROCESS,
            vec![
                name(self.spec),
                crate::native::convert::retained_value(options),
            ],
        )?;
        Ok(())
    }

    fn __repr__(&self) -> String {
        format!("<class 'sympy.polys.polyoptions.{}'>", self.spec.class)
    }
}

/// `Options.__init__(self, gens, args, flags=None, strict=False)`.
#[pyfunction]
#[pyo3(signature = (opt, gens, args, flags=None, strict=false))]
fn _options_init(
    opt: &Bound<'_, PyDict>,
    gens: &Bound<'_, PyAny>,
    args: &Bound<'_, PyAny>,
    flags: Option<&Bound<'_, PyAny>>,
    strict: bool,
) -> PyResult<()> {
    invoke_kw(
        opt.py(),
        &bela_native::ops::slim_po1::slim_po1_options::OPTIONS_INIT,
        vec![
            crate::native::convert::retained_value(opt.as_any()),
            crate::native::convert::retained_value(gens),
            crate::native::convert::retained_value(args),
            flags
                .map(crate::native::convert::retained_value)
                .unwrap_or(bela_native::Value::None),
            bela_native::Value::Bool(strict),
        ],
        vec![],
    )?;
    Ok(())
}

/// `opt.<name>`: the option's value or its default.
#[pyfunction]
fn _options_get<'py>(opt: &Bound<'py, PyDict>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    invoke_kw(
        opt.py(),
        &bela_native::ops::slim_po1::slim_po1_options::OPTIONS_GET,
        vec![
            crate::native::convert::retained_value(opt.as_any()),
            bela_native::Value::str(name),
        ],
        vec![],
    )
}

/// Whether `name` is an option.
#[pyfunction]
fn _is_option(py: Python<'_>, name: &str) -> PyResult<bool> {
    invoke_kw(
        py,
        &bela_native::ops::slim_po1::slim_po1_options::IS_OPTION,
        vec![bela_native::Value::str(name)],
        vec![],
    )?
    .extract()
}

/// `opt.args`, `opt.options` and `opt.flags` (`which` 0, 1, 2).
#[pyfunction]
fn _options_view<'py>(opt: &Bound<'py, PyDict>, which: u8) -> PyResult<Bound<'py, PyDict>> {
    Ok(invoke_kw(
        opt.py(),
        &bela_native::ops::slim_po1::slim_po1_options::OPTIONS_VIEW,
        vec![
            crate::native::convert::retained_value(opt.as_any()),
            bela_native::Value::int(which as i64),
        ],
        vec![],
    )?
    .cast_into::<PyDict>()?)
}

/// `allowed_flags(args, flags)`.
#[pyfunction]
fn allowed_flags(args: &Bound<'_, PyDict>, flags: &Bound<'_, PyAny>) -> PyResult<()> {
    invoke_kw(
        args.py(),
        &bela_native::ops::slim_po1::slim_po1_options::ALLOWED_FLAGS,
        vec![
            crate::native::convert::retained_value(args.as_any()),
            crate::native::convert::retained_value(flags),
        ],
        vec![],
    )?;
    Ok(())
}

/// `set_defaults(options, **defaults)`.
#[pyfunction]
#[pyo3(signature = (options, **defaults))]
fn set_defaults<'py>(
    options: &Bound<'py, PyDict>,
    defaults: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyDict>> {
    Ok(invoke_kw(
        options.py(),
        &bela_native::ops::slim_po1::slim_po1_options::SET_DEFAULTS,
        vec![crate::native::convert::retained_value(options.as_any())],
        defaults
            .map(|d| {
                d.iter()
                    .map(|(k, v)| {
                        Ok((
                            k.extract::<String>()?,
                            crate::native::convert::retained_value(&v),
                        ))
                    })
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default(),
    )?
    .cast_into::<PyDict>()?)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add_class::<PyOption>()?;
    for spec in OPTIONS {
        m.add(spec.class, Bound::new(py, PyOption { spec })?)?;
    }
    let names = PyList::new(py, OPTIONS.iter().map(|s| s.name))?;
    m.add("_names", PyTuple::new(py, names)?)?;
    m.add_function(wrap_pyfunction!(_options_init, m)?)?;
    m.add_function(wrap_pyfunction!(_options_get, m)?)?;
    m.add_function(wrap_pyfunction!(_options_view, m)?)?;
    m.add_function(wrap_pyfunction!(_is_option, m)?)?;
    m.add_function(wrap_pyfunction!(allowed_flags, m)?)?;
    m.add_function(wrap_pyfunction!(set_defaults, m)?)?;
    crate::native::add_functions(m, &["build_options"])?;
    Ok(())
}
