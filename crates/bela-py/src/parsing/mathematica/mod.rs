//! `parse_mathematica` (SymPy's `MathematicaParser.parse`): bindings of
//! the engine's tokenizer and full-form parser (`bela_parsing`), and the
//! conversion of full-form lists to SymPy objects; plus the FullForm-string
//! helpers.
mod convert;
mod old;
use pyo3::exceptions::{
    PyIndexError, PyKeyError, PyNotImplementedError, PyRuntimeError, PySyntaxError, PyTypeError,
    PyValueError,
};
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyList, PyString};
use bela_parsing::mathematica::{self as mma, Fail, Tok};

type Obj<'py> = Bound<'py, PyAny>;

fn identifier_version(py: Python<'_>) -> PyResult<mma::IdentifierVersion> {
    static VERSION: PyOnceLock<mma::IdentifierVersion> = PyOnceLock::new();
    Ok(*VERSION.get_or_try_init(py, || {
        let version: String = py
            .import("unicodedata")?
            .getattr("unidata_version")?
            .extract()?;
        mma::identifier_version(&version).map_err(fail)
    })?)
}

#[pyfunction]
fn _mma_literal_pattern(py: Python<'_>) -> PyResult<String> {
    Ok(identifier_version(py)?.literal_pattern())
}

/// The Python exception of an engine parser error.
pub(super) fn fail(f: Fail) -> PyErr {
    match f {
        Fail::Syntax(m) => PySyntaxError::new_err(m),
        Fail::Value(m) => PyValueError::new_err(m),
        Fail::Key(m) => PyKeyError::new_err(m),
        Fail::Type(m) => PyTypeError::new_err(m),
        Fail::Index(m) => PyIndexError::new_err(m),
        Fail::Runtime(m) => PyRuntimeError::new_err(m),
        Fail::Unsupported(m) => PyNotImplementedError::new_err(m),
        Fail::Core(e) => crate::err(e),
    }
}

fn to_py<'py>(py: Python<'py>, t: &Tok) -> PyResult<Obj<'py>> {
    match t {
        Tok::S(v) => Ok(PyString::new(py, v).into_any()),
        Tok::L(v) => {
            let items = v
                .iter()
                .map(|x| to_py(py, x))
                .collect::<PyResult<Vec<_>>>()?;
            Ok(PyList::new(py, items)?.into_any())
        }
    }
}

struct TokenCodec<'py>(Python<'py>);
impl bela_native::ops::slim_vc1_mathematica_tokens::TokenCodec for TokenCodec<'_> {
    fn text(
        &self,
        _: &bela_native::Ctx<'_>,
        value: &bela_native::Value,
    ) -> bela_native::Result<Option<String>> {
        let object = crate::native::value_to_py(self.0, value.clone(), None).map_err(|error| {
            bela_native::NativeError::from(crate::foreign_errors::foreign(error))
        })?;
        Ok(object.cast::<PyString>().ok().map(ToString::to_string))
    }
    fn next(
        &self,
        _: &bela_native::Ctx<'_>,
        iterator: &bela_native::Value,
    ) -> bela_native::Result<Option<bela_native::Value>> {
        bela_native::ops::slim_vc1_geometry::ArgumentCodec::next(
            &crate::geometry::Codec(self.0),
            iterator,
        )
    }
}
fn from_py(v: &Obj<'_>) -> PyResult<Tok> {
    let py = v.py();
    let value = crate::native::convert::retained_value(v);
    crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_vc1_mathematica_tokens::token_with(c, &value, &TokenCodec(py))
    })
}
fn from_py_list(v: &Obj<'_>) -> PyResult<Vec<Tok>> {
    Ok(bela_native::ops::slim_vc1_mathematica_tokens::token_list(
        from_py(v)?,
    ))
}

#[pyfunction]
fn _mma_named_characters(source: &str) -> PyResult<String> {
    Ok(mma::named_characters_to_unicode(source)
        .map_err(fail)?
        .into_owned())
}

#[pyfunction]
fn _mma_source_fullform<'py>(py: Python<'py>, source: &str) -> PyResult<Obj<'py>> {
    let node = mma::fullform_version(source, identifier_version(py)?).map_err(fail)?;
    to_py(py, &node)
}

#[pyfunction]
fn _mma_tokens<'py>(py: Python<'py>, code: &str) -> PyResult<Obj<'py>> {
    let toks = mma::tokenize_version(code, identifier_version(py)?).map_err(fail)?;
    to_py(py, &Tok::L(toks))
}

#[pyfunction]
fn _mma_fullformlist<'py>(tokens: &Obj<'py>) -> PyResult<Obj<'py>> {
    let t = mma::fullformlist(from_py_list(tokens)?).map_err(fail)?;
    to_py(tokens.py(), &t)
}

#[pyfunction]
#[pyo3(signature = (tokens, inside_enclosure=false))]
fn _mma_parse_after_braces<'py>(tokens: &Obj<'py>, inside_enclosure: bool) -> PyResult<Obj<'py>> {
    let mut v = from_py_list(tokens)?;
    let t = mma::parse_after_braces(&mut v, inside_enclosure).map_err(fail)?;
    to_py(tokens.py(), &t)
}

#[pyfunction]
fn _mma_is_op(token: &Obj<'_>) -> PyResult<bool> {
    Ok(mma::is_op_version(
        &from_py(token)?,
        identifier_version(token.py())?,
    ))
}

#[pyfunction]
fn _mma_get_neg<'py>(x: &Obj<'py>) -> PyResult<Obj<'py>> {
    to_py(x.py(), &mma::neg(from_py(x)?))
}

#[pyfunction]
fn _mma_get_inv<'py>(x: &Obj<'py>) -> PyResult<Obj<'py>> {
    to_py(x.py(), &mma::inv(from_py(x)?))
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    old::register(m)?;
    convert::register(m)?;
    m.add_function(wrap_pyfunction!(_mma_named_characters, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_source_fullform, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_literal_pattern, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_tokens, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_fullformlist, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_parse_after_braces, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_is_op, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_get_neg, m)?)?;
    m.add_function(wrap_pyfunction!(_mma_get_inv, m)?)?;
    Ok(())
}
