//! The Python adapter of the shared native API (`bela_native`).
//!
//! Mechanical: every function of `bela_native::OPS` becomes a builtin
//! function (vectorcall, `__text_signature__` from the descriptor, SymPy's
//! docstring); every method becomes a [`NativeMethod`] installed on its
//! class (a descriptor binding like a Python function, with an exact
//! `__signature__`, so defaults that are objects, such as `_iszero`, show
//! as SymPy shows them). A call converts its arguments to native values
//! ([`convert`]), binds them with the shared binder, runs the shared kernel
//! with the Python host ([`host`]) and converts the result back. No
//! argument parsing, default or error choice of an operation lives here.

pub(crate) mod anchors;
// Self-contained binding modules: each `register`s its own items, in any
// order. They are listed one per line in `features.in`, which git merges as
// a union, so parallel branches that each add one do not conflict.
macro_rules! features {
    ($($feature:ident),* $(,)?) => {
        $(mod $feature;)*
        fn register_features(m: &Bound<'_, PyModule>) -> PyResult<()> {
            $($feature::register(m)?;)*
            Ok(())
        }
    };
}
include!("features.in");
mod class_identity;
pub(crate) mod classes;
mod codecs;
mod combinatorics;
pub(crate) mod convert;
mod fast;
mod fast_dense;
mod fast_series;
mod fast_sets;
mod free_groups;
mod groebner_basis;
mod handles;
mod host;
mod internal;
mod method;
pub(crate) mod monomial_views;
mod object;
mod physics_data;
mod property;
mod random;
pub(crate) mod reports;
pub(crate) mod result_cache;
mod runtime_objects;

use std::collections::HashSet;
use std::ffi::CString;
use std::sync::{Mutex, OnceLock};

use bela_native::{Ctx, Kind, Lit, NativeError, OPS, Op, Value};
use pyo3::exceptions::PyRuntimeError;
use pyo3::ffi;
use pyo3::impl_::trampoline::{MethodDef, fastcall_cfunction_with_keywords as fastcall};
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyString, PyTuple, PyType};

pub(crate) use codecs::held_math::syntax as held_syntax;
pub(crate) use codecs::native_set::expression as set_expression;
pub(crate) use host::PyHost;

// CO2 keeps Python class identities and direct constructor adapters.
pub(crate) mod slim_co2;

/// A native error as the Python exception SymPy raises.
pub(crate) fn error(py: Python<'_>, e: NativeError) -> PyErr {
    if let Some(deferred) = bela_native::error::deferred_ref(&e) {
        if let Some(attributes) = deferred.source::<bela_native::error::ExceptionAttributes>() {
            let primary = error(py, deferred.packet.clone());
            for (name, value) in &attributes.attributes {
                let value = match value_to_py(py, value.clone(), None) {
                    Ok(value) => value,
                    Err(error) => return error,
                };
                if let Err(error) = primary.value(py).setattr(*name, value) {
                    return error;
                }
            }
            return primary;
        }
        if let Some(chain) = deferred.source::<bela_native::error::ExceptionContext>() {
            let primary = error(py, deferred.packet.clone());
            primary.set_context(py, Some(error(py, chain.context.clone())));
            return primary;
        }
        return match bela_core::take_pending_error() {
            Some(error) => crate::err(error),
            None => error(py, deferred.packet.clone()),
        };
    }
    match e {
        NativeError::Transport(_) => unreachable!("owner packet decoded above"),
        // Classify retained runtime errors without formatting them: an
        // unrelated ODE-class probe must not call a user's exception str/repr.
        NativeError::Core(e @ bela_core::Error::Foreign(_))
            if matches!(&e, bela_core::Error::Foreign(error)
                if error.payload().is::<crate::foreign_errors::PythonException>()) =>
        {
            crate::err(e)
        }
        NativeError::Core(e)
            if matches!(
                bela_native::core_exception(&e).map(|(c, _)| c),
                Some(
                    "PolyNonlinearError"
                        | "ODEOrderError"
                        | "ODENonlinearError"
                        | "UnboundedLPError"
                        | "InfeasibleLPError"
                )
            ) =>
        {
            let (class, message) = bela_native::core_exception(&e).expect("known ODE class");
            let module = if matches!(class, "UnboundedLPError" | "InfeasibleLPError") {
                "sympy_bela.solvers.simplex"
            } else if class == "PolyNonlinearError" {
                "sympy_bela.polys.solvers"
            } else {
                "sympy_bela.solvers.ode.systems"
            };
            match py
                .import(module)
                .and_then(|m| m.getattr(class))
                .and_then(|c| c.call1((message,)))
            {
                Ok(value) => PyErr::from_value(value),
                Err(error) => error,
            }
        }
        NativeError::Core(e) if bela_physics::quantum::q_exception(&e).is_some() => {
            crate::physics::quantum::q_err(e)
        }
        NativeError::Core(e) if bela_physics::secondquant::sq_exception(&e).is_some() => {
            crate::physics::secondquant::sq_err(e)
        }
        NativeError::Core(e) => crate::err(e),
        NativeError::LatexParsing(m) => {
            let result = py
                .import("sympy_bela.parsing.latex.errors")
                .and_then(|m| m.getattr("LaTeXParsingError"))
                .and_then(|class| class.call1((m,)));
            match result {
                Ok(value) => PyErr::from_value(value),
                Err(error) => error,
            }
        }
        NativeError::Parse(m) => crate::core::sympify::sympify_error(py, m, None),
        NativeError::Sympify { value, .. } => match convert::to_py(py, value, None) {
            Ok(value) => crate::core::sympify::sympify_error(py, value, None),
            Err(error) => error,
        },
        NativeError::CoercionFailed => crate::CoercionFailed::new_err(()),
        NativeError::Memory => pyo3::exceptions::PyMemoryError::new_err(()),
        NativeError::Key { key, .. } => match convert::to_py(py, key, None) {
            Ok(key) => pyo3::exceptions::PyKeyError::new_err((key.unbind(),)),
            Err(error) => error,
        },
        // The source class itself, from bela's module of the same name,
        // constructed with the retained arguments (A6.6).
        NativeError::Raised {
            module,
            class,
            args,
            ..
        } => {
            if let Some(error) = codecs::legacy_exception(module, class, &args) {
                return error;
            }
            let module = crate::naming::sympy_module_path(module);
            let made = (|| -> PyResult<Bound<'_, PyAny>> {
                let args = args
                    .into_iter()
                    .map(|a| value_to_py(py, a, None))
                    .collect::<PyResult<Vec<_>>>()?;
                let namespace = py.import(module.as_ref())?;
                let class = match namespace.getattr(class) {
                    Err(error)
                        if error.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) =>
                    {
                        // LOAD_GLOBAL also searches builtins when a source
                        // module has not shadowed its exception constructor.
                        py.import("builtins")?.getattr(class)?
                    }
                    result => result?,
                };
                class.call1(pyo3::types::PyTuple::new(py, args)?)
            })();
            match made {
                Ok(value) => PyErr::from_value(value),
                Err(error) => error,
            }
        }
    }
}

/// Bind and run operation `op` on converted arguments.
fn run<K: AsRef<str> + Into<String>>(
    py: Python<'_>,
    op: &'static Op,
    positional: Vec<Value>,
    keywords: Vec<(K, Value)>,
    receiver: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let args = bela_native::bind(op, positional, keywords).map_err(|e| error(py, e))?;
    run_bound(py, op, &args, receiver)
}

/// A public function of the native API (`sympy_bela.*`): its results
/// are native views (`Expression` and the native value classes), never SymPy
/// dialect objects. Selected value methods use the same native publication
/// path for scalar and matrix results.
fn native_api(op: &Op) -> bool {
    matches!(
        op.name,
        "EuclideanVector.norm"
            | "EuclideanVector.__getitem__"
            | "EuclideanVector.outer"
            | "NativeMatrix.__getitem__"
            | "NativeMatrix.rank"
            | "Subspace.dimension"
            | "Subspace.contains"
            | "NativeMatrix.norm"
            | "NativeMatrix.eigenvalues"
            | "NativeMatrix.eigenvectors"
            | "Eigenspace.eigenvalue"
            | "Eigenspace.algebraic_multiplicity"
            | "NativeRotation.to_matrix"
            | "NativeAffineTransform.linear"
            | "NativeAffineTransform.to_homogeneous_matrix"
            | "native.solve"
    ) || (op.receiver.is_none()
        && op
            .sympy
            .strip_prefix("sympy_bela.ext.native.")
            .is_some_and(|name| !name.starts_with('_')))
}

/// Run operation `op` on bound arguments.
fn run_bound(
    py: Python<'_>,
    op: &'static Op,
    args: &bela_native::Args,
    receiver: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let r = run_value(py, op, args, receiver)?;
    if native_api(op) {
        return Ok(convert::to_native_view_for(py, r, receiver)?.unbind());
    }
    if op.cacheit {
        return Ok(convert::to_py_held_published(py, r, receiver)?.unbind());
    }
    Ok(convert::to_py_published(py, r, receiver)?.unbind())
}

/// Evaluate the shared operation and publish its engine values before the
/// endpoint selects a Python view.
fn run_value(
    py: Python<'_>,
    op: &'static Op,
    args: &bela_native::Args,
    receiver: Option<&Bound<'_, PyAny>>,
) -> PyResult<Value> {
    crate::panics::dispatch(|| run_value_inner(py, op, args, receiver))
}

fn run_value_inner(
    py: Python<'_>,
    op: &'static Op,
    args: &bela_native::Args,
    receiver: Option<&Bound<'_, PyAny>>,
) -> PyResult<Value> {
    let core = crate::ctx();
    let host = PyHost::with_receiver(py, receiver);
    let ctx = Ctx::new(core, &host);
    let already_native = op.detached && args.native_only();
    let prepared = if op.detached && !already_native {
        Some(
            bela_native::ops::slim_po3_boundary::detached_arguments(&ctx, args)
                .map_err(|e| error(py, e))?,
        )
    } else {
        None
    };
    let args = prepared.as_ref().unwrap_or(args);
    let r = if already_native || (op.detached && args.native_only()) {
        py.detach(|| op.run(&Ctx::new(core, &bela_native::NativeHost), args))
    } else {
        op.run(&ctx, args)
    }
    .map_err(|e| error(py, e))?;
    // An expression result's conversion raises a stashed callback error
    // itself (`Out`); the other kinds check here.
    if !matches!(r, Value::Expr(_)) {
        crate::take_callback_error()?;
    }
    // Publication may call source constructors; keep it outside detach and
    // after the operation's stashed callback failure has been checked.
    let r = if bela_native::ops::slim_po3_boundary::needed(&r) {
        bela_native::ops::slim_po3_boundary::source_result(&ctx, r).map_err(|e| error(py, e))?
    } else {
        r
    };
    Ok(r)
}

/// `repr` and `print("code")` use the same shared operation.
pub(crate) fn expression_repr(py: Python<'_>, e: &bela_core::Expr) -> PyResult<String> {
    let op = OPS[index_of("native.print")?];
    let result = with_ctx(py, |c| {
        bela_native::bind::run_op(
            c,
            op,
            vec![Value::Expr(e.clone()), Value::str("code")],
            vec![],
        )
    })?;
    let Value::Str(text) = result else {
        unreachable!("code printer returns text")
    };
    Ok(text.to_string())
}

/// Run table operation `name` on engine values, giving its native view.
pub(crate) fn run_named<'py>(
    py: Python<'py>,
    name: &str,
    args: Vec<Value>,
) -> PyResult<Bound<'py, PyAny>> {
    let op = OPS[index_of(name)?];
    let result = with_ctx(py, |c| bela_native::bind::run_op(c, op, args, vec![]))?;
    convert::to_native_view(py, result)
}

/// Run a shared kernel function (not a table operation, e.g. a class
/// constructor's body) with the Python host.
pub(crate) fn with_ctx<T>(
    py: Python<'_>,
    f: impl FnOnce(&Ctx<'_>) -> bela_native::Result<T>,
) -> PyResult<T> {
    crate::panics::dispatch(|| {
        let core = crate::ctx();
        let host = PyHost::new(py);
        let ctx = Ctx::new(core, &host);
        let r = f(&ctx).map_err(|e| error(py, e))?;
        crate::take_callback_error()?;
        Ok(r)
    })
}

/// Python arguments as native values: positional, and keywords in order.
pub(crate) fn values(
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<(Vec<Value>, Vec<(String, Value)>)> {
    let positional = args
        .iter()
        .map(|a| convert::to_value(&a))
        .collect::<PyResult<Vec<_>>>()?;
    let mut keywords = vec![];
    if let Some(kw) = kwargs {
        for (k, v) in kw.iter() {
            let k = k.cast::<PyString>()?.to_str()?.to_owned();
            keywords.push((k, convert::to_value(&v)?));
        }
    }
    Ok((positional, keywords))
}

pub(crate) use convert::{retained_value, to_py as value_to_py, to_value};
pub(crate) use object::adopt as adopt_object;

/// A conversion error carried through `bind_with` (re-raised as is).
fn carry(e: PyErr) -> NativeError {
    NativeError::Core(bela_core::Error::Foreign(
        bela_core::foreign::ForeignError::new(crate::foreign_errors::PythonException::new(e)),
    ))
}

/// `sympify(a)` (`S(a)`) of an exact `int` or `float` that `sympify`
/// converts inline (no user converter): its `Integer` or `Float`, as the
/// operation's host conversion makes it, without binding the call.
fn inline_sympify(op: &Op, a: &Bound<'_, PyAny>) -> PyResult<Option<bela_core::Expr>> {
    if !op.identity_on_basic || op.sympy != "sympy.core.sympify.sympify" {
        return Ok(None);
    }
    crate::core::sympify::inline_number(a)
}

/// Call the function operation `name` with Python arguments (a slot such
/// as `S.__call__` that is SymPy's function under another name).
/// Internal transports are strict; dialect mappings are for published adapters.
pub(crate) fn call(
    py: Python<'_>,
    name: &str,
    args: &Bound<'_, PyTuple>,
    kwargs: Option<&Bound<'_, PyDict>>,
) -> PyResult<Py<PyAny>> {
    let op = OPS[index_of(name)?];
    if op.identity_on_basic
        && args.len() == 1
        && kwargs.is_none_or(|k| k.is_empty())
        && let Ok(a) = args.get_item(0)
        && a.cast::<crate::PyExpr>().is_ok()
    {
        return Ok(a.unbind());
    }
    if args.len() == 1
        && kwargs.is_none_or(|k| k.is_empty())
        && let Some(e) = inline_sympify(op, &args.get_item(0)?)?
    {
        return Ok(crate::Out(e).into_pyobject(py)?.unbind());
    }
    let positional = args
        .iter()
        .map(|a| convert::argument(op, &a))
        .collect::<PyResult<Vec<_>>>()?;
    let mut keywords = vec![];
    if let Some(kw) = kwargs {
        for (k, v) in kw.iter() {
            let k = k.cast::<PyString>()?.to_str()?.to_owned();
            keywords.push((k, convert::argument(op, &v)?));
        }
    }
    run(py, op, positional, keywords, None)
}

/// Complete positional transport, proved solely from shared table metadata.
/// All other shapes still use the shared binder and conversion path.
pub(super) fn positional_object_program(
    op: &'static Op,
    arity: usize,
) -> Option<&'static bela_native::object::program::Program> {
    let program = op.object_program?;
    (op.borrow_objects
        && !op.cacheit
        && !op.detached
        && !op.identity_on_basic
        && op.fast.is_none()
        && (op.cached_hash_field.is_none() || program.runtime_owner.is_some())
        && op.foreign_receiver.is_none()
        && op.runtime_class.is_none()
        && op.instance_field.is_none()
        && op.source_defaults.is_empty()
        && op.shape.npos == op.params.len()
        && op
            .params
            .iter()
            .all(|parameter| parameter.ty == bela_native::Ty::Any)
        && arity == op.params.len()
        && program.parameters == arity)
        .then_some(program)
}

pub(super) fn program_receiver_matches(
    op: &'static Op,
    object: &Bound<'_, PyAny>,
) -> PyResult<bool> {
    let Some(expected) = op.object_program.and_then(|program| program.runtime_owner) else {
        return Ok(true);
    };
    if object.cast::<crate::PyExpr>().is_ok() {
        return Ok(false);
    }
    let class = object.get_type();
    let actual = object::native_class_spec(&class)?;
    Ok(object.get_type().is(&class) && actual.is_some_and(|actual| std::ptr::eq(actual, expected)))
}

/// One vectorcall of `op`: the receiver (for a method), then `nargs`
/// positional and `len(kwnames)` keyword arguments at `args`.
///
/// # Safety
/// `args` holds `nargs + len(kwnames)` borrowed references and `kwnames`
/// is NULL or a tuple of `str`, both alive for the call.
pub(super) unsafe fn call_op(
    py: Python<'_>,
    op: &'static Op,
    receiver: Option<Bound<'_, PyAny>>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
    kwnames: *mut ffi::PyObject,
) -> PyResult<Py<PyAny>> {
    // SAFETY: The caller keeps the vector and receiver alive across dispatch.
    crate::panics::dispatch(|| unsafe { call_op_inner(py, op, receiver, args, nargs, kwnames) })
}

unsafe fn call_op_inner(
    py: Python<'_>,
    op: &'static Op,
    receiver: Option<Bound<'_, PyAny>>,
    args: *const *mut ffi::PyObject,
    nargs: usize,
    kwnames: *mut ffi::PyObject,
) -> PyResult<Py<PyAny>> {
    // Methods that call each other through Python nest without a limit of
    // their own.
    if !bela_core::recursion::room_for_crossing() {
        return Err(pyo3::exceptions::PyRecursionError::new_err(
            bela_core::recursion::RECURSION_MSG,
        ));
    }
    if op.cached_hash_field.is_some() && kwnames.is_null() {
        let object = match (&receiver, nargs) {
            (Some(object), 0) => Some(object.clone()),
            (None, 1) => Some(unsafe { Bound::from_borrowed_ptr(py, *args) }),
            _ => None,
        };
        if let Some(object) = object
            && let Some((value, actual)) = fast::cached_hash_field(&object, op.cached_hash_field)?
            && actual.sympy == op.sympy
            && actual.cached_hash_field == op.cached_hash_field
        {
            return Ok(value.unbind());
        }
    }
    // Complete owner programs may retain runtime objects after the ordinary
    // cached-field transport has declined. Conditional programs additionally
    // prove their declared source-instance representation before bypassing bind.
    if kwnames.is_null()
        && let Some(program) =
            positional_object_program(op, nargs + usize::from(receiver.is_some()))
    {
        let objects: Vec<_> = receiver
            .iter()
            .cloned()
            .chain(
                (0..nargs).map(|index| unsafe { Bound::from_borrowed_ptr(py, *args.add(index)) }),
            )
            .collect();
        let matches = match objects.first() {
            Some(object) => program_receiver_matches(op, object)?,
            None => program.runtime_owner.is_none(),
        };
        if matches {
            let host = PyHost::with_receiver(py, receiver.as_ref());
            let ctx = Ctx::new(crate::ctx(), &host);
            let value = host
                .object_program(&ctx, program, objects)
                .map_err(|e| error(py, e))?;
            crate::take_callback_error()?;
            return Ok(value.unbind());
        }
    }
    if kwnames.is_null() && nargs == 0
        && let Some(bela_native::Fast::DefaultReceiver(compute)) = op.fast
        && let Some(object) = &receiver
        // SAFETY: the caller owns the attached receiver throughout this call.
        && let Some(result) = unsafe { fast::raw_receiver(compute, object.as_ptr()) }
    {
        return if result.is_null() {
            Err(PyErr::fetch(py))
        } else {
            Ok(unsafe { Bound::from_owned_ptr(py, result) }.unbind())
        };
    }
    if kwnames.is_null()
        && let Some(bela_native::Fast::Series(codec))=op.fast
        // SAFETY: the caller keeps the vector and receiver alive.
        && let Some(result)=unsafe {fast_series::call(py,bela_native_polys::runtime::fast::series(codec),receiver.as_ref(),args,nargs)}
    {
        return result;
    }
    if let Some(bela_native::Fast::Exprs(compute))=op.fast
        && receiver.is_none() && kwnames.is_null()
        // SAFETY: the caller keeps the positional vector alive.
        && let Some(result)=unsafe{fast::expressions(py,op,compute,args,nargs)}
    {
        return result;
    }
    if let Some(bela_native::Fast::PrimitiveRecords(compute)) = op.fast
        && receiver.is_none()
        && kwnames.is_null()
        // SAFETY: the caller keeps all positional references alive.
        && let Some(result)=unsafe {fast::primitive_records(py,op,compute,args,nargs)}
    {
        return result;
    }
    if matches!(op.fast, Some(bela_native::Fast::ManualSelector))
        && receiver.is_none()
        && kwnames.is_null()
        // SAFETY: the caller keeps the positional vector alive.
        && let Some(result) = unsafe { fast::manual_selector(py, op, args, nargs) }
    {
        return result;
    }
    if matches!(op.fast,Some(bela_native::Fast::PolyExpr(_)|bela_native::Fast::ExprPair(_)|bela_native::Fast::ManualEntry(_)))
        // SAFETY: the caller keeps vector, receiver and keyword names alive.
        && let Some(result)=unsafe{fast::expression_inputs(py,op,receiver.as_ref(),args,nargs,kwnames)}
    {
        return result;
    }
    if matches!(op.fast, Some(bela_native::Fast::FreeGroupSymbol))
        && kwnames.is_null()
        && nargs + usize::from(receiver.is_some()) == 2
    {
        // SAFETY: the caller keeps the entire argument array alive.
        let (cls, symbol) = unsafe {
            match &receiver {
                Some(cls) => (cls.clone(), Bound::from_borrowed_ptr(py, *args)),
                None => (
                    Bound::from_borrowed_ptr(py, *args),
                    Bound::from_borrowed_ptr(py, *args.add(1)),
                ),
            }
        };
        if let Some(result) = free_groups::symbol_constructor(&cls, &symbol) {
            return result;
        }
    }
    if op.cacheit
        && matches!(op.fast, Some(bela_native::Fast::CoeffAdd(_)))
        && kwnames.is_null()
        && nargs == 0
        && let Some(r) = &receiver
    {
        // A saved bound method does not go through method::vectorcall.
        // SAFETY: attached, with the live receiver as the borrowed cache key.
        if let Some(value) = unsafe { result_cache::get(op as *const Op as usize, &[r.as_ptr()]) } {
            // SAFETY: cache get returned a new owned reference.
            return Ok(unsafe { Bound::from_owned_ptr(py, value) }.unbind());
        }
    }
    if op.fast.is_some()
        && kwnames.is_null()
        && let Some(r) = &receiver
        // SAFETY: the caller's contract.
        && let Some(result) = unsafe { fast::try_fast(py, op, r, args, nargs) }
    {
        let result = result?;
        if op.cacheit && matches!(op.fast, Some(bela_native::Fast::CoeffAdd(_))) && nargs == 0 {
            // SAFETY: attached; the receiver and result are live references.
            unsafe {
                result_cache::put(py, op as *const Op as usize, &[r.as_ptr()], result.bind(py))
            };
        }
        return Ok(result);
    }
    // SAFETY: the caller's contract.
    let raw = |i: usize| unsafe { Bound::from_borrowed_ptr(py, *args.add(i)) };
    let shift = usize::from(receiver.is_some());
    let get = |i: usize| -> bela_native::Result<Value> {
        match (&receiver, i) {
            (Some(r), 0) => convert::argument(op, r),
            _ => convert::argument(op, &raw(i - shift)),
        }
        .map_err(carry)
    };
    let bound = if kwnames.is_null() {
        bela_native::bind_with::<&str>(op, nargs + shift, get, [])
    } else {
        // SAFETY: kwnames is a live tuple of str owned by the caller.
        let n = unsafe { ffi::PyTuple_Size(kwnames) } as usize;
        let mut keywords = Vec::with_capacity(n);
        for j in 0..n {
            keywords.push((
                kwname(py, kwnames, j)?,
                convert::argument(op, &raw(nargs + j))?,
            ));
        }
        bela_native::bind_with(op, nargs + shift, get, keywords)
    };
    let bound = bound.map_err(|e| error(py, e))?;
    let r = run_bound(py, op, &bound, receiver.as_ref())?;
    if op.cacheit
        && kwnames.is_null()
        && let Some(recv) = &receiver
        && nargs <= 2
    {
        // SymPy's `cacheit`: the next such call returns this object.
        let mut ptrs = [recv.as_ptr(); 3];
        for (i, p) in ptrs.iter_mut().enumerate().skip(1).take(nargs) {
            // SAFETY: the caller's contract.
            *p = unsafe { *args.add(i - 1) };
        }
        // SAFETY: attached; live borrowed references.
        unsafe { result_cache::put(py, op as *const Op as usize, &ptrs[..=nargs], r.bind(py)) };
    }
    Ok(r)
}

/// The vectorcall body of function `I` (`slf` is its module, or the
/// receiver of a method bound by `native_method.__get__`), run inside
/// PyO3's FFI trampoline (attach count, panics, the deferred-decref pool).
unsafe fn function_body<const I: usize>(
    py: Python<'_>,
    slf: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargs: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    // SAFETY: the vectorcall convention. Only populated slots are installed.
    unsafe { function_call(py, OPS[I], slf, args, nargs as usize, kwnames) }
}

/// See [`function_body`].
unsafe fn function_call(
    py: Python<'_>,
    op: &'static Op,
    slf: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargs: usize,
    kwnames: *mut ffi::PyObject,
) -> PyResult<*mut ffi::PyObject> {
    // A no-argument cacheit function has no runtime key objects to retain.
    // This is result identity/lifetime transport, not default mathematics.
    let cache_empty = op.cacheit && op.receiver.is_none() && nargs == 0 && kwnames.is_null();
    if cache_empty {
        // SAFETY: the empty key has no borrowed argument pointers.
        if let Some(result) = unsafe { result_cache::get(op as *const Op as usize, &[]) } {
            return Ok(result);
        }
    }
    if op.identity_on_basic
        && nargs == 1
        && kwnames.is_null()
        // SAFETY: the vectorcall convention: one live positional argument.
        && let Some(e) = inline_sympify(op, &unsafe { Bound::from_borrowed_ptr(py, *args) })?
    {
        return Ok(crate::Out(e).into_pyobject(py)?.into_ptr());
    }
    // A bound method (`native_method.__get__`) carries its receiver.
    // SAFETY: CPython passes the live `__self__`.
    let receiver = op
        .receiver
        .map(|_| unsafe { Bound::from_borrowed_ptr(py, slf) });
    // SAFETY: the vectorcall convention.
    let result = unsafe { call_op(py, op, receiver, args, nargs, kwnames) }?;
    if cache_empty {
        // SAFETY: attached, no borrowed key pointers, and result is live.
        unsafe { result_cache::put(py, op as *const Op as usize, &[], result.bind(py)) };
    }
    Ok(result.into_ptr())
}

/// The vectorcall entry of function `I`: `sympify(e)` of an expression
/// answered at once, everything else through PyO3's trampoline.
unsafe extern "C" fn entry<const I: usize>(
    slf: *mut ffi::PyObject,
    args: *const *mut ffi::PyObject,
    nargs: ffi::Py_ssize_t,
    kwnames: *mut ffi::PyObject,
) -> *mut ffi::PyObject {
    if OPS[I].identity_on_basic && nargs == 1 && kwnames.is_null() {
        // SAFETY: CPython calls this attached; `args` holds one borrowed
        // reference.
        unsafe {
            let py = Python::assume_attached();
            let a = *args;
            let t = <crate::PyExpr as pyo3::PyTypeInfo>::type_object_raw(py);
            if ffi::PyObject_TypeCheck(a, t) != 0 {
                ffi::Py_IncRef(a);
                return a;
            }
        }
    }
    if matches!(OPS[I].fast, Some(bela_native::Fast::DiscriminantConstant)) {
        // SAFETY: CPython supplies the live argument and keyword arrays.
        if let Some(result) = unsafe {
            fast::discriminant_constant(
                Python::assume_attached(),
                OPS[I],
                args,
                nargs as usize,
                kwnames,
            )
        } {
            return result;
        }
    }
    if let Some(fast) = OPS[I].fast
        && kwnames.is_null()
        // SAFETY: CPython calls this attached with `nargs` borrowed
        // references at `args`.
        && let Some(r) = unsafe {
            match fast {
                bela_native::Fast::Series(codec) => fast_series::raw(
                    bela_native_polys::runtime::fast::series(codec),
                    OPS[I].receiver.map(|_| slf),
                    args,
                    nargs as usize,
                ),
                // The one argument: a bound method's receiver (`slf`, the
                // vector holding only the other arguments), else `args[0]`.
                bela_native::Fast::SingleArgIdentity
                    if nargs == ffi::Py_ssize_t::from(OPS[I].receiver.is_none()) =>
                {
                    let value = if OPS[I].receiver.is_some() { slf } else { *args };
                    ffi::Py_IncRef(value);
                    Some(value)
                }
                bela_native::Fast::DefaultReceiver(compute) if OPS[I].receiver.is_some() && nargs == 0 => {
                    fast::raw_receiver(compute, slf)
                }
                bela_native::Fast::Exprs(compute) if OPS[I].receiver.is_none() => {
                    fast::raw_expressions(OPS[I], compute, args, nargs as usize)
                }
                bela_native::Fast::Dense(d) => fast_dense::try_dense(d, args, nargs as usize),
                bela_native::Fast::Sets(s) => fast_sets::try_sets(s, args, nargs as usize),
                bela_native::Fast::MakeArgs(and) if nargs == 1 => fast_sets::make_args(and, *args),
                // A saved bound domain method should take the same raw
                // operator path as `K.add(a, b)` through its descriptor.
                bela_native::Fast::DomBinary(_) => {
                    fast::try_raw(fast, slf, args, nargs as usize)
                }
                _ => None,
            }
        }
    {
        return r;
    }
    // SAFETY: the vectorcall convention, attached.
    unsafe { fastcall::<Slot<I>>(slf, args, nargs, kwnames) }
}

struct Slot<const I: usize>;

impl<const I: usize> MethodDef<fastcall::Func> for Slot<I> {
    const METH: fastcall::Func = function_body::<I>;
}

/// Keyword name `j` of a vectorcall's `kwnames`, borrowed: the tuple (held
/// by the caller for the call) keeps the `str` and its UTF-8 alive.
fn kwname<'a>(py: Python<'_>, kwnames: *mut ffi::PyObject, j: usize) -> PyResult<&'a str> {
    // SAFETY: `kwnames` is a live tuple of str; `j` is in range.
    unsafe {
        let item = ffi::PyTuple_GetItem(kwnames, j as ffi::Py_ssize_t);
        if item.is_null() {
            return Err(PyErr::fetch(py));
        }
        let mut size: ffi::Py_ssize_t = 0;
        let p = ffi::PyUnicode_AsUTF8AndSize(item, &mut size);
        if p.is_null() {
            return Err(PyErr::fetch(py));
        }
        let bytes = std::slice::from_raw_parts(p.cast::<u8>(), size as usize);
        Ok(std::str::from_utf8_unchecked(bytes))
    }
}

type Fast = unsafe extern "C" fn(
    *mut ffi::PyObject,
    *const *mut ffi::PyObject,
    ffi::Py_ssize_t,
    *mut ffi::PyObject,
) -> *mut ffi::PyObject;

/// Sixteen expansions of `$each` at `$base`, `$base + $step`, ...
macro_rules! sixteen {
    ($each:ident, $base:expr, $step:expr) => {
        [
            $each!($base),
            $each!($base + 1 * $step),
            $each!($base + 2 * $step),
            $each!($base + 3 * $step),
            $each!($base + 4 * $step),
            $each!($base + 5 * $step),
            $each!($base + 6 * $step),
            $each!($base + 7 * $step),
            $each!($base + 8 * $step),
            $each!($base + 9 * $step),
            $each!($base + 10 * $step),
            $each!($base + 11 * $step),
            $each!($base + 12 * $step),
            $each!($base + 13 * $step),
            $each!($base + 14 * $step),
            $each!($base + 15 * $step),
        ]
    };
}
macro_rules! trampoline {
    ($i:expr) => {
        if $i < OPS.len() {
            Some(entry::<{ $i }> as Fast)
        } else {
            None
        }
    };
}
macro_rules! trampoline_row {
    ($i:expr) => {
        sixteen!(trampoline, $i, 1)
    };
}
macro_rules! trampoline_block {
    ($i:expr) => {
        sixteen!(trampoline_row, $i, 16)
    };
}

/// How many table slots have a vectorcall entry.
const TRAMPOLINE_COUNT: usize = 3 * 4096;

/// One vectorcall entry per operation: a C function cannot tell which
/// operation it is, and the module must stay its `__self__`. Spare slots
/// contain `None`, so they do not instantiate unused `entry` functions.
/// Slot `i` is `TRAMPOLINES[i / 4096][i / 256 % 16][i / 16 % 16][i % 16]`.
static TRAMPOLINES: [[[[Option<Fast>; 16]; 16]; 16]; TRAMPOLINE_COUNT / 4096] = [
    sixteen!(trampoline_block, 0, 256),
    sixteen!(trampoline_block, 4096, 256),
    sixteen!(trampoline_block, 8192, 256),
];

/// Whether every default of `op` can be written in a text signature.
pub(super) fn literal_defaults(op: &Op) -> bool {
    op.instance_field.is_none()
        && op.signature_annotations.is_empty()
        && op.params.iter().all(|p| {
            !matches!(
                p.default,
                Some(Lit::Name(_) | Lit::Captured(..) | Lit::SharedDict(_) | Lit::SharedList(_))
            )
        })
}

/// The captured default `module.name` (G28): recorded from the bela
/// module's object the first time (`sympy.` read as `sympy_bela.`), so the
/// binder and `__defaults__` hand out that one object.
pub(super) fn capture_default(py: Python<'_>, module: &str, name: &'static str) -> PyResult<Value> {
    use bela_native::object::defaults;
    if !defaults::is_captured(module, name) {
        let object = py
            .import(crate::naming::sympy_module_path(module).as_ref())?
            .getattr(name)?;
        defaults::capture(module, name, convert::retained_value(&object));
    }
    Ok(defaults::captured(module, name))
}

fn index_of(name: &str) -> PyResult<usize> {
    static INDEX: OnceLock<hashbrown::HashMap<&'static str, usize>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = hashbrown::HashMap::with_capacity(OPS.len());
            for (i, op) in OPS.iter().enumerate() {
                // Keep the original first-match policy for overlapping owners.
                index.entry(op.name).or_insert(i);
            }
            index
        })
        .get(name)
        .copied()
        .ok_or_else(|| PyRuntimeError::new_err(format!("no native operation {name}")))
}

static DEFS: OnceLock<Vec<usize>> = OnceLock::new();

/// [`defs`] once made (no initialization: callable where nothing may
/// panic).
pub(super) fn defs_ready() -> Option<&'static [usize]> {
    DEFS.get().map(Vec::as_slice)
}

/// The leaked method definitions of the functions, by table index.
pub(super) fn defs() -> &'static [usize] {
    DEFS.get_or_init(|| {
        assert!(
            OPS.len() <= TRAMPOLINE_COUNT,
            "add trampolines for {} operations",
            OPS.len()
        );
        OPS.iter()
            .enumerate()
            .map(|(i, op)| {
                let name = CString::new(op.short_name()).expect("no NUL");
                let doc = op.documentation(crate::sympy_docs::sympy_doc).unwrap_or("");
                let doc = format!("{}{}\n--\n\n{doc}", op.short_name(), op.text_signature());
                let doc = CString::new(doc.replace('\0', "")).expect("no NUL");
                let def = Box::new(ffi::PyMethodDef {
                    ml_name: name.into_raw().cast_const(),
                    ml_meth: ffi::PyMethodDefPointer {
                        PyCFunctionFastWithKeywords: TRAMPOLINES[i / 4096][i / 256 % 16]
                            [i / 16 % 16][i % 16]
                            .expect("one trampoline per native operation"),
                    },
                    ml_flags: ffi::METH_FASTCALL | ffi::METH_KEYWORDS,
                    ml_doc: doc.into_raw().cast_const(),
                });
                Box::into_raw(def) as usize
            })
            .collect()
    })
}

/// The builtin function of operation `name`, bound to `module` (its
/// `__self__`, and its `__module__` by name).
pub(crate) fn function<'py>(module: &Bound<'py, PyAny>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    let py = module.py();
    let i = index_of(name)?;
    let op = OPS[i];
    codecs::validate_fast(i)?;
    // Function defaults are captured when the module defines its callable,
    // just as method defaults are captured by _native_install below.
    for parameter in op.params {
        if let Some(Lit::Captured(module, name)) = parameter.default {
            capture_default(py, module, name)?;
        }
    }
    if op.signature_builtin_annotations {
        for (_, name) in op.signature_annotations {
            signature_type(py, name)?;
        }
    }
    if op.receiver.is_some() && !op.staticmethod {
        return Err(PyRuntimeError::new_err(format!(
            "{name} is not a native function"
        )));
    }
    if op.staticmethod || !literal_defaults(op) || op.default_object || op.printer.is_some() {
        // Static operations must not acquire their module as a bound receiver.
        // Object defaults also need an exact `__signature__`.
        let f = method::new_function(py, i)?;
        let modname = module.getattr(pyo3::intern!(py, "__name__"))?;
        f.setattr("__name__", op.short_name())?;
        f.setattr("__qualname__", op.short_name())?;
        f.setattr("__module__", modname)?;
        f.setattr("__doc__", op.documentation(crate::sympy_docs::sympy_doc))?;
        function_objects()
            .lock()
            .map_err(|_| PyRuntimeError::new_err("native function registry poisoned"))?
            .push((i, f.clone().unbind()));
        return Ok(f.into_any());
    }
    let def = defs()[i] as *mut ffi::PyMethodDef;
    let modname = module.getattr(pyo3::intern!(py, "__name__"))?;
    // SAFETY: `def` is leaked (static); module and name are live.
    unsafe {
        let f = ffi::PyCMethod_New(def, module.as_ptr(), modname.as_ptr(), std::ptr::null_mut());
        Bound::from_owned_ptr_or_err(py, f)
    }
}

/// Add the builtin functions of the operations `names` to module `m`.
pub(crate) fn add_functions(m: &Bound<'_, PyModule>, names: &[&str]) -> PyResult<()> {
    for name in names {
        m.add(*name, function(m.as_any(), name)?)?;
    }
    Ok(())
}

/// `inspect.Signature` of an operation, defaults as Python objects.
pub(super) fn signature<'py>(py: Python<'py>, op: &Op) -> PyResult<Bound<'py, PyAny>> {
    signature_with_receiver(py, op, false)
}

fn signature_with_receiver<'py>(
    py: Python<'py>,
    op: &Op,
    bound: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let inspect = py.import("inspect")?;
    if let Some(text) = op.signature_override {
        // Forwarding methods publish the same declarative signature as builtin
        // functions, independently of their permissive transport parameters.
        return inspect.getattr("_signature_fromstr")?.call1((
            inspect.getattr("Signature")?,
            py.None(),
            text,
        ));
    }
    let param = inspect.getattr("Parameter")?;
    let empty = param.getattr("empty")?;
    let mut params = vec![];
    for p in op.params.iter().skip(usize::from(bound)) {
        if op.printer.is_some() && p.kind == Kind::VarKwargs {
            continue;
        }
        let kind = param.getattr(match p.kind {
            Kind::Positional => "POSITIONAL_OR_KEYWORD",
            Kind::PositionalOnly => "POSITIONAL_ONLY",
            Kind::KeywordOnly => "KEYWORD_ONLY",
            Kind::VarArgs => "VAR_POSITIONAL",
            Kind::VarKwargs => "VAR_KEYWORD",
        })?;
        let default = match p.default {
            None => empty.clone(),
            Some(Lit::Name(n)) => convert::to_py(py, Value::Builtin(n), None)?,
            Some(Lit::Captured(m, n)) => convert::to_py(py, capture_default(py, m, n)?, None)?,
            Some(l) => convert::to_py(py, l.value(), None)?,
        };
        let kw = PyDict::new(py);
        kw.set_item("default", default)?;
        if let Some((_, annotation)) = op
            .signature_annotations
            .iter()
            .find(|(name, _)| *name == p.name)
        {
            if op.signature_builtin_annotations {
                kw.set_item("annotation", signature_type(py, annotation)?)?;
            } else {
                kw.set_item("annotation", annotation)?;
            }
        }
        params.push(param.call((p.name, kind), Some(&kw))?);
    }
    if let Some(printer) = op.printer {
        // SymPy's `_PrintFunction.__signature__`: the printer's current
        // settings as keyword-only parameters in place of `**settings`.
        let (module, class) = printer.rsplit_once('.').unwrap_or(("", printer));
        let cls = py
            .import(crate::naming::sympy_module_path(module).as_ref())?
            .getattr(class)?;
        let settings = cls.call_method0("_get_initial_settings")?;
        let kind = param.getattr("KEYWORD_ONLY")?;
        for item in settings.call_method0("items")?.try_iter()? {
            let (k, v): (Bound<'_, PyAny>, Bound<'_, PyAny>) = item?.extract()?;
            let kw = PyDict::new(py);
            kw.set_item("default", v)?;
            params.push(param.call((k, &kind), Some(&kw))?);
        }
    }
    let kw = PyDict::new(py);
    if let Some((_, annotation)) = op
        .signature_annotations
        .iter()
        .find(|(name, _)| *name == "return")
    {
        if op.signature_builtin_annotations {
            kw.set_item("return_annotation", signature_type(py, annotation)?)?;
        } else {
            kw.set_item("return_annotation", annotation)?;
        }
    }
    inspect.getattr("Signature")?.call((params,), Some(&kw))
}

/// Fixed table introspection metadata, not argument conversion or evaluation.
fn signature_type<'py>(py: Python<'py>, name: &'static str) -> PyResult<Bound<'py, PyAny>> {
    let (module, name) = name.rsplit_once('.').unwrap_or(("builtins", name));
    convert::to_py(py, capture_default(py, module, name)?, None)
}

/// The `native_function` objects made so far, by table index: a kernel
/// reads an attribute callers set on one (`dynamicsymbols._t`) through
/// `Host::op_attribute`.
fn function_objects() -> &'static Mutex<Vec<(usize, Py<PyAny>)>> {
    static OBJECTS: OnceLock<Mutex<Vec<(usize, Py<PyAny>)>>> = OnceLock::new();
    OBJECTS.get_or_init(Default::default)
}

/// Attribute `name` of operation `op`'s function object (the latest one
/// made), or None when it has no such attribute.
pub(crate) fn op_attribute<'py>(
    py: Python<'py>,
    op: &'static Op,
    name: &str,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(f) = function_objects()
        .lock()
        .map_err(|_| PyRuntimeError::new_err("native function registry poisoned"))?
        .iter()
        .rev()
        .find(|(i, _)| std::ptr::eq(OPS[*i], op))
        .map(|(_, f)| f.clone_ref(py))
    else {
        return Ok(None);
    };
    let f = f.into_bound(py);
    if !f.hasattr(name)? {
        return Ok(None);
    }
    f.getattr(name).map(Some)
}

/// The installed native methods (by address), so the host can tell a class
/// overriding a method from one keeping the native method.
fn installed() -> &'static Mutex<HashSet<usize>> {
    static SET: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();
    SET.get_or_init(Default::default)
}

pub(crate) fn is_native_method(obj: &Bound<'_, PyAny>) -> bool {
    // Every native method is installed by `_native_install` (a cheap type
    // check first; the registry confirms).
    method::is_method(obj)
        && installed()
            .lock()
            .is_ok_and(|s| s.contains(&(obj.as_ptr() as usize)))
}

/// Whether this descriptor belongs to a function evaluated by the core Func
/// dispatcher. Other native eval methods still need their table callback.
pub(crate) fn is_core_function_method(obj: &Bound<'_, PyAny>) -> bool {
    is_native_method(obj)
        && OPS[method::op_of(obj.as_ptr())]
            .receiver
            .and_then(bela_core::Func::from_name)
            .is_some()
}

/// Native builtin identity by method-definition entry point, not its mutable
/// module binding or name. Used only as runtime replacement metadata.
pub(crate) fn is_operation_function(object: &Bound<'_, PyAny>, name: &str) -> bool {
    let Ok(index) = index_of(name) else {
        return false;
    };
    if let Some(operation) = method::inline_function_operation(object) {
        return std::ptr::eq(operation, OPS[index]);
    }
    // SAFETY: attached Python object; defs are leaked for process lifetime.
    unsafe {
        if ffi::PyCFunction_Check(object.as_ptr()) == 0 {
            return false;
        }
        let actual = ffi::PyCFunction_GetFunction(object.as_ptr()).map(|f| f as usize);
        let definition = defs()[index] as *const ffi::PyMethodDef;
        actual == Some((*definition).ml_meth.PyCFunction as usize)
    }
}

/// A table method's entry-point identity and retained receiver. Pure metadata;
/// it neither calls the method nor trusts mutable Python name attributes.
pub(super) fn bound_operation<'py>(
    object: &Bound<'py, PyAny>,
) -> Option<(&'static str, Bound<'py, PyAny>)> {
    bound_operation_entry(object).map(|(operation, receiver)| (operation.name, receiver))
}

pub(super) fn bound_operation_entry<'py>(
    object: &Bound<'py, PyAny>,
) -> Option<(&'static Op, Bound<'py, PyAny>)> {
    // Object-model methods bind as real Python methods. Inspect their exact
    // builtin method type and immutable descriptor metadata, not __name__.
    static METHOD_TYPE: OnceLock<Option<usize>> = OnceLock::new();
    let method_type = METHOD_TYPE.get_or_init(|| {
        let library = type_watch::process_library()?;
        // Optional documented CPython type symbol, not an object-layout read.
        // Missing symbols only decline this optimization. Unlike importing
        // types or compiling a prototype, this runs no Python/audit hooks.
        // SAFETY: CPython's builtin type stays loaded for the process lifetime.
        unsafe {
            let pointer = *library
                .get::<*mut ffi::PyTypeObject>(b"PyMethod_Type\0")
                .ok()?;
            (!pointer.is_null()).then_some(pointer as usize)
        }
    });
    if method_type.is_some_and(|pointer| object.get_type().as_ptr() as usize == pointer) {
        let function = object.getattr("__func__").ok()?;
        let op = method::operation(&function)?;
        return Some((op, object.getattr("__self__").ok()?));
    }
    let op = cfunction_operation(object)?;
    op.receiver?;
    // SAFETY: attached live Python object (a builtin function, checked).
    unsafe {
        let receiver = ffi::PyCFunction_GetSelf(object.as_ptr());
        if receiver.is_null() {
            return None;
        }
        Some((op, Bound::from_borrowed_ptr(object.py(), receiver)))
    }
}

/// The table operation a builtin function object runs (by its static
/// method definition, not its name).
fn cfunction_operation(object: &Bound<'_, PyAny>) -> Option<&'static Op> {
    static ENTRIES: OnceLock<hashbrown::HashMap<usize, usize>> = OnceLock::new();
    // SAFETY: attached live Python object; method definitions are static.
    unsafe {
        if ffi::PyCFunction_Check(object.as_ptr()) == 0 {
            return None;
        }
        let function = ffi::PyCFunction_GetFunction(object.as_ptr())? as usize;
        let entries = ENTRIES.get_or_init(|| {
            defs()
                .iter()
                .enumerate()
                .map(|(i, def)| {
                    let def = *def as *const ffi::PyMethodDef;
                    ((*def).ml_meth.PyCFunction as usize, i)
                })
                .collect()
        });
        Some(OPS[*entries.get(&function)?])
    }
}

/// The table function (not a method) a Python callable is.
pub(super) fn native_function(object: &Bound<'_, PyAny>) -> Option<&'static Op> {
    method::function_operation(object)
        .or_else(|| cfunction_operation(object))
        .filter(|op| op.receiver.is_none())
}

/// `_native_function(name, module)`: the builtin of operation `name` for a
/// Python module (`series = _native_function("series", sys.modules[__name__])`).
/// Without a module, the extension module's builtin, made once per name (the
/// private helpers that call it on every use get the same object).
#[pyfunction]
#[pyo3(signature = (name, module=None))]
fn _native_function<'py>(
    py: Python<'py>,
    name: &str,
    module: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    // Units' adapters call this on every use: one builtin per (name, module).
    static MADE: pyo3::sync::PyOnceLock<Py<pyo3::types::PyDict>> = pyo3::sync::PyOnceLock::new();
    let cache = MADE
        .get_or_init(py, || pyo3::types::PyDict::new(py).unbind())
        .bind(py);
    let module = match module {
        Some(module) => module.clone(),
        None => py.import("sympy_bela._sympy_bela")?.into_any(),
    };
    let key = (name, module.as_ptr() as usize);
    if let Some(f) = cache.get_item(key)? {
        return Ok(f);
    }
    let f = function(&module, name)?;
    cache.set_item(key, &f)?;
    Ok(f)
}

pub(super) static MATRIX_GETITEM: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();

/// `_native_install(cls, "Expr")`: install the native methods of class
/// `name` on `cls`.
#[pyfunction]
pub(crate) fn _native_install(cls: &Bound<'_, PyType>, name: &str) -> PyResult<()> {
    classes::register(cls, name)?;
    // The Python class becomes its native class's namespace (A7.7).
    object::install_class_view(cls, name)?;
    if name == "MatrixBase" {
        MATRIX_GETITEM
            .get_or_try_init(cls.py(), || cls.getattr("__getitem__").map(Bound::unbind))?;
    }
    let py = cls.py();
    for op in bela_native::methods_of(name) {
        if let Some((module, scope)) = op.runtime_class {
            // Capture only the owning runtime; the kernel still reads its
            // module globals live. No frontend mathematical body is invoked.
            bela_native::object::defaults::capture(
                module,
                scope,
                Value::ClassIdentity(class_identity::capture(cls.as_any())?),
            );
        }
        // Captured defaults are the module's objects now, when the class
        // is defined (G28).
        for p in op.params {
            if let Some(Lit::Captured(m, n)) = p.default {
                capture_default(py, m, n)?;
            }
        }
        let i = index_of(op.name)?;
        codecs::validate_fast(i)?;
        let m = method::new(py, i)?;
        let short = op.short_name();
        if op.source_frame {
            method::retain_source_frame(&m, &cls.getattr(short)?)?;
        }
        let doc = op.documentation(crate::sympy_docs::sympy_doc);
        let qualname = format!("{}.{short}", cls.qualname()?);
        m.setattr("__name__", short)?;
        m.setattr("__qualname__", qualname)?;
        m.setattr("__module__", cls.getattr(pyo3::intern!(py, "__module__"))?)?;
        m.setattr("__doc__", doc)?;
        m.setattr("__objclass__", cls)?;
        installed()
            .lock()
            .map_err(|_| PyRuntimeError::new_err("native method registry poisoned"))?
            .insert(m.as_ptr() as usize);
        if op.classmethod {
            let builtins = py.import("builtins")?;
            cls.setattr(short, builtins.getattr("classmethod")?.call1((m,))?)?;
            continue;
        }
        if op.staticmethod {
            let builtins = py.import("builtins")?;
            cls.setattr(short, builtins.getattr("staticmethod")?.call1((m,))?)?;
            continue;
        }
        cls.setattr(short, m)?;
    }
    // Capture node hooks only after installing methods: empty Source shells
    // must use their native constructor and _eval_evalf/_eval_subs hooks,
    // including constructor-initialized slots after substitution.
    for spec in bela_native::object::class::all() {
        if spec.name == name
            && matches!(
                bela_native::object::class::layout(spec),
                bela_native::object::class::Layout::BasicBacked
                    | bela_native::object::class::Layout::BasicSlots { .. }
            )
        {
            let handle = crate::core::basic::opaque_handle(cls)?;
            let class = handle
                .cast::<crate::opaque::PyOpaqueClass>()?
                .get()
                .class()
                .clone();
            bela_native::object::class::set_host_node_class(spec, class);
        }
    }
    scalar_slots::capture(cls, name)?;
    Ok(())
}

/// `_native_ops()`: `(name, sympy name, text signature)` of every
/// operation (for the coverage report and the signature tests).
#[pyfunction]
fn _native_ops() -> Vec<(&'static str, &'static str, String)> {
    OPS.iter()
        .map(|op| (op.name, op.sympy, op.text_signature()))
        .collect()
}

#[pyfunction]
fn _native_namespace_hint(name: &str) -> Option<String> {
    bela_core::native_names::missing_name_hint("module", name)
}

pub(crate) fn missing_attribute(class: &str, scope: &str, name: &str) -> PyErr {
    let hint = bela_core::native_names::missing_name_hint(scope, name)
        .or_else(|| {
            if scope == "polynomial" {
                bela_core::native_names::missing_name_hint("expression", name)
            } else {
                None
            }
        })
        .unwrap_or_default();
    pyo3::exceptions::PyAttributeError::new_err(format!(
        "'{class}' object has no attribute '{name}'{hint}"
    ))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<record::Record>()?;
    m.add_class::<record_field::Field>()?;
    m.add_class::<record_field::Handle>()?;
    record_field::remember_getter(m.py());
    m.add_class::<shared_map::Mapping>()?;
    random::initialize(m.py())?;
    object::register(m)?;
    free_groups::initialize(m.py());
    shared_map::initialize(m.py())?;
    m.add("native_method", method::method_type(m.py())?)?;
    m.add("native_function", method::function_type(m.py())?)?;
    m.add(
        "native_print_function",
        method::print_function_type(m.py())?,
    )?;
    m.add_class::<convert::NativeIter>()?;
    m.add("HeldExpression", codecs::held_math::class(m.py()))?;
    m.add("MathSet", codecs::native_set::class(m.py()))?;
    property::register(m)?;
    m.add_function(wrap_pyfunction!(_native_function, m)?)?;
    m.add_function(wrap_pyfunction!(_native_install, m)?)?;
    m.add_function(wrap_pyfunction!(_native_namespace_hint, m)?)?;
    m.add_function(wrap_pyfunction!(free_groups::_free_group_init, m)?)?;
    m.add_function(wrap_pyfunction!(free_groups::_free_group_generators, m)?)?;
    m.add_function(wrap_pyfunction!(free_groups::_free_group_word, m)?)?;
    m.add_function(wrap_pyfunction!(_native_ops, m)?)?;
    internal::register(m)?;
    register_features(m)
}

mod shared;

/// Record a public owning view in the weak data-identity cache.
pub(crate) fn remember_owned_view(object: &Bound<'_, PyAny>) -> PyResult<()> {
    shared::extract(object)?;
    Ok(())
}
pub(crate) mod shared_map;

pub(crate) mod atom_display;
mod dict_watch;
mod record;
mod record_field;
mod record_profile;
mod scalar_slots;
pub(crate) mod type_watch;

pub(crate) use host::builtin_dict_storage_iterator;
