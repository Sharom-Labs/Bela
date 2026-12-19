//! Borrowed sparse-series storage. No binding, defaults, errors, domain
//! decisions or arithmetic live here: unsupported shapes use the table.
use crate::polys::{
    conv::coef_out,
    puiseux::{PyPuiseuxPoly, monom_out},
    rings::PyPolyElement,
};
use pyo3::{
    IntoPyObjectExt, ffi,
    prelude::*,
    types::{PyCFunction, PyDict, PyList, PyTuple},
};
use bela_native::ops::polys::ring_series::{Borrowed, BorrowedSlots, TermView};
use bela_polys::{
    puiseux::{PuiseuxPoly, Q},
    rings::SPoly,
};
use bela_polytools::ring_series::series::puiseux_as_expr;

fn poutput(py: Python<'_>, p: SPoly) -> PyResult<Py<PyAny>> {
    crate::take_callback_error()?;
    Ok(Bound::new(py, PyPolyElement::new(p))?.into_any().unbind())
}
fn uoutput(py: Python<'_>, p: PuiseuxPoly, source: &PyPuiseuxPoly) -> Option<PyResult<Py<PyAny>>> {
    if p.ring != source.p.ring {
        return None;
    }
    Some(crate::take_callback_error().and_then(|()| {
        Bound::new(
            py,
            PyPuiseuxPoly {
                p,
                ring: source.ring.clone_ref(py),
            },
        )
        .map(|p| p.into_any().unbind())
    }))
}
fn function_name<'py>(f: &Bound<'py, PyAny>) -> Option<String> {
    f.cast_exact::<PyCFunction>().ok()?;
    f.getattr(pyo3::intern!(f.py(), "__name__"))
        .ok()?
        .extract()
        .ok()
}
fn view(py: Python<'_>, p: &PuiseuxPoly, kind: TermView) -> PyResult<Py<PyAny>> {
    if matches!(kind, TermView::AS_EXPR) {
        return Ok(crate::Out(puiseux_as_expr(p))
            .into_bound_py_any(py)?
            .into_any()
            .unbind());
    }
    let terms = p.ordered_terms_ref();
    if matches!(kind, TermView::TO_DICT) {
        let out = PyDict::new(py);
        for (m, c) in terms {
            out.set_item(monom_out(py, m)?, coef_out(py, c, &p.ring.dom)?)?;
        }
        return Ok(out.into_any().unbind());
    }
    let terms = terms
        .map(|(m, c)| {
            let m = monom_out(py, m)?;
            if matches!(kind, TermView::MONOMS | TermView::ITERMONOMS) {
                Ok(m.into_any())
            } else {
                Ok(PyTuple::new(py, [m.into_any(), coef_out(py, c, &p.ring.dom)?])?.into_any())
            }
        })
        .collect::<PyResult<Vec<_>>>()?;
    let out = PyList::new(py, terms)?;
    if matches!(kind, TermView::ITERMONOMS | TermView::ITERTERMS) {
        Ok(out.try_iter()?.into_any().unbind())
    } else {
        Ok(out.into_any().unbind())
    }
}
/// # Safety
/// The attached caller keeps all `nargs` entries and the optional receiver live.
pub(super) unsafe fn call(
    py: Python<'_>,
    codec: Borrowed,
    receiver: Option<&Bound<'_, PyAny>>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<PyResult<Py<PyAny>>> {
    let shift = usize::from(receiver.is_some());
    let slots = codec.slots(nargs + shift)?;
    let get = |i: usize| match (receiver, i) {
        (Some(r), 0) => r.clone(),
        _ => unsafe { Bound::from_borrowed_ptr(py, *args.add(i - shift)) },
    };
    let input = get(0);
    let BorrowedSlots::Arithmetic {
        variable,
        precision,
    } = slots
    else {
        let BorrowedSlots::View(kind) = slots else {
            unreachable!()
        };
        let p = input.cast_exact::<PyPuiseuxPoly>().ok()?;
        return Some(view(py, &p.get().p, kind));
    };
    let prec = match precision {
        Some(i) => Q::from_integer(crate::core::exact_integer(&get(i)).ok()??.to_i64()?),
        None => Q::from_integer(0),
    };
    let x = get(variable);
    if let Ok(p) = input.cast_exact::<PyPuiseuxPoly>() {
        let p = p.get();
        let x = x.cast_exact::<PyPuiseuxPoly>().ok()?.get();
        let q = std::cell::OnceCell::new();
        let r = codec.compute_puiseux(
            &p.p,
            &x.p,
            prec,
            || {
                Some(
                    &q.get_or_init(|| get(1))
                        .cast_exact::<PyPuiseuxPoly>()
                        .ok()?
                        .get()
                        .p,
                )
            },
            || function_name(&get(1)),
        )?;
        return uoutput(py, r, p);
    }
    let p = input.cast_exact::<PyPolyElement>().ok()?.borrow();
    let p = p.small().ok()?;
    let x = x.cast_exact::<PyPolyElement>().ok()?.borrow();
    let x = x.small().ok()?;
    let r = codec.compute_poly(
        &p,
        &x,
        prec,
        || {
            get(1)
                .cast_exact::<PyPolyElement>()
                .ok()?
                .borrow()
                .small()
                .ok()
        },
        || function_name(&get(1)),
    )?;
    Some(poutput(py, r))
}

/// Raw vectorcall entry for the same borrowed codec. The unwind barrier is
/// mandatory: result allocation can panic even when arithmetic is fallible.
/// # Safety
/// Attached, with the receiver and `nargs` array entries held by the caller.
pub(super) unsafe fn raw(
    codec: Borrowed,
    receiver: Option<*mut ffi::PyObject>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<*mut ffi::PyObject> {
    let py = unsafe { Python::assume_attached() };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let receiver = receiver.map(|p| unsafe { Bound::from_borrowed_ptr(py, p) });
        unsafe { call(py, codec, receiver.as_ref(), args, nargs) }
    }));
    match result {
        Ok(Some(Ok(p))) => Some(p.into_ptr()),
        Ok(Some(Err(e))) => {
            e.restore(py);
            Some(std::ptr::null_mut())
        }
        Ok(None) => None,
        Err(payload) => {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_else(|| "native series codec panicked".into());
            pyo3::panic::PanicException::new_err(message).restore(py);
            Some(std::ptr::null_mut())
        }
    }
}
