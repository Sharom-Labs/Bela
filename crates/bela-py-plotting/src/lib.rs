//! Python plotting glue, compiled separately from the full native adapter.
//!
//! The extension owns the native operation registry and the interval Python
//! class. The hooks below let plotting use them without linking against the
//! registry (and rebuilding for changes to unrelated engine areas).

use std::sync::OnceLock;

use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_plotting::intervalmath::Interval;

mod plotting;

type Call = fn(Python<'_>, &str, &Bound<'_, PyTuple>) -> PyResult<Py<PyAny>>;
type WrapInterval = for<'py> fn(Python<'py>, Interval) -> PyResult<Bound<'py, PyAny>>;
type HasAttr = fn(&Bound<'_, PyAny>, &str) -> PyResult<bool>;
type SourceStr = fn(&Bound<'_, PyAny>) -> PyResult<String>;
type Fill = fn(&Bound<'_, PyModule>) -> PyResult<()>;

/// Services supplied by the Python extension, which owns their implementation.
pub struct Host {
    /// Call one of the internal plotting operations with positional arguments.
    pub call: Call,
    /// Allocate the extension's shared Python interval type.
    pub wrap_interval: WrapInterval,
    /// Attribute lookup with the extension's optional-attribute semantics.
    pub has_attr: HasAttr,
    /// The expression's original relation structure for the code translator.
    pub source_str: SourceStr,
}

static HOST: OnceLock<Host> = OnceLock::new();

fn host() -> &'static Host {
    HOST.get()
        .expect("plotting host initialized before registration")
}

/// Install the extension hooks and return the plotting submodule initializers.
pub fn submodules(host: Host) -> [(&'static str, Fill); 6] {
    HOST.get_or_init(|| host);
    plotting::submodules()
}
