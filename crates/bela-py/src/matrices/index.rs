//! Indexing an explicit matrix as SymPy's `MatrixBase` does:
//! `M[i, j]`, `M[k]`, slices and index lists (`__getitem__`, `extract`,
//! `key2ij`, `key2bounds`), symbolic indices (a `MatrixElement`), and the
//! assignments of a mutable matrix (`__setitem__`, `copyin_matrix`,
//! `copyin_list`).

use pyo3::exceptions::{PyIndexError, PyNotImplementedError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyList, PySlice, PyTuple};
use bela_core::Expr;
use bela_matrices as matrices;
use bela_matrices::expressions::matexpr;

use super::rep::DenseRep;
use crate::{Out, err, require};

// Python indexing/assignment protocols stay in the view adapter. Constructor
// sequence policy lives in the shared native reader, not in this module.
fn is_sequence(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    use crate::attr::AttrExt as _;
    Ok(x.has_attr("__getitem__")?
        && x.has_attr("__iter__")?
        && !x.is_instance_of::<pyo3::types::PyString>()
        && !x.is_instance_of::<pyo3::types::PyDict>())
}

/// The shape and entries of a matrix object: a mutable matrix's
/// `DenseRep`, an immutable dense matrix's node, or the entries of an
/// immutable sparse one.
enum State<'py> {
    Rep(Bound<'py, DenseRep>),
    Node(Expr),
    Sparse(bela_core::matrix_data::Matrix),
}

impl<'py> State<'py> {
    fn of(obj: &Bound<'py, PyAny>) -> PyResult<Self> {
        if let Ok(rep) = obj.getattr("_storage") {
            if let Ok(rep) = rep.cast_into::<DenseRep>() {
                return Ok(State::Rep(rep));
            }
        }
        let e = require(obj)?;
        if matrices::expressions::is(&e, matrices::expressions::MatClass::ImmutableSparseMatrix) {
            return Ok(State::Sparse(
                matrices::immutable::to_matrix(&e).map_err(err)?,
            ));
        }
        Ok(State::Node(e))
    }

    fn shape(&self) -> PyResult<(usize, usize)> {
        Ok(match self {
            State::Rep(r) => {
                let r = r.borrow();
                let m = r.state()?;
                (m.rows, m.cols)
            }
            State::Node(e) => {
                let a = e.args();
                let d = |x: &Expr| match x.as_number() {
                    Some(bela_core::Number::Integer(i)) => i.to_i64().unwrap_or(0) as usize,
                    _ => 0,
                };
                (d(&a[0]), d(&a[1]))
            }
            State::Sparse(m) => (m.rows, m.cols),
        })
    }

    fn get(&self, k: usize) -> PyResult<Expr> {
        Ok(match self {
            State::Rep(r) => r
                .borrow()
                .state()?
                .data
                .get(k)
                .cloned()
                .ok_or_else(|| PyIndexError::new_err("matrix index out of range"))?,
            State::Node(e) => e.args()[2].args()[k].clone(),
            State::Sparse(m) => m.data[k].clone(),
        })
    }
}

fn index_of(x: &Bound<'_, PyAny>) -> PyResult<i64> {
    x.py()
        .import("operator")?
        .getattr("index")?
        .call1((x,))?
        .extract()
}

/// `a2idx(j, n)`.
fn a2idx(j: &Bound<'_, PyAny>, n: usize) -> PyResult<usize> {
    let mut v = match index_of(j) {
        Ok(v) => v,
        Err(_) => {
            return Err(PyIndexError::new_err(format!(
                "Invalid index a[{}]",
                j.repr()?
            )));
        }
    };
    let n = n as i64;
    if v < 0 {
        v += n;
    }
    if !(0..n).contains(&v) {
        return Err(PyIndexError::new_err(format!("Index out of range: a[{v}]")));
    }
    Ok(v as usize)
}

/// `range(n)[s]` of a slice.
fn slice_range(s: &Bound<'_, PySlice>, n: usize) -> PyResult<Vec<usize>> {
    let ix = s.indices(n as isize)?;
    let mut out = vec![];
    let mut k = ix.start;
    while (ix.step > 0 && k < ix.stop) || (ix.step < 0 && k > ix.stop) {
        out.push(k as usize);
        k += ix.step;
    }
    Ok(out)
}

/// `(i, j) = key`, as Python unpacks it.
fn unpack2<'py>(key: &Bound<'py, PyTuple>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
    match key.len() {
        2 => Ok((key.get_item(0)?, key.get_item(1)?)),
        n if n > 2 => Err(crate::cpython_messages::value_error(format!(
            "too many values to unpack (expected 2, got {n})"
        ))),
        n => Err(PyValueError::new_err(format!(
            "not enough values to unpack (expected 2, got {n})"
        ))),
    }
}

/// An index list for `extract`: booleans select, else each is an index.
fn index_list(xs: &Bound<'_, PyAny>, n: usize) -> PyResult<Vec<usize>> {
    let items: Vec<Bound<'_, PyAny>> = xs.try_iter()?.collect::<PyResult<_>>()?;
    if !items.is_empty() && items.iter().all(|x| x.is_instance_of::<PyBool>()) {
        let mut out = vec![];
        for (k, x) in items.iter().enumerate() {
            if x.is_truthy()? {
                out.push(a2idx(&(k as i64).into_pyobject(xs.py())?.into_any(), n)?);
            }
        }
        return Ok(out);
    }
    items.iter().map(|x| a2idx(x, n)).collect()
}

fn extract_lists(
    obj: &Bound<'_, PyAny>,
    st: &State<'_>,
    rows: Vec<usize>,
    cols: Vec<usize>,
) -> PyResult<Py<PyAny>> {
    let c = st.shape()?.1;
    let flat: Vec<Out> = rows
        .iter()
        .flat_map(|&i| cols.iter().map(move |&j| (i, j)))
        .map(|(i, j)| st.get(i * c + j).map(Out))
        .collect::<PyResult<_>>()?;
    Ok(obj
        .call_method1("_fromflat", (rows.len(), cols.len(), flat))?
        .unbind())
}

/// One index of `M[i, j]` as a list: a slice's range, a sequence's
/// indices, or the one index.
fn as_list(x: &Bound<'_, PyAny>, n: usize) -> PyResult<Vec<usize>> {
    if let Ok(s) = x.cast::<PySlice>() {
        return slice_range(s, n);
    }
    if is_sequence(x)? {
        return index_list(x, n);
    }
    // The sliced-index path calls extract([x], ...), so a scalar bool
    // is a one-item mask rather than an integer index.
    if x.is_instance_of::<PyBool>() {
        return if x.is_truthy()? {
            Ok(vec![a2idx(&0i64.into_pyobject(x.py())?.into_any(), n)?])
        } else {
            Ok(vec![])
        };
    }
    Ok(vec![a2idx(x, n)?])
}

fn symbolic(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    let expr = x.py().import("sympy_bela.core")?.getattr("Expr")?;
    Ok(x.is_instance(&expr)? && !x.getattr("is_number")?.is_truthy()?)
}

/// `M[key]`.
#[pyfunction]
fn _mat_getitem_key(obj: &Bound<'_, PyAny>, key: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let py = obj.py();
    let st = State::of(obj)?;
    let (rows, cols) = st.shape()?;
    if let Ok(t) = key.cast::<PyTuple>() {
        let (i, j) = unpack2(t)?;
        if let (Ok(ii), Ok(jj)) = (index_of(&i), index_of(&j)) {
            let (r, c) = (rows as i64, cols as i64);
            if (-r..r).contains(&ii) && (-c..c).contains(&jj) {
                let k = ii.rem_euclid(r) * c + jj.rem_euclid(c);
                return Ok(Out(st.get(k as usize)?)
                    .into_pyobject(py)?
                    .into_any()
                    .unbind());
            }
        }
        if symbolic(&i)? || symbolic(&j)? {
            let node = obj.call_method0("as_immutable")?;
            let e =
                matexpr::getitem(&require(&node)?, &require(&i)?, &require(&j)?).map_err(err)?;
            return Ok(Out(e).into_pyobject(py)?.into_any().unbind());
        }
        let (ri, cj) = (as_list(&i, rows)?, as_list(&j, cols)?);
        return extract_lists(obj, &st, ri, cj);
    }
    let n = rows * cols;
    if let Ok(s) = key.cast::<PySlice>() {
        let items: Vec<Out> = slice_range(s, n)?
            .into_iter()
            .map(|k| st.get(k).map(Out))
            .collect::<PyResult<_>>()?;
        return Ok(PyList::new(py, items)?.into_any().unbind());
    }
    if n == 0 {
        return Err(PyIndexError::new_err("list index out of range"));
    }
    let k = index_of(key)?;
    let r = k.div_euclid(cols as i64);
    if !(-(rows as i64)..rows as i64).contains(&r) {
        return Err(PyIndexError::new_err("index out of range"));
    }
    Ok(Out(st.get(k.rem_euclid(n as i64) as usize)?)
        .into_pyobject(py)?
        .into_any()
        .unbind())
}

/// A key as `key2ij` gives it: `(i or slice, j or slice)`, or the
/// `(start, stop)` of a flat slice.
enum Ij<'py> {
    Pair(Bound<'py, PyAny>, Bound<'py, PyAny>),
}

/// `M.key2ij(key)`.
fn key2ij<'py>(key: &Bound<'py, PyAny>, rows: usize, cols: usize) -> PyResult<Ij<'py>> {
    let py = key.py();
    let int = |v: i64| -> PyResult<Bound<'py, PyAny>> { Ok(v.into_pyobject(py)?.into_any()) };
    if is_sequence(key)? {
        if key.len()? != 2 {
            return Err(PyTypeError::new_err("key must be a sequence of length 2"));
        }
        let (k0, k1) = (key.get_item(0)?, key.get_item(1)?);
        let fix = |k: Bound<'py, PyAny>, n: usize| -> PyResult<Bound<'py, PyAny>> {
            if k.cast::<PySlice>().is_ok() {
                Ok(k)
            } else {
                int(a2idx(&k, n)? as i64)
            }
        };
        return Ok(Ij::Pair(fix(k0, rows)?, fix(k1, cols)?));
    }
    if let Ok(s) = key.cast::<PySlice>() {
        let ix = s.indices((rows * cols) as isize)?;
        return Ok(Ij::Pair(int(ix.start as i64)?, int(ix.stop as i64)?));
    }
    let k = a2idx(key, rows * cols)?;
    if cols == 0 {
        return Err(crate::cpython_messages::zero_division(
            "integer division or modulo by zero",
        ));
    }
    Ok(Ij::Pair(int((k / cols) as i64)?, int((k % cols) as i64)?))
}

/// `M.key2bounds(keys)` (Python's `slice.indices` bounds, which may be
/// negative).
fn key2bounds(
    keys: (&Bound<'_, PyAny>, &Bound<'_, PyAny>),
    rows: usize,
    cols: usize,
) -> PyResult<(i64, i64, i64, i64)> {
    let bounds = |k: &Bound<'_, PyAny>, n: usize| -> PyResult<(i64, i64)> {
        if let Ok(s) = k.cast::<PySlice>() {
            if n == 0 {
                return Ok((0, 0));
            }
            let ix = s.indices(n as isize)?;
            return Ok((ix.start as i64, ix.stop as i64));
        }
        let lo = a2idx(k, n)? as i64;
        Ok((lo, lo + 1))
    };
    let (rlo, rhi) = bounds(keys.0, rows)?;
    let (clo, chi) = bounds(keys.1, cols)?;
    Ok((rlo, rhi, clo, chi))
}

/// Store `value` (an expression) at `(i, j)` of a mutable matrix.
fn store(
    obj: &Bound<'_, PyAny>,
    rep: &Bound<'_, DenseRep>,
    i: usize,
    j: usize,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    if value.is_none() {
        return Err(crate::core::sympify::sympify_error(obj.py(), value, None));
    }
    let core = obj.py().import("sympy_bela.core")?;
    let mut falsy = false;
    if !value.is_instance(&core.getattr("Expr")?)? {
        if !value.is_instance(&core.getattr("Basic")?)? {
            let name = value.get_type().name()?.to_string();
            return Err(PyNotImplementedError::new_err(format!(
                "non-Expr objects in a Matrix: {name}"
            )));
        }
        // SymPy's deprecated non-Expr entry: stored in its EXRAW domain,
        // where an entry that is false (`EmptySet`) is a zero. The warning
        // points at the caller of `__setitem__`.
        let kw = pyo3::types::PyDict::new(obj.py());
        kw.set_item("stacklevel", 4)?;
        obj.py().import("sympy_bela.matrices.matrixbase")?.call_method(
            "_non_expr_warning",
            (),
            Some(&kw),
        )?;
        falsy = !value.is_truthy()?;
    }
    let value = require(value)?;
    rep.borrow().state()?.set_with_truth(i, j, value, falsy);
    Ok(())
}

/// `M.copyin_matrix(key, value)`.
fn copyin_matrix(
    obj: &Bound<'_, PyAny>,
    rep: &Bound<'_, DenseRep>,
    keys: (&Bound<'_, PyAny>, &Bound<'_, PyAny>),
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let (rows, cols) = {
        let r = rep.borrow();
        let m = r.state()?;
        (m.rows, m.cols)
    };
    let (rlo, rhi, clo, chi) = key2bounds(keys, rows, cols)?;
    let shape: (i64, i64) = value.getattr("shape")?.extract()?;
    if shape != (rhi - rlo, chi - clo) {
        let mismatch = obj
            .py()
            .import("sympy_bela.matrices.exceptions")?
            .getattr("ShapeError")?;
        return Err(PyErr::from_value(mismatch.call1((
            "\nThe Matrix `value` doesn't have the same dimensions as the in sub-\nMatrix given by `key`.",
        ))?));
    }
    let flat: Vec<Bound<'_, PyAny>> = value.call_method0("flat")?.extract()?;
    let (vr, vc) = (shape.0 as usize, shape.1 as usize);
    let (rlo, clo) = (rlo as usize, clo as usize);
    for i in 0..vr {
        for j in 0..vc {
            store(obj, rep, i + rlo, j + clo, &flat[i * vc + j])?;
        }
    }
    Ok(())
}

/// `M[key] = value` of a mutable matrix.
#[pyfunction]
fn _mat_setitem(
    obj: &Bound<'_, PyAny>,
    key: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let py = obj.py();
    let rep = obj.getattr("_storage")?.cast_into::<DenseRep>()?;
    let (rows, cols) = {
        let r = rep.borrow();
        let m = r.state()?;
        (m.rows, m.cols)
    };
    let base = py
        .import("sympy_bela.matrices.matrixbase")?
        .getattr("MatrixBase")?;
    let core = py.import("sympy_bela.core")?;
    let is_slice = key.cast::<PySlice>().is_ok();
    let Ij::Pair(i, j) = key2ij(key, rows, cols)?;
    let mut is_mat = value.is_instance(&base)?;
    let either_slice = i.cast::<PySlice>().is_ok() || j.cast::<PySlice>().is_ok();
    if either_slice {
        if is_mat {
            return copyin_matrix(obj, &rep, (&i, &j), value);
        }
        if !value.is_instance(&core.getattr("Expr")?)? && is_sequence(value)? {
            // `copyin_list`: the rows as a matrix of this class.
            let m = obj.get_type().call1((value,))?;
            return copyin_matrix(obj, &rep, (&i, &j), &m);
        }
        return Err(PyValueError::new_err(format!(
            "unexpected value: {}",
            value.str()?
        )));
    }
    let mut value = value.clone();
    if !is_mat && !value.is_instance(&core.getattr("Basic")?)? && is_sequence(&value)? {
        value = py
            .import("sympy_bela.matrices.dense")?
            .getattr("Matrix")?
            .call1((value,))?;
        is_mat = true;
    }
    let (iv, jv): (usize, usize) = (i.extract()?, j.extract()?);
    if is_mat {
        let slice = |a: usize, b: usize| -> PyResult<Bound<'_, PyAny>> {
            Ok(PySlice::new(py, a as isize, b as isize, 1).into_any())
        };
        let (ki, kj) = if is_slice {
            if cols == 0 {
                return Err(crate::cpython_messages::zero_division(
                    "integer division or modulo by zero",
                ));
            }
            let (a, b) = (iv / cols, iv % cols);
            let (c, d) = (jv / cols, jv % cols);
            (slice(a, b)?, slice(c, d)?)
        } else {
            let (vr, vc): (usize, usize) = (
                value.getattr("rows")?.extract()?,
                value.getattr("cols")?.extract()?,
            );
            (slice(iv, iv + vr)?, slice(jv, jv + vc)?)
        };
        return copyin_matrix(obj, &rep, (&ki, &kj), &value);
    }
    let v = obj.call_method1("_sympify", (value,))?;
    let v = crate::core::sympify::sympify_strict(&v)?;
    store(obj, &rep, iv, jv, &v)
}

/// `M.copyin_matrix(key, value)` of a mutable matrix.
#[pyfunction]
fn _mat_copyin_matrix(
    obj: &Bound<'_, PyAny>,
    key: &Bound<'_, PyAny>,
    value: &Bound<'_, PyAny>,
) -> PyResult<()> {
    let rep = obj.getattr("_storage")?.cast_into::<DenseRep>()?;
    let (k0, k1) = (key.get_item(0)?, key.get_item(1)?);
    copyin_matrix(obj, &rep, (&k0, &k1), value)
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_mat_copyin_matrix, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_getitem_key, m)?)?;
    m.add_function(wrap_pyfunction!(_mat_setitem, m)?)
}
