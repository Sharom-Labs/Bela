//! SymPy's `stringPict` and `prettyForm` for Python: a Rust base class
//! holding the picture ([`PictBase`]), with the layout operations as its
//! methods. The Python classes in `sympy_bela.printing.pretty.stringpict`
//! subclass it, adding the constructors and the operators that take any
//! number of operands (`prettyForm.__mul__(*factors)`).

use crate::attr::AttrExt as _;
use pyo3::exceptions::{PyAttributeError, PyTypeError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString, PyTuple};
use bela_printing::pretty::stringpict::Laid;
use bela_printing::pretty::stringpict::Pict;
use bela_printing::pretty::stringpict::equal_lengths;

/// The base class of `stringPict`: a picture, its baseline and its
/// binding power (None for a plain picture).
#[pyclass(
    subclass,
    module = "sympy_bela.printing.pretty.stringpict",
    name = "_PictBase"
)]
pub(crate) struct PictBase {
    pub(crate) pict: Pict,
}

/// The Python class `name` of `sympy_bela.printing.pretty.stringpict`.
fn class<'py>(py: Python<'py>, prettyform: bool) -> PyResult<Bound<'py, PyAny>> {
    static PF: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    static SP: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    let (cell, name) = if prettyform {
        (&PF, "prettyForm")
    } else {
        (&SP, "stringPict")
    };
    cell.get_or_try_init(py, || {
        Ok::<_, PyErr>(
            py.import("sympy_bela.printing.pretty.stringpict")?
                .getattr(name)?
                .unbind(),
        )
    })
    .map(|c| c.bind(py).clone())
}

/// A Python `prettyForm` (or `stringPict`, for a plain picture) holding
/// `p`.
pub(crate) fn to_py(py: Python<'_>, p: Pict) -> PyResult<Bound<'_, PyAny>> {
    let cls = class(py, p.binding.is_some())?;
    let obj = cls.call_method1(intern!(py, "__new__"), (&cls,))?;
    obj.cast::<PictBase>()?.borrow_mut().pict = p;
    Ok(obj)
}

/// The picture a Python object holds: a `stringPict`, or a string drawn
/// as itself.
pub(crate) fn from_py(obj: &Bound<'_, PyAny>) -> PyResult<Pict> {
    if let Ok(p) = obj.cast::<PictBase>() {
        return Ok(p.borrow().pict.clone());
    }
    if let Ok(s) = obj.cast::<PyString>() {
        return Ok(Pict::new(s.to_str()?, 0));
    }
    Err(PyTypeError::new_err(format!(
        "expected a stringPict, got {}",
        obj.get_type().name()?
    )))
}

/// An argument of the layout operations: a picture, or a string (`LINE`,
/// the string `'line'`, is the line of `stack`).
use bela_printing::pretty::slim_pr2::Arg;

fn args_of(args: &Bound<'_, PyTuple>) -> PyResult<Vec<Arg>> {
    args.iter()
        .map(|a| match a.cast::<PyString>() {
            Ok(s) => Ok(Arg::Str(s.to_str()?.to_string())),
            Err(_) => from_py(&a).map(Arg::Pict),
        })
        .collect()
}

/// `(string, baseline)` as a Python tuple.
fn laid_py(py: Python<'_>, (s, b): Laid) -> PyResult<Bound<'_, PyTuple>> {
    PyTuple::new(
        py,
        [
            s.into_pyobject(py)?.into_any(),
            b.into_pyobject(py)?.into_any(),
        ],
    )
}

/// `stringPict.next(*args)`.
pub(crate) fn next_laid(args: &Bound<'_, PyTuple>) -> PyResult<Laid> {
    bela_printing::pretty::slim_pr2::next(&args_of(args)?).map_err(crate::err)
}

/// `stringPict.stack(*args)`.
fn stack_laid(args: &Bound<'_, PyTuple>) -> PyResult<Laid> {
    bela_printing::pretty::slim_pr2::stack(&args_of(args)?).map_err(crate::err)
}

/// The tuple `args` with `first` before it.
fn with_first<'py>(
    first: &Bound<'py, PyAny>,
    args: &Bound<'py, PyTuple>,
) -> PyResult<Bound<'py, PyTuple>> {
    let mut v = vec![first.clone()];
    v.extend(args.iter());
    PyTuple::new(first.py(), v)
}

/// The tuple `args` with `last` after it.
fn with_last<'py>(
    args: &Bound<'py, PyTuple>,
    last: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyTuple>> {
    let mut v: Vec<Bound<'py, PyAny>> = args.iter().collect();
    v.push(last.clone());
    PyTuple::new(last.py(), v)
}

/// `stringpict._GLOBAL_WRAP_LINE`, if set.
pub(crate) fn global_wrap_line(py: Python<'_>) -> PyResult<Option<bool>> {
    let m = py.import("sympy_bela.printing.pretty.stringpict")?;
    match m.get_attr_opt(intern!(py, "_GLOBAL_WRAP_LINE"))? {
        Some(v) if !v.is_none() => Ok(Some(v.is_truthy()?)),
        _ => Ok(None),
    }
}

/// `shutil.get_terminal_size(fallback=(0, 0)).columns`.
pub(crate) fn terminal_width(py: Python<'_>) -> PyResult<i64> {
    let kw = PyDict::new(py);
    kw.set_item("fallback", (0, 0))?;
    py.import("shutil")?
        .getattr("get_terminal_size")?
        .call((), Some(&kw))?
        .getattr("columns")?
        .extract()
}

#[pymethods]
impl PictBase {
    #[new]
    #[pyo3(signature = (*_args, **_kwargs))]
    fn py_new(_args: &Bound<'_, PyTuple>, _kwargs: Option<&Bound<'_, PyDict>>) -> PictBase {
        PictBase {
            pict: Pict::new("", 0),
        }
    }

    /// Sets the picture from a string (`stringPict.__init__`).
    #[pyo3(signature = (s, baseline=0, binding=None))]
    fn _set(&mut self, s: &str, baseline: i64, binding: Option<i64>) {
        self.pict = Pict::new(s, baseline);
        self.pict.binding = binding;
    }

    /// Pickle state: the picture's fields (its function application as
    /// two pictures) and the instance attributes, as SymPy's objects carry
    /// them in `__dict__`.
    fn __getstate__<'py>(slf: &Bound<'py, Self>) -> PyResult<Bound<'py, PyTuple>> {
        let py = slf.py();
        let p = slf.borrow().pict.clone();
        let func = match &p.func {
            Some(fa) => {
                PyTuple::new(py, [to_py(py, fa.0.clone())?, to_py(py, fa.1.clone())?])?.into_any()
            }
            None => py.None().into_bound(py),
        };
        let dict = slf
            .get_attr_opt(intern!(py, "__dict__"))?
            .unwrap_or_else(|| py.None().into_bound(py));
        PyTuple::new(
            py,
            [
                p.s.into_pyobject(py)?.into_any(),
                PyList::new(py, &p.picture)?.into_any(),
                p.baseline.into_pyobject(py)?.into_any(),
                p.binding.into_pyobject(py)?.into_any(),
                func,
                dict,
            ],
        )
    }

    fn __setstate__(slf: &Bound<'_, Self>, state: &Bound<'_, PyTuple>) -> PyResult<()> {
        let py = slf.py();
        let func = state.get_item(4)?;
        let func = if func.is_none() {
            None
        } else {
            let f = func.get_item(0)?.cast::<PictBase>()?.borrow().pict.clone();
            let a = func.get_item(1)?.cast::<PictBase>()?.borrow().pict.clone();
            Some(Box::new((f, a)))
        };
        slf.borrow_mut().pict = Pict {
            s: state.get_item(0)?.extract()?,
            picture: state.get_item(1)?.extract()?,
            baseline: state.get_item(2)?.extract()?,
            binding: state.get_item(3)?.extract()?,
            func,
        };
        let dict = state.get_item(5)?;
        if !dict.is_none() {
            slf.getattr(intern!(py, "__dict__"))?
                .call_method1(intern!(py, "update"), (dict,))?;
        }
        Ok(())
    }

    #[getter]
    fn s(&self) -> String {
        self.pict.s.clone()
    }

    #[setter]
    fn set_s(&mut self, s: String) {
        self.pict.s = s;
    }

    #[getter]
    fn picture<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        PyList::new(py, &self.pict.picture)
    }

    #[setter]
    fn set_picture(&mut self, lines: Vec<String>) {
        self.pict.picture = lines;
    }

    #[getter]
    fn baseline(&self) -> i64 {
        self.pict.baseline
    }

    #[setter]
    fn set_baseline(&mut self, b: i64) {
        self.pict.baseline = b;
    }

    #[getter]
    fn binding(&self) -> Option<i64> {
        self.pict.binding
    }

    #[setter]
    fn set_binding(&mut self, b: Option<i64>) {
        self.pict.binding = b;
    }

    #[getter(prettyFunc)]
    fn pretty_func<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match &self.pict.func {
            Some(f) => to_py(py, f.0.clone()),
            None => Err(PyAttributeError::new_err("prettyFunc")),
        }
    }

    #[setter(prettyFunc)]
    fn set_pretty_func(&mut self, f: &Bound<'_, PyAny>) -> PyResult<()> {
        let f = from_py(f)?;
        let args = self
            .pict
            .func
            .as_ref()
            .map_or_else(|| Pict::atom(""), |p| p.1.clone());
        self.pict.func = Some(Box::new((f, args)));
        Ok(())
    }

    #[getter(prettyArgs)]
    fn pretty_args<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match &self.pict.func {
            Some(f) => to_py(py, f.1.clone()),
            None => Err(PyAttributeError::new_err("prettyArgs")),
        }
    }

    #[setter(prettyArgs)]
    fn set_pretty_args(&mut self, a: &Bound<'_, PyAny>) -> PyResult<()> {
        let a = from_py(a)?;
        let f = self
            .pict
            .func
            .as_ref()
            .map_or_else(|| Pict::atom(""), |p| p.0.clone());
        self.pict.func = Some(Box::new((f, a)));
        Ok(())
    }

    /// `equalLengths(lines)`: the lines centered to the widest.
    #[staticmethod]
    #[pyo3(name = "equalLengths")]
    fn equal_lengths(lines: Vec<String>) -> Vec<String> {
        equal_lengths(lines)
    }

    /// The height of the picture in lines.
    fn height(&self) -> i64 {
        self.pict.height()
    }

    /// The width of the picture in columns.
    fn width(&self) -> i64 {
        self.pict.width()
    }

    /// `next(*args)`: the pictures side by side, as `(string, baseline)`.
    #[staticmethod]
    #[pyo3(signature = (*args))]
    fn next<'py>(py: Python<'py>, args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyTuple>> {
        laid_py(py, next_laid(args)?)
    }

    /// `stack(*args)`: the pictures on top of each other, centered.
    #[staticmethod]
    #[pyo3(signature = (*args))]
    fn stack<'py>(py: Python<'py>, args: &Bound<'py, PyTuple>) -> PyResult<Bound<'py, PyTuple>> {
        laid_py(py, stack_laid(args)?)
    }

    /// `right(*args)`: pictures after this one.
    #[pyo3(signature = (*args))]
    fn right<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let all = with_first(slf.as_any(), args)?;
        laid_py(slf.py(), next_laid(&all)?)
    }

    /// `left(*args)`: pictures before this one.
    #[pyo3(signature = (*args))]
    fn left<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let all = with_last(args, slf.as_any())?;
        laid_py(slf.py(), next_laid(&all)?)
    }

    /// `below(*args)`: pictures under this one, which keeps its baseline.
    #[pyo3(signature = (*args))]
    fn below<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let all = with_first(slf.as_any(), args)?;
        let (s, _) = stack_laid(&all)?;
        laid_py(slf.py(), (s, slf.borrow().pict.baseline))
    }

    /// `above(*args)`: pictures over this one, which keeps its baseline.
    #[pyo3(signature = (*args))]
    fn above<'py>(
        slf: &Bound<'py, Self>,
        args: &Bound<'py, PyTuple>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let all = with_last(args, slf.as_any())?;
        let (s, _) = stack_laid(&all)?;
        let p = &slf.borrow().pict;
        let b = p.baseline_below(&s);
        laid_py(slf.py(), (s, b))
    }

    /// `parens(left='(', right=')', ifascii_nougly=False)`.
    #[pyo3(signature = (left=Some("(".to_string()), right=Some(")".to_string()), ifascii_nougly=false))]
    fn parens<'py>(
        &self,
        py: Python<'py>,
        left: Option<String>,
        right: Option<String>,
        ifascii_nougly: bool,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let laid = bela_printing::pretty::slim_pr2::parens(
            &self.pict,
            left.as_deref(),
            right.as_deref(),
            ifascii_nougly,
        )
        .map_err(crate::err)?;
        laid_py(py, laid)
    }

    /// `leftslash()`: a slash as tall as the picture before it.
    fn leftslash<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        laid_py(py, self.pict.leftslash())
    }

    /// `root(n=None)`, which SymPy leaves broken (it raises).
    #[pyo3(signature = (n=None))]
    fn root(&self, n: Option<&Bound<'_, PyAny>>) -> PyResult<()> {
        let _ = n;
        Err(crate::err(bela_printing::pretty::slim_pr2::broken_root()))
    }

    /// `render(*args, **kwargs)`: the picture as a string, cut into
    /// screens of `num_columns` columns with `wrap_line`.
    #[pyo3(signature = (*_args, **kwargs))]
    fn render(
        slf: &Bound<'_, Self>,
        _args: &Bound<'_, PyTuple>,
        kwargs: Option<&Bound<'_, PyDict>>,
    ) -> PyResult<String> {
        let py = slf.py();
        let _borrow = slf.borrow();
        crate::printing::slim_pr2::call(
            py,
            "slim_pr2.pretty.render",
            vec![
                slf.clone().into_any().unbind(),
                kwargs
                    .map(|kw| kw.clone().into_any().unbind())
                    .unwrap_or_else(|| py.None()),
            ],
            None,
        )?
        .extract()
    }

    /// The terminal width, or 0.
    fn terminal_width(&self, py: Python<'_>) -> PyResult<i64> {
        terminal_width(py)
    }

    fn __eq__(&self, o: &Bound<'_, PyAny>) -> PyResult<bool> {
        if let Ok(s) = o.cast::<PyString>() {
            return Ok(self.pict.is(s.to_str()?));
        }
        if let Ok(p) = o.cast::<PictBase>() {
            return Ok(p.borrow().pict.picture == self.pict.picture);
        }
        Ok(false)
    }

    fn __ne__(&self, o: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(!self.__eq__(o)?)
    }

    fn __hash__(slf: &Bound<'_, Self>) -> isize {
        slf.as_ptr() as isize >> 4
    }

    fn __str__(&self) -> String {
        self.pict.joined()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let r = PyString::new(py, &self.pict.joined()).repr()?.to_string();
        Ok(match self.pict.binding {
            Some(b) => format!("prettyForm({r},{},{b})", self.pict.baseline),
            None => format!("stringPict({r},{})", self.pict.baseline),
        })
    }

    fn __getitem__<'py>(
        &self,
        py: Python<'py>,
        index: &Bound<'py, PyAny>,
    ) -> PyResult<Bound<'py, PyAny>> {
        PyList::new(py, &self.pict.picture)?
            .as_any()
            .get_item(index)
    }

    fn __len__(&self) -> usize {
        self.pict.s.chars().count()
    }
}
