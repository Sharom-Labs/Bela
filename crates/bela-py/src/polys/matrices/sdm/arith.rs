//! `SDM`'s arithmetic: the operators and `add`, `sub`, `neg`, `mul`, `matmul`.

use super::*;

fn shape_err(op: &str, a: &Obj<'_>, b: &Obj<'_>) -> PyResult<PyErr> {
    let (m, n) = mat_shape(a)?;
    let (p, q) = mat_shape(b)?;
    Ok(crate::polys::matrices::rep::raise(
        "DMShapeError",
        format!("Matrix size mismatch: ({m}, {n}) {op} ({p}, {q})"),
    ))
}

#[pyfunction]
pub fn __add__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if !is_sdm(b)? {
        return ni(a);
    }
    if mat_shape(a)? != mat_shape(b)? {
        return Err(shape_err("+", a, b)?);
    }
    a.call_method1("add", (b,))
}

#[pyfunction]
pub fn __sub__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if !is_sdm(b)? {
        return ni(a);
    }
    if mat_shape(a)? != mat_shape(b)? {
        return Err(shape_err("-", a, b)?);
    }
    a.call_method1("sub", (b,))
}

#[pyfunction]
pub fn __neg__<'py>(a: &Obj<'py>) -> R<'py> {
    a.call_method0("neg")
}

#[pyfunction]
pub fn __mul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if is_sdm(b)? {
        return a.call_method1("matmul", (b,));
    }
    if ops::contains(&mat_dom(a)?, b)? {
        a.call_method1("mul", (b,))
    } else {
        ni(a)
    }
}

#[pyfunction]
pub fn __rmul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if ops::contains(&mat_dom(a)?, b)? {
        a.call_method1("rmul", (b,))
    } else {
        ni(a)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    macro_rules! add {
        ($($f:ident),* $(,)?) => { $( m.add_function(wrap_pyfunction!($f, m)?)?; )* };
    }
    add!(__add__, __sub__, __neg__, __mul__, __rmul__,);
    Ok(())
}
