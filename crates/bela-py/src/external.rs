//! Python optional-dependency interop: imports, module metadata and warnings.
//! No symbolic algorithms or optional-package implementations live here.

use pyo3::exceptions::{PyImportError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

fn version_tuple<'py>(
    py: Python<'py>,
    version: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyTuple>> {
    let tokens = py
        .import("re")?
        .call_method1("split", (r"(\d+|[a-z]+|\.)", version))?;
    let integer = py.import("builtins")?.getattr("int")?;
    let mut result = Vec::new();
    for token in tokens.try_iter()? {
        let token = token?;
        if !token.is_truthy()? || token.eq(".")? {
            continue;
        }
        match integer.call1((&token,)) {
            Ok(value) => result.push(value),
            Err(error) if error.is_instance_of::<PyValueError>(py) => result.push(token),
            Err(error) => return Err(error),
        }
    }
    PyTuple::new(py, result)
}

fn warning(py: Python<'_>, message: String) -> PyResult<()> {
    let kwargs = PyDict::new(py);
    // The public Python wrapper is one frame; report the user's call site.
    kwargs.set_item("stacklevel", 2)?;
    py.import("warnings")?
        .call_method("warn", (message,), Some(&kwargs))?;
    Ok(())
}

fn warning_enabled(
    global: &Bound<'_, PyAny>,
    requested: &Bound<'_, PyAny>,
    fallback: bool,
) -> PyResult<bool> {
    if global.is_none() {
        Ok(requested.is_truthy()? || fallback)
    } else {
        global.is_truthy()
    }
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn _external_import<'py>(
    py: Python<'py>,
    module: &Bound<'py, PyAny>,
    minimum_module: &Bound<'py, PyAny>,
    minimum_python: &Bound<'py, PyAny>,
    warn_missing: &Bound<'py, PyAny>,
    warn_old: &Bound<'py, PyAny>,
    version_attr: &Bound<'py, PyAny>,
    version_args: &Bound<'py, PyAny>,
    import_kwargs: &Bound<'py, PyAny>,
    catch: &Bound<'py, PyAny>,
    global_missing: &Bound<'py, PyAny>,
    global_old: &Bound<'py, PyAny>,
    importer: &Bound<'py, PyAny>,
    caller: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let warn_old = warning_enabled(global_old, warn_old, true)?;
    let warn_missing = warning_enabled(global_missing, warn_missing, false)?;
    if minimum_python.is_truthy()?
        && py
            .import("sys")?
            .getattr("version_info")?
            .lt(minimum_python)?
    {
        if warn_old {
            let parts = py
                .import("builtins")?
                .getattr("map")?
                .call1((py.import("builtins")?.getattr("str")?, minimum_python))?;
            let version = ".".into_pyobject(py)?.call_method1("join", (parts,))?;
            warning(
                py,
                format!(
                    "Python version is too old to use {} ({} or newer required)",
                    module.str()?,
                    version.str()?
                ),
            )?;
        }
        return Ok(py.None().into_bound(py));
    }
    let imported = (|| -> PyResult<Bound<'py, PyAny>> {
        // The callback is only __import__(name, **kwargs), preserving Python's
        // mapping expansion, fromlist, and argument-validation semantics.
        let imported = importer.call1((module, import_kwargs))?;
        let fromlist = import_kwargs.call_method1("get", ("fromlist", PyTuple::empty(py)))?;
        for item in fromlist.try_iter()? {
            if item?.eq("collections")? && imported.getattr("__name__")?.eq("matplotlib")? {
                let name = format!("{}.collections", module.str()?);
                py.import("builtins")?
                    .getattr("__import__")?
                    .call1((name,))?;
            }
        }
        Ok(imported)
    })();
    let imported = match imported {
        Ok(imported) => imported,
        Err(error) if error.is_instance_of::<PyImportError>(py) => {
            if warn_missing {
                warning(py, format!("{} module is not installed", module.str()?))?;
            }
            return Ok(py.None().into_bound(py));
        }
        Err(error) => {
            if !error.matches(py, catch)? {
                return Err(error);
            }
            if warn_missing {
                warning(
                    py,
                    format!(
                        "{} module could not be used ({})",
                        module.str()?,
                        error.value(py).repr()?
                    ),
                )?;
            }
            return Ok(py.None().into_bound(py));
        }
    };
    if minimum_module.is_truthy()? {
        let mut actual = py
            .import("builtins")?
            .getattr("getattr")?
            .call1((&imported, version_attr))?;
        if !version_args.is_none() {
            actual = caller.call1((&actual, version_args))?;
        }
        if version_tuple(py, &actual)?.lt(version_tuple(py, minimum_module)?)? {
            if warn_old {
                let pretty = if minimum_module.is_instance_of::<pyo3::types::PyTuple>()
                    || minimum_module.is_instance_of::<pyo3::types::PyList>()
                {
                    let parts = py
                        .import("builtins")?
                        .getattr("map")?
                        .call1((py.import("builtins")?.getattr("str")?, minimum_module))?;
                    ".".into_pyobject(py)?
                        .call_method1("join", (parts,))?
                        .str()?
                        .to_string()
                } else {
                    minimum_module.str()?.to_string()
                };
                warning(
                    py,
                    format!(
                        "{} version is too old to use ({} or newer required)",
                        module.str()?,
                        pretty
                    ),
                )?;
            }
            return Ok(py.None().into_bound(py));
        }
    }
    Ok(imported)
}

/// SymPy 1.14's ground-type choice (`sympy.external.gmpy`), made once per
/// process: FLINT when `SYMPY_GROUND_TYPES` is `flint`, or `auto` (the
/// default) with a tested python-flint (0.6 to 0.10) importable. The
/// dialect uses it only to pick SymPy's FLINT-dependent formats (`DFM`);
/// the arithmetic stays in the engine and python-flint stays optional.
pub(crate) fn flint_ground_types(py: Python<'_>) -> bool {
    static FLINT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FLINT.get_or_init(|| {
        let setting = std::env::var("SYMPY_GROUND_TYPES")
            .unwrap_or_else(|_| "auto".into())
            .to_ascii_lowercase();
        if !matches!(setting.as_str(), "auto" | "flint") {
            return false;
        }
        let Ok(flint) = py.import("flint") else {
            return false;
        };
        let Some(version) = flint
            .getattr("__version__")
            .ok()
            .and_then(|v| v.extract::<String>().ok())
        else {
            return false;
        };
        let mut parts = version.split('.');
        let tested = matches!(
            (parts.next(), parts.next()),
            (Some("0"), Some("6" | "7" | "8" | "9" | "10"))
        );
        tested || setting == "flint"
    })
}

/// `"flint"` or `"python"`: the ground types the SymPy dialect presents.
#[pyfunction]
fn _ground_types(py: Python<'_>) -> &'static str {
    if flint_ground_types(py) {
        "flint"
    } else {
        "python"
    }
}

pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(_external_import, module)?)?;
    module.add_function(wrap_pyfunction!(_ground_types, module)?)?;
    Ok(())
}
