//! `DDM`'s comparisons and arithmetic: the operators and `add`, `sub`, `neg`, `mul`, `matmul`.

use super::*;

#[pyfunction]
pub fn __add__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if !is_ddm(b)? {
        return Ok(a.py().NotImplemented().into_bound(a.py()));
    }
    a.call_method1("add", (b,))
}

#[pyfunction]
pub fn __sub__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if !is_ddm(b)? {
        return Ok(a.py().NotImplemented().into_bound(a.py()));
    }
    a.call_method1("sub", (b,))
}

#[pyfunction]
pub fn __neg__<'py>(a: &Obj<'py>) -> R<'py> {
    a.call_method0("neg")
}

#[pyfunction]
pub fn __mul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    let d = mat_dom(a)?;
    if ops::contains(&d, b)? {
        a.call_method1("mul", (b,))
    } else {
        Ok(a.py().NotImplemented().into_bound(a.py()))
    }
}

#[pyfunction]
pub fn __rmul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    __mul__(a, b)
}

#[pyfunction]
pub fn __matmul__<'py>(a: &Obj<'py>, b: &Obj<'py>) -> R<'py> {
    if !is_ddm(b)? {
        return Ok(a.py().NotImplemented().into_bound(a.py()));
    }
    a.call_method1("matmul", (b,))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    macro_rules! add {
        ($($f:ident),* $(,)?) => { $( m.add_function(wrap_pyfunction!($f, m)?)?; )* };
    }
    add!(__add__, __sub__, __neg__, __mul__, __rmul__, __matmul__,);
    Ok(())
}
