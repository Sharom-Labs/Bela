//! The adapter shortcuts an operation declares ([`bela_native::Fast`]):
//! the commonest argument shapes of the domain element methods read and
//! written without values, binding or a host (`ZZ.add(2, 3)`,
//! `QQ.convert(1)`). Each computes with the kernel's own function (for
//! `Domain.add`/`sub`/`mul`, the host operator the kernel applies), and
//! returns None (the caller then runs the kernel) for anything else, so
//! results and errors stay the kernel's.

use pyo3::ffi;
use pyo3::prelude::*;
use pyo3::types::{IntoPyDict, PyInt, PyString, PyTuple};
use bela_native::{Arith, CoeffAddKind, Fast, Op};
use bela_polys::domain::{Coef, Dom};

use crate::polys::domains::Domain;
use crate::polys::domains::mpq::Mpq;

fn ideal_zero(py: Python<'_>, receiver: &Bound<'_, PyAny>) -> Option<PyResult<Py<PyAny>>> {
    let module = crate::polys::agca::zero_module(receiver)?;
    Some(
        bela_native::ops::polys::agca::ideal_zero_data(module)
            .map_err(|e| super::error(py, e))
            .and_then(|v| {
                crate::take_callback_error()?;
                // SAFETY: attached; PyBool_FromLong always returns a new
                // reference to one of Python's boolean singletons.
                Ok(unsafe { Bound::from_owned_ptr(py, ffi::PyBool_FromLong(v.into())).unbind() })
            }),
    )
}

/// `a` as an element of `k` when it already is one of `k`'s element type
/// (`ZZ`: an exact `int`; `QQ`: a `PythonMPQ`).
fn own_element(k: &Dom, a: &Bound<'_, PyAny>) -> Option<Coef> {
    match k {
        Dom::ZZ if a.is_exact_instance_of::<PyInt>() => {
            crate::core::bigint_from_py(a).ok().map(Coef::Int)
        }
        Dom::QQ => a
            .cast_exact::<Mpq>()
            .ok()
            .map(|m| Coef::Rat(m.get().q.clone())),
        _ => None,
    }
}

/// `self.as_coeff_add()` of a native expression object, from its own
/// argument objects; None for the kernel (an `Add` whose first argument is
/// an unevaluated sum, a host subclass).
fn coeff_add<'py>(
    py: Python<'py>,
    kind: CoeffAddKind,
    receiver: &Bound<'py, PyAny>,
) -> Option<PyResult<Bound<'py, PyAny>>> {
    let e = receiver.cast::<crate::PyExpr>().ok()?;
    // `S.Zero` (one object), looked up once.
    static ZERO: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    let zero = || {
        ZERO.get_or_try_init(py, || {
            crate::Out(crate::ctx().integer(0))
                .into_pyobject(py)
                .map(Bound::unbind)
        })
        .map(|z| z.bind(py).clone())
    };
    let pair = |c: PyResult<Bound<'py, PyAny>>, rest: PyResult<Bound<'py, PyTuple>>| {
        Ok(PyTuple::new(py, [c?, rest?.into_any()])?.into_any())
    };
    // This guard is codec eligibility, not coefficient selection: other
    // receiver representations retain their existing general conversion.
    let args = if kind == CoeffAddKind::Add {
        if !matches!(e.get().inner.node(), bela_core::Node::Add(_)) {
            return None;
        }
        let args = match receiver.getattr(pyo3::intern!(py, "args")) {
            Ok(a) => a,
            Err(err) => return Some(Err(err)),
        };
        Some(args.cast_into_exact::<PyTuple>().ok()?)
    } else {
        None
    };
    let first = args.as_ref().and_then(|args| args.get_item(0).ok());
    let first_expr = first.as_ref().and_then(|f| f.cast::<crate::PyExpr>().ok());
    use bela_native::ops::basic::{CoeffAddDecision, coeff_add_decision};
    let decision = coeff_add_decision(
        kind,
        || &*e.get().inner,
        first_expr.map(|f| &*f.get().inner),
    );
    Some(match decision {
        CoeffAddDecision::ZeroReceiver => pair(zero(), PyTuple::new(py, [receiver])),
        CoeffAddDecision::Receiver => pair(Ok(receiver.clone()), Ok(PyTuple::empty(py))),
        CoeffAddDecision::FirstTail => {
            let args = args?;
            pair(Ok(first?), Ok(args.get_slice(1, args.len())))
        }
        CoeffAddDecision::ZeroArgs => pair(zero(), Ok(args?)),
        CoeffAddDecision::General => return None,
    })
}

/// The receiver's domain when it is a native domain object.
fn domain<'a>(receiver: &'a Bound<'_, PyAny>) -> Option<&'a Dom> {
    receiver.cast::<Domain>().ok().map(|d| &d.get().dom)
}

/// The shortcuts that need nothing of PyO3's call machinery, taken by the
/// method descriptor's vectorcall before PyO3's FFI trampoline (attach
/// count, panic trap, deferred-decref pool): mostly plain C API calls on
/// borrowed objects. The constructor path has its own unwind guard. A new reference (NULL
/// with the exception set, as the operator raised it), or None for the
/// trampoline's path ([`try_fast`] and the kernel).
///
/// # Safety
/// Called attached, with a live `receiver` and `nargs` borrowed references
/// at `args`.
pub(super) unsafe fn try_raw(
    fast: Fast,
    receiver: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<*mut ffi::PyObject> {
    // SAFETY: the caller's contract.
    unsafe {
        if let Fast::Series(codec) = fast {
            return super::fast_series::raw(
                bela_native_polys::runtime::fast::series(codec),
                Some(receiver),
                args,
                nargs,
            );
        }
        // These methods ignore `self` and apply the host's operator as-is,
        // even for an unbound call with an arbitrary receiver. No Python
        // attachment bookkeeping or domain conversion is needed.
        if (matches!(fast, Fast::FreeGroupSymbol) && nargs == 1)
            || (matches!(fast, Fast::AgcaIdealZero) && nargs == 0)
        {
            let py = Python::assume_attached();
            // Unlike the operator-only paths below, a cache miss can
            // allocate a group. Keep Rust unwinding inside this FFI edge.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if matches!(fast, Fast::AgcaIdealZero) {
                    ideal_zero(py, &Borrowed::from_ptr(py, receiver))
                } else {
                    super::free_groups::symbol_constructor(
                        &Bound::from_borrowed_ptr(py, receiver),
                        &Bound::from_borrowed_ptr(py, *args),
                    )
                }
            }));
            match result {
                Ok(Some(result)) => {
                    return Some(match result {
                        Ok(value) => value.into_ptr(),
                        Err(error) => {
                            error.restore(py);
                            std::ptr::null_mut()
                        }
                    });
                }
                Ok(None) => {}
                Err(payload) => {
                    let message = payload
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                        .unwrap_or_else(|| "native constructor panicked".into());
                    pyo3::panic::PanicException::new_err(message).restore(py);
                    return Some(std::ptr::null_mut());
                }
            }
        }
        if let Fast::DomBinary(op) = fast
            && nargs == 2
        {
            let (a, b) = (*args, *args.add(1));
            return Some(match op {
                Arith::Add => ffi::PyNumber_Add(a, b),
                Arith::Sub => ffi::PyNumber_Subtract(a, b),
                Arith::Mul => ffi::PyNumber_Multiply(a, b),
            });
        }
        let py = Python::assume_attached();
        let recv = Bound::from_borrowed_ptr(py, receiver);
        match fast {
            Fast::DomConvert if nargs == 1 => {
                let k = &recv.cast::<Domain>().ok()?.get().dom;
                let a = *args;
                // `of_type`: the element itself, as SymPy returns it.
                let int = ffi::PyLong_CheckExact(a) != 0;
                let own = match k {
                    Dom::ZZ => int,
                    Dom::QQ if int => {
                        // `QQ.convert(n)`: the element `n/1` (no Python
                        // object is dropped on this path).
                        let n =
                            crate::core::bigint_from_py(&Bound::from_borrowed_ptr(py, a)).ok()?;
                        let q = Mpq::new(num_rational::BigRational::from_integer(n));
                        return Some(match Bound::new(py, q) {
                            Ok(r) => r.into_ptr(),
                            Err(e) => {
                                e.restore(py);
                                std::ptr::null_mut()
                            }
                        });
                    }
                    Dom::QQ => Bound::from_borrowed_ptr(py, a).cast_exact::<Mpq>().is_ok(),
                    _ => false,
                };
                own.then(|| {
                    ffi::Py_IncRef(a);
                    a
                })
            }
            Fast::MappingGet if nargs == 1 && ffi::PyDict_CheckExact(*args) != 0 => {
                // `rule.get(self, self)`: the dict's own lookup (the key's
                // `__hash__`/`__eq__`, its errors), the object it holds.
                let found = ffi::PyDict_GetItemWithError(*args, receiver);
                if !found.is_null() {
                    ffi::Py_IncRef(found);
                    return Some(found);
                }
                if !ffi::PyErr_Occurred().is_null() {
                    return Some(std::ptr::null_mut());
                }
                ffi::Py_IncRef(receiver);
                Some(receiver)
            }
            Fast::CoeffAdd(kind) if nargs == 0 => Some(match coeff_add(py, kind, &recv)? {
                Ok(r) => r.into_ptr(),
                Err(e) => {
                    e.restore(py);
                    std::ptr::null_mut()
                }
            }),
            _ => None,
        }
    }
}

/// Run `op`'s shortcut on `receiver` and the positional `args`, or None.
///
/// # Safety
/// `args` holds `nargs` borrowed references alive for the call.
pub(super) unsafe fn try_fast(
    py: Python<'_>,
    op: &'static Op,
    receiver: &Bound<'_, PyAny>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<PyResult<Py<PyAny>>> {
    let fast = op.fast?;
    // SAFETY: the caller's contract.
    let arg = |i: usize| unsafe { Bound::from_borrowed_ptr(py, *args.add(i)) };
    match fast {
        Fast::ManualRule(evaluate)
            if bela_native::single_argument_slot(op, nargs + 1, &[]).is_some() =>
        {
            // Only storage decoding lives here. Arity comes from the shared
            // signature and both paths invoke the descriptor's engine function.
            Some((|| {
                use pyo3::IntoPyObjectExt;
                let rule = crate::integrals::manual::native_of(receiver)?;
                if evaluate {
                    let result =
                        py.detach(|| bela_native::ops::manual::evaluate(crate::ctx(), &rule));
                    crate::take_callback_error()?;
                    result.map(crate::Out).map_err(crate::err)?.into_py_any(py)
                } else {
                    rule.contains_dont_know().into_py_any(py)
                }
            })())
        }
        Fast::AgcaIdealZero if nargs == 0 => ideal_zero(py, receiver),
        Fast::DomBinary(op) if nargs == 2 => {
            // SymPy's `a + b` itself: the kernel's host operator.
            domain(receiver)?;
            let (a, b) = (arg(0), arg(1));
            let r = match op {
                Arith::Add => a.add(b),
                Arith::Sub => a.sub(b),
                Arith::Mul => a.mul(b),
            };
            Some(r.map(Bound::unbind))
        }
        Fast::DomConvert if nargs == 1 => {
            let k = domain(receiver)?;
            let a = arg(0);
            // `of_type`: the element itself, as SymPy returns it.
            if own_element(k, &a).is_some() {
                return Some(Ok(a.unbind()));
            }
            match k {
                Dom::QQ if a.is_exact_instance_of::<PyInt>() => {
                    let n = crate::core::bigint_from_py(&a).ok()?;
                    let q = num_rational::BigRational::from_integer(n);
                    let c = Coef::Rat(q);
                    Some(crate::polys::domains::convert::to_py(py, &c, k).map(Bound::unbind))
                }
                _ => None,
            }
        }
        Fast::CoeffAdd(kind) if nargs == 0 => {
            coeff_add(py, kind, receiver).map(|r| r.map(Bound::unbind))
        }
        _ => None,
    }
}

/// Borrow exact builtin scalar data, then encode the engine's two dictionary
/// records. Every other argument (including subclasses) uses the shared binder.
///
/// # Safety
/// `args` holds the positional and keyword values, and `kwnames` is null or
/// the corresponding live tuple of keyword names, with Python attached.
pub(crate) unsafe fn discriminant_constant(
    py: Python<'_>,
    op: &Op,
    args: *const *mut ffi::PyObject,
    nargs: usize,
    kwnames: *mut ffi::PyObject,
) -> Option<*mut ffi::PyObject> {
    // Decode names only; argument policy comes from the shared binder.
    let slot = if kwnames.is_null() {
        bela_native::single_argument_slot(op, nargs, &[])?
    } else {
        // SAFETY: caller's keyword tuple remains live throughout this call.
        let name = unsafe {
            if ffi::PyTuple_Size(kwnames) != 1 {
                return None;
            }
            Bound::from_borrowed_ptr(py, ffi::PyTuple_GetItem(kwnames, 0))
        };
        let name = name.cast::<PyString>().ok()?.to_str().ok()?;
        bela_native::single_argument_slot(op, nargs, &[name])?
    };
    // SAFETY: caller's contract; exact type guards exclude numeric callbacks.
    let value = unsafe {
        let obj = *args.add(slot);
        if ffi::PyLong_CheckExact(obj) != 0 || ffi::PyBool_Check(obj) != 0 {
            let mut overflow = 0;
            let n = ffi::PyLong_AsLongLongAndOverflow(obj, &mut overflow);
            if overflow != 0 {
                match crate::core::exact_integer(&Bound::from_borrowed_ptr(py, obj)) {
                    Ok(Some(n)) => bela_native::Value::Int(n),
                    Ok(None) => return None,
                    Err(error) => {
                        error.restore(py);
                        return Some(std::ptr::null_mut());
                    }
                }
            } else {
                bela_native::Value::int(n)
            }
        } else if ffi::PyFloat_CheckExact(obj) != 0 {
            bela_native::Value::Float(ffi::PyFloat_AsDouble(obj))
        } else {
            return None;
        }
    };
    let encode = || -> Option<PyResult<*mut ffi::PyObject>> {
        if let Some(parts) = bela_native::ops::polys::numberfields::constant(&value) {
            Some((|| {
                let left = parts[0].iter().copied().into_py_dict(py)?;
                let right = parts[1].iter().copied().into_py_dict(py)?;
                Ok(PyTuple::new(py, [left, right])?.into_ptr())
            })())
        } else if let bela_native::Value::Int(n) = &value {
            Some(
                super::with_ctx(py, |ctx| {
                    bela_native::ops::polys::numberfields::integer_parts(ctx, n)
                })
                .and_then(|(left, right)| {
                    let left = left.into_py_dict(py)?;
                    let right = right.into_py_dict(py)?;
                    Ok(PyTuple::new(py, [left, right])?.into_ptr())
                }),
            )
        } else {
            None
        }
    };
    Some(match encode()? {
        Ok(value) => value,
        Err(error) => {
            error.restore(py);
            std::ptr::null_mut()
        }
    })
}

/// Decode immutable IntegralInfo tuple storage; signature policy and defaults
/// come from the shared table. The engine selects and builds the rule.
///
/// # Safety
/// The attached caller keeps `nargs` positional references at `args` alive.
pub(super) unsafe fn manual_selector(
    py: Python<'_>,
    op: &'static Op,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<PyResult<Py<PyAny>>> {
    let slot = bela_native::single_argument_slot(op, nargs, &[])?;
    let degenerate = match op.params.get(1).map(|p| p.default) {
        None => true,
        Some(Some(bela_native::Lit::Bool(value))) => value,
        _ => return None,
    };
    // SAFETY: the shared signature selected a supplied positional slot.
    let info = unsafe { Bound::from_borrowed_ptr(py, *args.add(slot)) };
    let info = info.cast::<PyTuple>().ok()?;
    if info.len() != 2 {
        return None;
    }
    let (f, x) = (info.get_item(0).ok()?, info.get_item(1).ok()?);
    let (f, x) = (
        f.cast::<crate::PyExpr>().ok()?,
        x.cast::<crate::PyExpr>().ok()?,
    );
    if f.get().inner.poly_rep().is_some() || x.get().inner.poly_rep().is_some() {
        return None;
    }
    let (f, x) = (crate::operand(f), crate::operand(x));
    Some((|| {
        let result = py.detach(|| {
            bela_native::ops::manual::select(crate::ctx(), op.name, &f, &x, degenerate)
        });
        crate::take_callback_error()?;
        super::convert::to_py(py, result.map_err(|e| super::error(py, e))?, None).map(Bound::unbind)
    })())
}

/// Decode primitive records without temporary Value container graphs. The
/// shared binder validates the shape and supplies every omitted default.
///
/// # Safety
/// Attached, with `nargs` live borrowed positional references at `args`.
pub(super) unsafe fn primitive_records(
    py: Python<'_>,
    op: &'static Op,
    compute: &'static (dyn std::any::Any + Send + Sync),
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<PyResult<Py<PyAny>>> {
    let compute = compute
        .downcast_ref::<bela_native::ops::intpoly::PrimitiveRecordKernel>()
        .expect("intpoly helper schema")
        .0;
    use bela_geometry::intpoly::Pv;
    use bela_native::Lit;
    let defaults = bela_native::positional_defaults(op, nargs)?;
    let defaults = defaults
        .iter()
        .map(|p| {
            Some(match p.default? {
                Lit::None => Pv::None,
                Lit::Bool(v) => Pv::Bool(v),
                Lit::Int(v) => Pv::Int(v.into()),
                Lit::Str(v) => Pv::Str(v.into()),
                _ => return None,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((|| {
        let mut records = Vec::with_capacity(nargs + defaults.len());
        for i in 0..nargs {
            // SAFETY: the caller's live argument array and attached token.
            let value = unsafe { Bound::from_borrowed_ptr(py, *args.add(i)) };
            records.push(crate::integrals::intpoly::pv(&value)?);
        }
        records.extend(defaults);
        let result = py.detach(|| compute(crate::ctx(), op.name, &records));
        crate::take_callback_error()?;
        crate::integrals::intpoly::py_of(py, result.map_err(crate::err)?).map(Bound::unbind)
    })())
}

/// Borrow expression/polynomial storage for a descriptor's shared kernel.
/// Keeping these eligibility codecs out of vectorcall's main body avoids
/// increasing the common frame for unrelated native operations.
///
/// # Safety
/// Attached, with the caller's live positional vector and keyword names.
#[inline(never)]
pub(super) unsafe fn expression_inputs(
    py: Python<'_>,
    op: &'static Op,
    receiver: Option<&Bound<'_, PyAny>>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
    kwnames: *mut ffi::PyObject,
) -> Option<PyResult<Py<PyAny>>> {
    if !kwnames.is_null()
        || (receiver.is_some() && !matches!(op.fast, Some(Fast::ExprPair(_))))
        || !bela_native::required_positional_arity(op, nargs + usize::from(receiver.is_some()))
    {
        return None;
    }
    // SAFETY: shared shape validation supplies both required slots.
    let (f, x) = unsafe {
        match receiver {
            Some(f) => (f.clone(), Bound::from_borrowed_ptr(py, *args)),
            None => (
                Bound::from_borrowed_ptr(py, *args),
                Bound::from_borrowed_ptr(py, *args.add(1)),
            ),
        }
    };
    let f = f.cast::<crate::PyExpr>().ok()?;
    if let Some(Fast::PolyExpr(compute)) = op.fast {
        let compute = bela_native_polys::runtime::fast::poly_expr(compute);
        let (poly, _) = f.get().inner.poly_rep()?;
        let x = x.cast::<crate::PyExpr>().ok()?;
        if x.get().inner.poly_rep().is_some() {
            return None;
        }
        let (p, x) = (&poly.get().inner, crate::operand(x));
        return Some((|| {
            let result = py.detach(|| compute(crate::ctx(), p, &x));
            crate::take_callback_error()?;
            super::convert::to_py(py, result.map_err(|e| super::error(py, e))?, None)
                .map(Bound::unbind)
        })());
    }
    if f.get().inner.poly_rep().is_some() {
        return None;
    }
    let x = if let Ok(x) = x.cast::<crate::PyExpr>() {
        if x.get().inner.poly_rep().is_some() {
            return None;
        }
        crate::operand(x)
    } else if matches!(op.fast, Some(Fast::ExprPair(_))) && x.is_exact_instance_of::<PyInt>() {
        crate::ctx().integer(x.extract::<i64>().ok()?)
    } else {
        return None;
    };
    let f = crate::operand(f);
    Some((|| {
        let result = py.detach(|| match op.fast {
            Some(Fast::ExprPair(compute)) => compute(crate::ctx(), &f, &x),
            Some(Fast::ManualEntry(steps)) => {
                bela_native::ops::manual::entry(crate::ctx(), &f, &x, steps)
            }
            _ => unreachable!("descriptor's expression codec"),
        });
        crate::take_callback_error()?;
        super::convert::to_py(py, result.map_err(|e| super::error(py, e))?, None).map(Bound::unbind)
    })())
}

/// Expression-storage codec with omitted literal defaults read exclusively
/// from the shared descriptor. Unsupported values retain normal binding.
///
/// # Safety
/// Attached, with `nargs` live references at `args`.
#[inline(never)]
pub(super) unsafe fn expressions(
    py: Python<'_>,
    op: &'static Op,
    compute: fn(
        &bela_core::Context,
        &[bela_core::Expr],
    ) -> bela_native::Result<bela_native::Value>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<PyResult<Py<PyAny>>> {
    bela_native::positional_defaults(op, nargs)?;
    // Stack storage for small fixed shapes, without a per-call allocation.
    unsafe fn fixed<const N: usize>(
        py: Python<'_>,
        op: &'static Op,
        compute: fn(
            &bela_core::Context,
            &[bela_core::Expr],
        ) -> bela_native::Result<bela_native::Value>,
        args: *const *mut ffi::PyObject,
        nargs: usize,
    ) -> Option<PyResult<Py<PyAny>>> {
        let values: [Option<bela_core::Expr>; N] = std::array::from_fn(|i| {
            if i >= nargs {
                return match op.params[i].default? {
                    bela_native::Lit::Int(n) => Some(crate::ctx().integer(n)),
                    _ => None,
                };
            }
            // SAFETY: the outer caller checked arity and owns the vector.
            let value = unsafe { Bound::from_borrowed_ptr(py, *args.add(i)) };
            let e = value.cast::<crate::PyExpr>().ok()?;
            if e.get().inner.poly_rep().is_some() {
                return None;
            }
            Some(crate::operand(e))
        });
        if values.iter().any(Option::is_none) {
            return None;
        }
        let values = values.map(|v| v.expect("validated expression storage"));
        Some((|| {
            let result = if op.detached {
                py.detach(|| compute(crate::ctx(), &values))
            } else {
                compute(crate::ctx(), &values)
            };
            match result.map_err(|e| super::error(py, e))? {
                // Out checks the stashed callback error itself.
                bela_native::Value::Expr(e) => crate::Out(e).into_pyobject(py).map(Bound::unbind),
                bela_native::Value::None => {
                    crate::take_callback_error()?;
                    Ok(py.None())
                }
                value => {
                    crate::take_callback_error()?;
                    super::convert::to_py(py, value, None).map(Bound::unbind)
                }
            }
        })())
    }
    // SAFETY: checked arity; each specialization uses the descriptor's length.
    unsafe {
        match op.params.len() {
            1 => fixed::<1>(py, op, compute, args, nargs),
            2 => fixed::<2>(py, op, compute, args, nargs),
            3 => fixed::<3>(py, op, compute, args, nargs),
            4 => fixed::<4>(py, op, compute, args, nargs),
            _ => None,
        }
    }
}

/// The same descriptor-driven expression codec at vectorcall's raw boundary.
/// Catch panics here, just as the series codec does: no Rust unwind may cross
/// CPython, and unsupported shapes still enter the ordinary argument binder.
///
/// # Safety
/// Attached; `args` contains `nargs` live borrowed references.
pub(super) unsafe fn raw_expressions(
    op: &'static Op,
    compute: fn(
        &bela_core::Context,
        &[bela_core::Expr],
    ) -> bela_native::Result<bela_native::Value>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
) -> Option<*mut ffi::PyObject> {
    let py = unsafe { Python::assume_attached() };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
        expressions(py, op, compute, args, nargs)
    }));
    match result {
        Ok(Some(Ok(value))) => Some(value.into_ptr()),
        Ok(Some(Err(error))) => {
            error.restore(py);
            Some(std::ptr::null_mut())
        }
        Ok(None) => None,
        Err(payload) => {
            let message = payload
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_else(|| "native expression codec panicked".into());
            pyo3::panic::PanicException::new_err(message).restore(py);
            Some(std::ptr::null_mut())
        }
    }
}

/// Borrow expression storage for a descriptor's all-default bound call.
/// Safety: `receiver` is a live attached reference supplied by vectorcall.
pub(super) unsafe fn raw_receiver(
    compute: fn(
        &bela_native::Ctx<'_>,
        &bela_core::Expr,
    ) -> bela_native::Result<bela_native::Value>,
    receiver: *mut ffi::PyObject,
) -> Option<*mut ffi::PyObject> {
    let py = unsafe { Python::assume_attached() };
    let object = unsafe { Bound::from_borrowed_ptr(py, receiver) };
    let expression = object.cast::<crate::PyExpr>().ok()?;
    if expression.get().inner.poly_rep().is_some() {
        return None;
    }
    let expression = crate::operand(expression);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let host = super::host::PyHost::with_receiver(py, Some(&object));
        let context = bela_native::Ctx::new(crate::ctx(), &host);
        let value = compute(&context, &expression).map_err(|error| super::error(py, error))?;
        crate::take_callback_error()?;
        super::convert::to_py(py, value, None).map(Bound::unbind)
    }));
    match result {
        Ok(Ok(value)) => Some(value.into_ptr()),
        Ok(Err(error)) => {
            error.restore(py);
            Some(std::ptr::null_mut())
        }
        Err(_) => {
            pyo3::panic::PanicException::new_err("native receiver codec panicked").restore(py);
            Some(std::ptr::null_mut())
        }
    }
}

/// A descriptor-declared integer hash cache, read without adopting the view.
/// This also proves hashing an unpublished candidate cannot enter user code or
/// register that candidate through the normal general-instance call transport.
struct HashProof {
    epoch: u64,
    class: Py<PyAny>, // genuine weak reference: never pin a caller's class
    operation: &'static Op,
}

fn hash_proofs() -> &'static std::sync::Mutex<std::collections::HashMap<usize, HashProof>> {
    static PROOFS: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<usize, HashProof>>,
    > = std::sync::OnceLock::new();
    PROOFS.get_or_init(Default::default)
}

fn hash_field_name<'py>(py: Python<'py>, field: &str) -> Bound<'py, PyString> {
    // The common declared cache key needs neither UTF-8 allocation nor the
    // general name-table mutex. Other owner-declared fields remain generic.
    if field == "_hash" {
        pyo3::intern!(py, "_hash").clone()
    } else {
        super::host::attribute_name(py, field)
    }
}

pub(super) fn cached_hash<'py>(
    object: &Bound<'py, PyAny>,
) -> PyResult<Option<(Bound<'py, PyAny>, &'static Op)>> {
    cached_hash_field(object, None)
}

pub(super) fn cached_hash_field<'py>(
    object: &Bound<'py, PyAny>,
    field: Option<&'static str>,
) -> PyResult<Option<(Bound<'py, PyAny>, &'static Op)>> {
    use pyo3::types::{PyDict, PyType};
    let py = object.py();
    if !super::method::default_slots(py) {
        return Ok(None);
    }
    // A class object (`PolyRing.__hash__(int)`): not an instance record, and
    // `PyObject_GenericGetDict` would write a fresh dict into a static
    // builtin type.
    if object.is_instance_of::<PyType>() {
        return Ok(None);
    }
    // Get the real dictionary before the static proof (allocation may run GC).
    let dictionary = unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            ffi::PyObject_GenericGetDict(object.as_ptr(), std::ptr::null_mut()),
        )
    };
    let Ok(dictionary) = dictionary else {
        return Ok(None);
    };
    let dictionary = dictionary.cast::<PyDict>()?;
    let string_keys = if dictionary.len() > 4 && super::dict_watch::initialized() {
        // Amortize only the longer scans; tiny record dictionaries are cheaper
        // to inspect directly. Tickets contain shape metadata, never values.
        super::host::string_keyed(dictionary)
    } else {
        super::host::transient_string_keyed(dictionary)
    };
    if !string_keys {
        return Ok(None);
    }
    // A declared field is only a decline hint, never authority to return it.
    // With no exact integer candidate the ordinary operation is required, so
    // avoid proof-cache work. String-only keys above make this lookup inert.
    if let Some(field) = field
        && dictionary
            .get_item(hash_field_name(py, field))?
            .is_none_or(|value| value.cast_exact::<PyInt>().is_err())
    {
        return Ok(None);
    }
    // Dictionary allocation can run GC and even change object.__class__.
    let class = object.get_type();
    let epoch = super::type_watch::epoch();
    let previous = hash_proofs()
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .get(&(class.as_ptr() as usize))
        .filter(|proof| proof.epoch == epoch)
        .map(|proof| (proof.class.clone_ref(py), proof.operation));
    if let Some((weak, operation)) = previous
        && super::type_watch::weak_matches(weak.bind(py), class.as_any())?
    {
        let value = dictionary.get_item(hash_field_name(
            py,
            operation.cached_hash_field.expect("proven field"),
        ))?;
        return Ok(value
            .filter(|value| value.cast_exact::<PyInt>().is_ok())
            .filter(|_| super::type_watch::epoch() == epoch && super::method::default_slots(py))
            .map(|value| (value, operation)));
    }
    // Raw builtin metadata: even a metaclass preserving type's ordinary
    // getattribute can install a user __mro__ property. Never evaluate it.
    // Obtain this after dictionary allocation, which may run GC hooks.
    let mro = super::record_profile::raw_mro(&class)?;
    // The publication proof must be allocation/callback-free after that MRO
    // read. On older/unavailable metadata APIs, decline rather than execute
    // a fallback metaclass __dict__ descriptor during the proof.
    if mro
        .iter()
        .any(|base| super::type_watch::dictionary(&base).is_none())
    {
        return Ok(None);
    }
    let mut watched = true;
    for base in mro.iter() {
        watched &= super::type_watch::watch(base.cast::<PyType>()?);
    }
    let epoch = super::type_watch::epoch();
    let Some(member) = super::record_profile::lookup(&mro, "__hash__")? else {
        return Ok(None);
    };
    let Some(operation) = super::method::operation(&member) else {
        return Ok(None);
    };
    let Some(field) = operation.cached_hash_field else {
        return Ok(None);
    };
    let Some((owner_key, _)) = operation.sympy.rsplit_once('.') else {
        return Ok(None);
    };
    let Some(owner) = super::classes::get(py, owner_key)? else {
        return Ok(None);
    };
    let Ok(owner) = owner.cast::<PyType>() else {
        return Ok(None);
    };
    if unsafe { ffi::PyType_IsSubtype(class.as_type_ptr(), owner.as_type_ptr()) } == 0 {
        return Ok(None);
    }
    // Prove the actual lookup slot, not the Python wrapper's identity:
    // before 3.14 dict defines its own wrapper for this same generic slot.
    // SAFETY: class is live and PyType_GetSlot is a callback-free ABI query.
    if unsafe { ffi::PyType_GetSlot(class.as_type_ptr(), ffi::Py_tp_getattro) }
        != ffi::PyObject_GenericGetAttr as *mut std::ffi::c_void
    {
        return Ok(None);
    }
    // Only plain None/int class defaults, never a data descriptor or getter.
    if super::record_profile::lookup(&mro, field)?
        .is_some_and(|value| !value.is_none() && value.cast_exact::<PyInt>().is_err())
    {
        return Ok(None);
    }
    if watched {
        // Arm normal type lookup/version tags before weakref allocation can
        // run GC. The getter and native descriptor slots were just proven.
        let _binding = object.getattr("__hash__")?;
        let weak = unsafe {
            Bound::from_owned_ptr_or_err(
                py,
                ffi::PyWeakref_NewRef(class.as_ptr(), std::ptr::null_mut()),
            )?
        };
        if super::type_watch::epoch() != epoch || !object.get_type().is(&class) {
            return Ok(None);
        }
        let mut proofs = hash_proofs()
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        // Bound dead-class weak entries as well as live proof storage.
        if proofs.len() >= 1024 {
            proofs.clear();
        }
        proofs.insert(
            class.as_ptr() as usize,
            HashProof {
                epoch,
                class: weak.unbind(),
                operation,
            },
        );
    }
    let Some(value) = dictionary.get_item(hash_field_name(py, field))? else {
        return Ok(None);
    };
    if value.cast_exact::<PyInt>().is_err()
        || !super::method::default_slots(py)
        || super::type_watch::epoch() != epoch
        || !object.get_type().is(&class)
    {
        return Ok(None);
    }
    Ok(Some((value, operation)))
}
