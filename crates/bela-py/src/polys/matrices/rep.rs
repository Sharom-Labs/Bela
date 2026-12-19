//! The Python matrix objects and their Rust values: `DDM` (a list of row
//! lists), `SDM` (a dict of row dicts) and `DomainMatrix` (a `rep` of
//! either), all shells defined in `python/sympy_bela/polys/matrices`.

use std::collections::BTreeMap;
use std::sync::Mutex;

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList, PyType};
use bela_polys::domain::{Coef, Dom};
use bela_polys::matrices::{DMError, DMat, Rep, SMat, SRow};

use crate::native::convert::retained_value;
use crate::polys::domains::convert::to_py;
use crate::polys::domains::{dom_of, wrap_dom};
use bela_native::ops::slim_po4_matrix_input;

struct Classes {
    ddm: Py<PyType>,
    sdm: Py<PyType>,
    dm: Py<PyType>,
}

static CLASSES: Mutex<Option<Classes>> = Mutex::new(None);

/// Register the Python classes `DDM`, `SDM` and `DomainMatrix`.
#[pyfunction]
pub fn _register_matrix_classes(ddm: Py<PyType>, sdm: Py<PyType>, dm: Py<PyType>) {
    *CLASSES.lock().unwrap() = Some(Classes { ddm, sdm, dm });
}

fn class<'py>(py: Python<'py>, which: u8) -> PyResult<Bound<'py, PyType>> {
    let g = CLASSES.lock().unwrap();
    let c = g.as_ref().ok_or_else(|| {
        pyo3::exceptions::PyRuntimeError::new_err("matrix classes not registered")
    })?;
    Ok(match which {
        0 => c.ddm.bind(py).clone(),
        1 => c.sdm.bind(py).clone(),
        _ => c.dm.bind(py).clone(),
    })
}

pub(crate) fn ddm_class(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    class(py, 0)
}

pub(crate) fn sdm_class(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    class(py, 1)
}

pub(crate) fn dm_class(py: Python<'_>) -> PyResult<Bound<'_, PyType>> {
    class(py, 2)
}

/// The `DFM` shell class (`sympy_bela.polys.matrices._dfm.DFM`, a list of rows).
pub(crate) fn dfm_class(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    static DFM: pyo3::sync::PyOnceLock<Py<PyType>> = pyo3::sync::PyOnceLock::new();
    DFM.import(py, "sympy_bela.polys.matrices._dfm", "DFM")
}

/// Whether `obj` is a `DFM` (stored, like a `DDM`, as a list of rows).
pub(crate) fn is_dfm(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    Ok(obj.is_instance_of::<PyList>() && obj.is_instance(dfm_class(obj.py())?.as_any())?)
}

/// The exception of a matrix error, from `sympy_bela.polys.matrices.exceptions`
/// (or the builtin or domain exception it stands for).
pub(crate) fn dm_err(e: DMError) -> PyErr {
    let (cls, msg) = match e {
        DMError::BadInput(m) => ("DMBadInputError", m),
        DMError::Domain(m) => ("DMDomainError", m),
        DMError::NotAField(m) => ("DMNotAField", m),
        DMError::Format(m) => ("DMFormatError", m),
        DMError::NonInvertible(m) => ("DMNonInvertibleMatrixError", m),
        DMError::Rank(m) => ("DMRankError", m),
        DMError::Shape(m) => ("DMShapeError", m),
        DMError::NonSquare(m) => ("DMNonSquareMatrixError", m),
        DMError::Value(m) => ("DMValueError", m),
        DMError::NotImplemented(m) => return pyo3::exceptions::PyNotImplementedError::new_err(m),
        DMError::PyValue(m) => return pyo3::exceptions::PyValueError::new_err(m),
        DMError::PyType(m) => return pyo3::exceptions::PyTypeError::new_err(m),
        DMError::ZeroDivision(m) => return pyo3::exceptions::PyZeroDivisionError::new_err(m),
        DMError::Poly(e) => return crate::polys::domains::errors::poly_error(e),
    };
    raise(cls, msg)
}

/// An instance of `sympy_bela.polys.matrices.exceptions.<cls>`.
pub(crate) fn raise(cls: &str, msg: String) -> PyErr {
    crate::host_attach(|py| {
        match py
            .import("sympy_bela.polys.matrices.exceptions")
            .and_then(|m| m.getattr(cls))
            .and_then(|c| {
                if msg.is_empty() {
                    c.call0()
                } else {
                    c.call1((msg,))
                }
            }) {
            Ok(exc) => PyErr::from_value(exc),
            Err(e) => e,
        }
    })
}

/// The domain of a matrix object (its `domain` attribute).
pub(crate) fn mat_dom(obj: &Bound<'_, PyAny>) -> PyResult<Dom> {
    dom_of(&obj.getattr(intern!(obj.py(), "domain"))?)
}

/// The `(rows, cols)` of a matrix object.
pub(crate) fn mat_shape(obj: &Bound<'_, PyAny>) -> PyResult<(usize, usize)> {
    obj.getattr(intern!(obj.py(), "shape"))?.extract()
}

/// Borrow the live frontend fields; conversion and retry policy are shared.
pub(crate) fn read_ddm(obj: &Bound<'_, PyAny>) -> PyResult<DMat> {
    crate::native::with_ctx(obj.py(), |c| {
        slim_po4_matrix_input::dense(c, &retained_value(obj))
    })
}

pub(crate) fn read_sdm(obj: &Bound<'_, PyAny>) -> PyResult<SMat> {
    crate::native::with_ctx(obj.py(), |c| {
        slim_po4_matrix_input::sparse(c, &retained_value(obj))
    })
}

pub(crate) fn read_dod(d: &Bound<'_, PyDict>, dom: &Dom) -> PyResult<BTreeMap<usize, SRow>> {
    crate::native::with_ctx(d.py(), |c| {
        slim_po4_matrix_input::sparse_rows(c, &retained_value(d.as_any()), dom)
    })
}

/// Whether `obj` is a `DDM` (else an `SDM`).
pub(crate) fn is_ddm(obj: &Bound<'_, PyAny>) -> bool {
    obj.is_instance_of::<PyList>()
}

/// The value of a `DDM` or `SDM`.
pub(crate) fn read_rep(obj: &Bound<'_, PyAny>) -> PyResult<Rep> {
    if is_ddm(obj) {
        Ok(Rep::Dense(read_ddm(obj)?))
    } else {
        Ok(Rep::Sparse(read_sdm(obj)?))
    }
}

/// The value of a `DomainMatrix`'s `rep`.
pub(crate) fn read_dm(obj: &Bound<'_, PyAny>) -> PyResult<Rep> {
    read_rep(&obj.getattr(intern!(obj.py(), "rep"))?)
}

/// The Python domain object for `dom`: `hint` when it is that domain (so
/// results keep their operands' domain objects), else a new one.
pub(crate) fn dom_obj<'py>(
    py: Python<'py>,
    dom: &Dom,
    hint: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(h) = hint {
        if let Ok(d) = dom_of(h) {
            if d == *dom {
                return Ok(h.clone());
            }
        }
    }
    wrap_dom(py, dom.clone())
}

fn hint_dom<'py>(like: Option<&Bound<'py, PyAny>>) -> Option<Bound<'py, PyAny>> {
    like.and_then(|o| o.getattr(intern!(o.py(), "domain")).ok())
}

/// A row list of Python elements.
pub(crate) fn row_list<'py>(
    py: Python<'py>,
    row: &[Coef],
    dom: &Dom,
) -> PyResult<Bound<'py, PyList>> {
    PyList::new(
        py,
        row.iter()
            .map(|e| to_py(py, e, dom))
            .collect::<PyResult<Vec<_>>>()?,
    )
}

/// A new `DDM` of a value; `like` (a matrix) lends its domain object.
pub(crate) fn ddm_obj<'py>(
    py: Python<'py>,
    m: &DMat,
    like: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let rows = PyList::empty(py);
    for r in &m.a {
        rows.append(row_list(py, r, &m.dom)?)?;
    }
    let d = dom_obj(py, &m.dom, hint_dom(like).as_ref())?;
    make_ddm(&ddm_class(py)?, &rows, (m.rows, m.cols), &d, false)
}

/// The slots `shape`, `rows`, `cols` and `domain` of a new `DDM`/`SDM`.
fn set_slots(
    obj: &Bound<'_, PyAny>,
    (m, n): (usize, usize),
    domain: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = obj.py();
    obj.setattr(intern!(py, "shape"), (m, n))?;
    obj.setattr(intern!(py, "rows"), m)?;
    obj.setattr(intern!(py, "cols"), n)?;
    obj.setattr(intern!(py, "domain"), domain)
}

/// `cls(rows, shape, domain)` for a `DDM` class. For `DDM` itself the
/// object is filled directly rather than through `__init__`, which
/// validates the rows and copies them (only when `copy`: the rows of a
/// result are new).
pub(crate) fn make_ddm<'py>(
    cls: &Bound<'py, PyType>,
    rows: &Bound<'py, PyList>,
    shape: (usize, usize),
    domain: &Bound<'py, PyAny>,
    copy: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    if !cls.is(&ddm_class(py)?) {
        return cls.call1((rows, shape, domain));
    }
    let obj = cls.call_method1(intern!(py, "__new__"), (cls,))?;
    let me = obj.cast::<PyList>()?;
    for r in rows.iter() {
        if copy {
            me.append(r.cast::<PyList>()?.get_slice(0, usize::MAX))?;
        } else {
            me.append(r)?;
        }
    }
    set_slots(&obj, shape, domain)?;
    Ok(obj)
}

/// `cls(elemsdict, shape, domain)` for an `SDM` class; for `SDM` itself
/// without `__init__` (which validates the indices).
pub(crate) fn make_sdm<'py>(
    cls: &Bound<'py, PyType>,
    elems: &Bound<'py, PyDict>,
    shape: (usize, usize),
    domain: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = cls.py();
    if !cls.is(&sdm_class(py)?) {
        return cls.call1((elems, shape, domain));
    }
    let obj = cls.call_method1(intern!(py, "__new__"), (cls,))?;
    obj.cast::<PyDict>()?.update(elems.as_mapping())?;
    set_slots(&obj, shape, domain)?;
    Ok(obj)
}

/// A dict of row dicts of Python elements.
pub(crate) fn dod_dict<'py>(
    py: Python<'py>,
    a: &BTreeMap<usize, SRow>,
    dom: &Dom,
) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    for (i, r) in a {
        let rd = PyDict::new(py);
        for (j, e) in r {
            rd.set_item(j, to_py(py, e, dom)?)?;
        }
        d.set_item(i, rd)?;
    }
    Ok(d)
}

/// A new `SDM` of a value.
pub(crate) fn sdm_obj<'py>(
    py: Python<'py>,
    m: &SMat,
    like: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    let d = dom_obj(py, &m.dom, hint_dom(like).as_ref())?;
    make_sdm(
        &sdm_class(py)?,
        &dod_dict(py, &m.a, &m.dom)?,
        (m.rows, m.cols),
        &d,
    )
}

/// A new `DDM` or `SDM`.
pub(crate) fn rep_obj<'py>(
    py: Python<'py>,
    r: &Rep,
    like: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    match r {
        Rep::Dense(m) => ddm_obj(py, m, like),
        Rep::Sparse(m) => sdm_obj(py, m, like),
    }
}

/// `DomainMatrix.from_rep(rep)` of a Python rep object.
pub(crate) fn dm_from_rep<'py>(rep: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = rep.py();
    let cls = dm_class(py)?;
    let obj = py
        .get_type::<PyAny>()
        .call_method1(intern!(py, "__new__"), (&cls,))?;
    let (shape, domain) = (intern!(py, "shape"), intern!(py, "domain"));
    obj.setattr(intern!(py, "rep"), rep)?;
    obj.setattr(shape, rep.getattr(shape)?)?;
    obj.setattr(domain, rep.getattr(domain)?)?;
    Ok(obj)
}

/// A new `DomainMatrix` of a value; `like` (a matrix) lends its domain
/// object.
pub(crate) fn dm_obj<'py>(
    py: Python<'py>,
    r: &Rep,
    like: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    if let Rep::Dense(m) = r
        && crate::native::with_ctx(py, |c| {
            Ok(c.host.flint_ground_types()
                && bela_native_polys::ops::polys_dfm::supports(c, &m.dom))
        })?
    {
        // SymPy's dense format under FLINT ground types.
        let rows = PyList::empty(py);
        for row in &m.a {
            rows.append(row_list(py, row, &m.dom)?)?;
        }
        let d = dom_obj(py, &m.dom, hint_dom(like).as_ref())?;
        return dm_from_rep(&dfm_class(py)?.call1((rows, (m.rows, m.cols), d))?);
    }
    dm_from_rep(&rep_obj(py, r, like)?)
}
