//! PyObject ⇄ native value, mechanically.
//!
//! In: SymPy objects become `Expr` (no copy), `None`/`bool`/exact `int`
//! their native kinds, and every other object stays `Foreign` (the shared
//! kernel hands it back to the host for SymPy's `sympify`, `bool()`, ...).
//! Out: each value kind has one Python counterpart; a matrix takes the
//! class the kernel chose (the receiver's, or `MutableDenseMatrix`).

use crate::nesting::Level;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use std::sync::Arc;

use bela_native::Value;
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyTuple};

use crate::{Out, PyExpr};

/// A Python object carried through the shared layer.
pub(crate) struct PyObj(pub(crate) Py<PyAny>);

/// The Python object of a foreign value.
pub(crate) fn foreign<'py>(py: Python<'py>, v: &Value) -> Option<Bound<'py, PyAny>> {
    match v {
        Value::Foreign(f) => f.downcast_ref::<PyObj>().map(|o| o.0.bind(py).clone()),
        _ => None,
    }
}

pub(crate) fn argument(op: &bela_native::Op, obj: &Bound<'_, PyAny>) -> PyResult<Value> {
    // The commonest arguments first, answered as below would: an exact
    // `int` (never a bare float, polynomial view or domain element) and a
    // SymPy expression (no class tested below is a subclass of `Base`).
    if !op.borrow_objects {
        if let Some(i) = crate::core::exact_integer(obj)? {
            return Ok(Value::Int(i));
        }
        if let Ok(e) = obj.cast::<PyExpr>() {
            return Ok(expression_value(e));
        }
    }
    let native = bela_native::bind::floats::is_native(op);
    if native && contains_bare_float(obj)? {
        native_argument(obj, op.name == "native.Float")
    } else if let Some(value) = super::polynomial::argument(op, obj) {
        Ok(value)
    } else if op.borrow_objects {
        Ok(super::free_groups::raw(if native {
            obj.clone()
        } else {
            dialect_object(obj)?
        }))
    } else if op.detached
        && let Ok(p) = obj.cast::<crate::polys::rings::PyPolyElement>()
    {
        // Native-backed mutable objects ordinarily retain their host
        // identity. Detached value kernels instead consume an owned
        // snapshot, just as the former standalone bindings did.
        let p = p.borrow();
        Ok(Value::element(
            &bela_polys::domain::Dom::Poly(p.value.ring().clone()),
            p.value.coefficient(),
        ))
    } else {
        to_value(obj)
    }
}

/// `obj` as a SymPy-dialect operation that works on Python objects takes it:
/// a native expression or set, also inside (exact) tuples and lists, becomes
/// its SymPy view. Every dialect function accepts both views, and such an
/// operation asks its arguments for SymPy's attributes. Anything else, and a
/// container without native views, is the same object.
pub(crate) fn dialect_object<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    // Deeper than any argument nests; a container can also hold itself.
    dialect_object_to(obj, 8)
}

fn dialect_object_to<'py>(obj: &Bound<'py, PyAny>, depth: u8) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    if let Ok(e) = obj.cast_exact::<crate::bindings::expression::Expression>() {
        return e.get().dialect_view(py);
    }
    if depth > 0
        && let Ok(t) = obj.cast_exact::<PyTuple>()
    {
        return Ok(match dialect_items(t.iter(), depth - 1)? {
            Some(items) => PyTuple::new(py, items)?.into_any(),
            None => obj.clone(),
        });
    }
    if depth > 0
        && let Ok(l) = obj.cast_exact::<PyList>()
    {
        return Ok(match dialect_items(l.iter(), depth - 1)? {
            Some(items) => PyList::new(py, items)?.into_any(),
            None => obj.clone(),
        });
    }
    match super::set_expression(obj) {
        Some(set) => crate::Out(set).into_pyobject(py),
        None => Ok(obj.clone()),
    }
}

/// The converted items of a container, if any of them changed.
fn dialect_items<'py>(
    items: impl Iterator<Item = Bound<'py, PyAny>>,
    depth: u8,
) -> PyResult<Option<Vec<Bound<'py, PyAny>>>> {
    let mut changed = false;
    let converted = items
        .map(|item| {
            let view = dialect_object_to(&item, depth)?;
            changed |= !view.is(&item);
            Ok(view)
        })
        .collect::<PyResult<Vec<_>>>()?;
    Ok(changed.then_some(converted))
}

/// A Python or NumPy binary float: the input of the native float gate.
pub(crate) fn bare_float(obj: &Bound<'_, PyAny>) -> Option<f64> {
    if let Ok(f) = obj.cast::<pyo3::types::PyFloat>() {
        return Some(f.value());
    }
    let ty = obj.get_type();
    let numpy = ty
        .module()
        .is_ok_and(|m| m.to_str().is_ok_and(|m| m == "numpy"));
    let float = ty.name().is_ok_and(|n| {
        n.to_str()
            .is_ok_and(|n| n.starts_with("float") || n == "longdouble")
    });
    if numpy && float {
        return obj.extract::<f64>().ok();
    }
    None
}

/// A Python or NumPy binary complex: two floats, under the same gate.
pub(crate) fn bare_complex(obj: &Bound<'_, PyAny>) -> Option<(f64, f64)> {
    if let Ok(z) = obj.cast::<pyo3::types::PyComplex>() {
        return Some((z.real(), z.imag()));
    }
    numpy_complex(obj)
}

fn numpy_complex(obj: &Bound<'_, PyAny>) -> Option<(f64, f64)> {
    let ty = obj.get_type();
    let numpy = ty
        .module()
        .is_ok_and(|m| m.to_str().is_ok_and(|m| m == "numpy"));
    let complex = ty.name().is_ok_and(|n| {
        n.to_str()
            .is_ok_and(|n| n.starts_with("complex") || n == "clongdouble")
    });
    if !(numpy && complex) {
        return None;
    }
    let z = obj.extract::<num_complex::Complex<f64>>().ok()?;
    Some((z.re, z.im))
}

/// An argument of a native operation that holds a float. Python and NumPy
/// floats (also inside lists, tuples and dicts) arrive as native floats, so
/// the engine's float gate sees them; Python and NumPy complex numbers
/// arrive as host complex numbers, which the gate asks the host about;
/// everything else converts as usual.
fn native_argument(obj: &Bound<'_, PyAny>, explicit_float: bool) -> PyResult<Value> {
    if let Some(x) = bare_float(obj) {
        return Ok(Value::Float(x));
    }
    if let Some((re, im)) = bare_complex(obj) {
        if !explicit_float && obj.is_instance_of::<pyo3::types::PyComplex>() {
            return bela_native::bind::floats::exact_complex(crate::ctx(), re, im)
                .map(Value::Expr)
                .map_err(crate::err);
        }
        let z = pyo3::types::PyComplex::from_doubles(obj.py(), re, im).into_any();
        return Ok(Value::Foreign(Arc::new(PyObj(z.unbind()))));
    }
    let _level = Level::enter(obj.py())?;
    if let Ok(l) = obj.cast_exact::<PyList>() {
        return Ok(Value::List(
            l.iter()
                .map(|x| native_argument(&x, explicit_float))
                .collect::<PyResult<_>>()?,
        ));
    }
    if let Ok(t) = obj.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(
            t.iter()
                .map(|x| native_argument(&x, explicit_float))
                .collect::<PyResult<_>>()?,
        ));
    }
    if let Ok(d) = obj.cast_exact::<PyDict>()
        && contains_bare_float(d.as_any())?
    {
        let mut items = Vec::with_capacity(d.len());
        for (k, v) in d.iter() {
            items.push((
                native_argument(&k, explicit_float)?,
                native_argument(&v, explicit_float)?,
            ));
        }
        return Ok(Value::Dict(items));
    }
    to_value(obj)
}

fn contains_bare_float(obj: &Bound<'_, PyAny>) -> PyResult<bool> {
    if bare_float(obj).is_some() || bare_complex(obj).is_some() {
        return Ok(true);
    }
    let any = |items: &mut dyn Iterator<Item = Bound<'_, PyAny>>| {
        let _level = Level::enter(obj.py())?;
        for x in items {
            if contains_bare_float(&x)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if let Ok(d) = obj.cast_exact::<PyDict>() {
        return any(&mut d.iter().flat_map(|(k, v)| [k, v]));
    }
    if let Ok(l) = obj.cast_exact::<PyList>() {
        return any(&mut l.iter());
    }
    if let Ok(t) = obj.cast_exact::<PyTuple>() {
        return any(&mut t.iter());
    }
    Ok(false)
}

/// Preserve an opaque runtime attribute's exact object identity.
pub(crate) fn retained_value(obj: &Bound<'_, PyAny>) -> Value {
    super::free_groups::raw(obj.clone())
}
/// A SymPy expression's value: a poly keeps its native representation (no
/// expression node).
fn expression_value(e: &Bound<'_, PyExpr>) -> Value {
    if let Some((rep, pure)) = e.get().inner.poly_rep() {
        return Value::poly(rep.get().inner.clone(), pure);
    }
    Value::Expr(crate::operand(e))
}

pub(crate) fn to_value(obj: &Bound<'_, PyAny>) -> PyResult<Value> {
    // `...` (the unnamed run of a pattern) is a token, not a host object.
    if obj.is(obj.py().Ellipsis()) {
        return Ok(Value::Builtin("Ellipsis"));
    }
    // Exact `int`s, lists and tuples first: a type pointer comparison each
    // (the dense polynomial functions' coefficient lists), where the
    // expression test below walks the type's bases.
    if let Some(i) = crate::core::exact_integer(obj)? {
        return Ok(Value::Int(i));
    }
    if let Some(v) = super::functions::value(obj) {
        return Ok(v);
    }
    if let Ok(l) = obj.cast_exact::<PyList>() {
        return Ok(Value::List(items(l.as_any(), l.len())?));
    }
    if let Ok(t) = obj.cast_exact::<PyTuple>() {
        return Ok(Value::Tuple(items(t.as_any(), t.len())?));
    }
    // `ZZ`/`QQ` (their registered classes hold nothing else): a native
    // domain value, without a host object to allocate and read back. A
    // type pointer comparison, so ahead of the expression test too.
    if let Some(d) = crate::polys::domains::plain_dom(obj) {
        return Ok(Value::Domain(d));
    }
    if let Ok(e) = obj.cast::<PyExpr>() {
        return Ok(expression_value(e));
    }
    if let Ok(e) = obj.cast_exact::<crate::bindings::expression::Expression>() {
        return Ok(Value::Expr(e.get().node(obj.py()).clone()));
    }
    if let Some(e) = super::polynomial::expression(obj) {
        return Ok(e);
    }
    // DMP classes/instances are neither primitive containers nor Exprs.
    // Keep their runtime type lookups off the per-coefficient hot path.
    if obj.is(obj.py().get_type::<crate::polys::polyclasses::PyDMPBase>()) {
        return Ok(Value::Class("DMP".into()));
    }
    if obj.is(obj.py().get_type::<crate::polys::polyclasses::PyDMP>()) {
        return Ok(Value::Class("DMP_Python".into()));
    }
    if let Ok(polynomial) = obj.cast_exact::<crate::polys::polyclasses::PyDMP>() {
        let polynomial = polynomial.get();
        return Ok(Value::DensePolynomial(std::sync::Arc::new(
            bela_native::dense_polynomial::DensePolynomialValue {
                rep: polynomial.rep.clone(),
                lev: polynomial.lev,
                dom: polynomial.dom.clone(),
                raw_rep: polynomial.raw_rep.clone(),
                source: Some(super::free_groups::raw(obj.clone())),
            },
        )));
    }
    if let Ok(matrix) = obj.cast_exact::<crate::polymatrix::PyPolyMatrix>() {
        return Ok(Value::RuntimeObject(
            match bela_native::ops::risch_values::matrix_value(
                crate::ctx(),
                matrix.get().inner.clone(),
            ) {
                Value::RuntimeObject(record) => record,
                _ => unreachable!(),
            },
        ));
    }
    if let Ok(head) = obj.cast_exact::<super::codecs::head::Head>() {
        return super::codecs::head::Head::value(&head);
    }
    if let Ok(m) = obj.cast_exact::<super::codecs::pattern_match::Match>() {
        return Ok(m.get().0.clone());
    }
    if let Ok(r) = obj.cast_exact::<super::codecs::rule::Rule>() {
        return Ok(r.get().0.clone());
    }
    if let Ok(b) = obj.cast_exact::<super::codecs::bound_variable::BoundVariable>() {
        return Ok(b.get().0.clone());
    }
    if let Ok(held) = obj.cast_exact::<super::codecs::held_math::HeldExpression>() {
        return Ok(held.get().0.clone());
    }
    if let Ok(op) = obj.cast_exact::<super::operator_value::Operator>() {
        return Ok(op.get().0.clone());
    }
    if let Ok(series) = obj.cast_exact::<super::series_expansion::SeriesExpansion>() {
        return Ok(series.get().0.clone());
    }
    if let Ok(set) = obj.cast_exact::<super::codecs::native_set::MathSet>() {
        return Ok(set.get().0.clone());
    }
    if let Ok(de) = obj.cast_exact::<crate::integrals::de::PyDE>() {
        return Ok(bela_native_integrals_support::diffext::value(
            de.get().inner.clone(),
        ));
    }
    if let Ok(relation) = obj.cast_exact::<super::asymptotic_relation::AsymptoticRelation>() {
        return Ok(relation.get().0.clone());
    }
    if obj.is(obj.py().NotImplemented()) {
        return Ok(Value::NotImplemented);
    }
    if obj.is_none() {
        return Ok(Value::None);
    }
    if let Ok(b) = obj.cast_exact::<PyBool>() {
        return Ok(Value::Bool(b.is_true()));
    }
    if let Ok(f) = obj.cast_exact::<pyo3::types::PyFloat>() {
        return Ok(Value::Float(f.value()));
    }
    // A `PythonMPQ` (a `QQ` element): read directly (the element methods
    // take it without asking the host).
    if let Ok(m) = obj.cast_exact::<crate::polys::domains::mpq::Mpq>() {
        return Ok(Value::Elem(Arc::new(bela_native::Element {
            rational_source: m.get().source,
            parent: None,
            dom: bela_polys::domain::Dom::QQ,
            coef: bela_polys::domain::Coef::Rat(m.get().q.clone()),
        })));
    }
    if let Ok(s) = obj.cast::<crate::ntheory::sieve::PySieve>() {
        return Ok(bela_native_ntheory_support::sieve::value(s.get().h.clone()));
    }
    if let Ok(b) = obj.cast::<pyo3::types::PyBytes>() {
        return Ok(Value::Bytes(b.as_bytes().into()));
    }
    if let Ok(r) = obj.cast::<super::random::RandomStream>() {
        return Ok(Value::Random(r.get().stream.clone()));
    }
    if obj.is_instance_of::<pyo3::types::PySlice>() {
        let field = |name: &str| obj.getattr(name).map(super::free_groups::raw);
        return Ok(Value::Slice(Arc::new(bela_native::slice::Slice {
            start: field("start")?,
            stop: field("stop")?,
            step: field("step")?,
            original: Some(super::free_groups::raw(obj.clone())),
        })));
    }
    Ok(Value::Foreign(Arc::new(PyObj(obj.clone().unbind()))))
}

/// The items of an exact list or tuple of length `n`, converted in turn
/// (exact lists and tuples are native containers, so kernels see SymPy's
/// `list`/`tuple` arguments directly). Indexed, into a vector of the right
/// size; a list that shrinks meanwhile ends early.
fn items(seq: &Bound<'_, PyAny>, n: usize) -> PyResult<Vec<Value>> {
    let _level = Level::enter(seq.py())?;
    let mut out = Vec::with_capacity(n);
    if let Ok(l) = seq.cast::<PyList>() {
        for i in 0..n {
            // A strong reference for the whole conversion: converting can
            // run Python code (a lazily built symbol's `_hashable_content`)
            // that empties the list and would free a borrowed item.
            let Ok(x) = l.get_item(i) else {
                break;
            };
            out.push(to_value(&x)?);
        }
    } else {
        let t = seq.cast::<PyTuple>()?;
        for i in 0..n {
            out.push(to_value(&t.get_item(i)?)?);
        }
    }
    Ok(out)
}

/// A host object the printers print natively: an exact `str`, `dict` or
/// `set` as a native value (items in their iteration order, converted in
/// turn); None for any other object. (Arguments keep dicts as host
/// objects: a kernel reads a dict argument through the host's own lookup,
/// cheaper than converting it.)
pub(crate) fn printed_value(obj: &Bound<'_, PyAny>) -> PyResult<Option<Value>> {
    let item = |x: &Bound<'_, PyAny>| -> PyResult<Value> {
        let _level = Level::enter(x.py())?;
        Ok(match printed_value(x)? {
            Some(v) => v,
            None => to_value(x)?,
        })
    };
    if let Ok(s) = obj.cast_exact::<pyo3::types::PyString>() {
        return Ok(Some(Value::str(&s.to_string_lossy())));
    }
    if let Ok(d) = obj.cast_exact::<PyDict>() {
        let mut kv = Vec::with_capacity(d.len());
        for (k, x) in d.iter() {
            kv.push((item(&k)?, item(&x)?));
        }
        return Ok(Some(Value::Dict(kv)));
    }
    if let Ok(s) = obj.cast_exact::<pyo3::types::PySet>() {
        return Ok(Some(Value::Set(
            s.iter().map(|x| item(&x)).collect::<PyResult<_>>()?,
        )));
    }
    Ok(None)
}

/// The Python object of a value (the receiver gives a matrix its class).
/// [`to_py`] for the result of a `cacheit` operation ([`Op::cacheit`]):
/// its new expression objects are held as the constructors hold theirs.
pub(crate) fn to_py_held_published<'py>(
    py: Python<'py>,
    v: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    match v {
        Value::Expr(e) => crate::wrappers::constructed_held(py, e),
        // Filled in place, as `to_py`'s tuples.
        // SAFETY: a new tuple of `len` NULL slots, each set once before it
        // is handed out; on an error it is dropped with the slots set so
        // far (CPython's tuple dealloc skips NULLs).
        Value::Tuple(xs) => unsafe {
            let t = pyo3::ffi::PyTuple_New(xs.len() as pyo3::ffi::Py_ssize_t);
            let t = Bound::from_owned_ptr_or_err(py, t)?;
            for (i, x) in xs.into_iter().enumerate() {
                let item = to_py_held_published(py, x, receiver)?;
                pyo3::ffi::PyTuple_SetItem(t.as_ptr(), i as pyo3::ffi::Py_ssize_t, item.into_ptr());
            }
            Ok(t)
        },
        v => to_py_published(py, v, receiver),
    }
}

/// Publish the same engine result using native rather than dialect expression
/// views. Container children and lazily accessed report/iterator items keep
/// that choice without changing conversions inside Python callbacks.
pub(super) fn to_native_view(py: Python<'_>, v: Value) -> PyResult<Bound<'_, PyAny>> {
    to_native_view_for(py, v, None)
}

/// [`to_native_view`] of a method's result: values that are not expressions
/// publish as for `receiver`.
pub(super) fn to_native_view_for<'py>(
    py: Python<'py>,
    v: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    use crate::bindings::expression::Expression;

    match v {
        // Native value classes (native `Matrix`, `Vector`, `Ray`, ...) show
        // themselves. SymPy matrices keep their class until native and
        // SymPy matrices share one home (T0438).
        Value::Expr(e)
            if crate::wrappers::is_native_carrier(&e) || bela_core::matrix_node::is_matrix(&e) =>
        {
            to_py_published(py, Value::Expr(e), receiver)
        }
        // A set is shown by the native `MathSet` class, as `FiniteSet(...)` and
        // `Reals` are.
        Value::Expr(e) if bela_core::set_node::is_set(&e) && !e.needs_host() => Ok(Py::new(
            py,
            super::codecs::native_set::MathSet(
                bela_native::ops::native_sets::NATIVE_SET.value(Arc::new(e)),
            ),
        )?
        .into_bound(py)
        .into_any()),
        Value::Expr(e) => Expression::wrap(py, e),
        Value::List(items) => Ok(PyList::new(py, native_items(py, items)?)?.into_any()),
        Value::Tuple(items) => Ok(PyTuple::new(py, native_items(py, items)?)?.into_any()),
        Value::FrozenSet(items) => {
            Ok(pyo3::types::PyFrozenSet::new(py, native_items(py, items)?)?.into_any())
        }
        Value::Dict(items) => {
            let result = PyDict::new(py);
            for (key, value) in items {
                result.set_item(to_native_view(py, key)?, to_native_view(py, value)?)?;
            }
            Ok(result.into_any())
        }
        v @ Value::Payload(_) if bela_native::report_transport::class(&v).is_some() => {
            super::reports::wrap(py, v, true)
        }
        Value::RuntimeObject(record)
            if record.class == "types.SimpleNamespace" && record.original.is_none() =>
        {
            let fields = PyDict::new(py);
            for (key, value) in &record.fields {
                fields.set_item(key.as_str(), to_native_view(py, value.clone())?)?;
            }
            py.import("types")?
                .getattr("SimpleNamespace")?
                .call((), Some(&fields))
        }
        Value::Iter(it) => {
            generator(py)?.call1((Bound::new(py, NativeIter { it, native: true })?,))
        }
        v @ (Value::Function(_) | Value::Payload(_))
            if let Some(view) = super::functions::view(py, &v)? =>
        {
            Ok(view)
        }
        other => to_py_published(py, other, receiver),
    }
}

fn native_items(py: Python<'_>, items: Vec<Value>) -> PyResult<Vec<Bound<'_, PyAny>>> {
    items
        .into_iter()
        .map(|item| to_native_view(py, item))
        .collect()
}

pub(crate) fn to_py<'py>(
    py: Python<'py>,
    v: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    // This also covers values crossing into a Python callback, not just
    // top-level operation results. Constructor selection is shared policy.
    let v = if bela_native::ops::slim_po3_boundary::needed(&v) {
        super::with_ctx(py, |c| {
            bela_native::ops::slim_po3_boundary::source_result(c, v)
        })?
    } else {
        v
    };
    to_py_published(py, v, receiver)
}

/// Encode a graph already checked/published by the shared PO3 boundary.
/// Only Tuple/List/Dict descendants inherit that proof: opaque owners and
/// newly produced callback values must still enter through ordinary to_py.
#[inline]
pub(crate) fn to_py_published<'py>(
    py: Python<'py>,
    v: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    // These singleton leaves need no owner dispatch or large Value transfer
    // into the complex codec. Keep their mechanical encoding at the caller.
    match v {
        Value::None => Ok(py.None().into_bound(py)),
        Value::NotImplemented => Ok(py.NotImplemented().into_bound(py)),
        Value::Bool(b) => Ok(PyBool::new(py, b).to_owned().into_any()),
        v @ (Value::Tuple(_) | Value::List(_) | Value::Dict(_)) => {
            bela_core::recursion::with_stack(|| to_py_complex(py, v, receiver))
        }
        v => to_py_complex(py, v, receiver),
    }
}

fn to_py_complex<'py>(
    py: Python<'py>,
    v: Value,
    receiver: Option<&Bound<'py, PyAny>>,
) -> PyResult<Bound<'py, PyAny>> {
    Ok(match v {
        Value::None | Value::NotImplemented | Value::Bool(_) => unreachable!("singleton codec"),
        Value::Int(i) => crate::integer_to_py(py, &i)?,
        // `-inf` is SymPy's `ninf` (one object: `dup_degree([]) is ninf`).
        Value::Float(x) if x == f64::NEG_INFINITY => crate::polys::conv::ninf(py).clone(),
        Value::Float(x) => x.into_pyobject(py)?.into_any(),
        Value::Str(s) => s.as_ref().into_pyobject(py)?.into_any(),
        Value::Bytes(b) => pyo3::types::PyBytes::new(py, &b).into_any(),
        Value::Random(stream) => {
            let identity = std::sync::Arc::as_ptr(&stream) as usize;
            super::handles::wrap(py, 180, identity, || {
                Ok(Py::new(py, super::random::RandomStream { stream })?
                    .into_bound(py)
                    .into_any())
            })?
        }
        Value::Shared(o) => {
            if let Some(kind) =
                bela_native::ops::slim_co1_kind::decode(&o).map_err(|e| super::error(py, e))?
            {
                super::runtime_objects::kind(py, &kind)?
            } else if let Some(logic) = bela_native::ops::slim_co2_facts::exported_logic(&o)
                .map_err(|e| super::error(py, e))?
            {
                let value = super::with_ctx(py, |c| {
                    bela_native::ops::slim_co2_facts::from_logic(c, &logic)
                })?;
                super::value_to_py(py, value, None)?
            } else if let Some(rules) = bela_native::ops::slim_co2_facts::exported_rules(&o)
                .map_err(|e| super::error(py, e))?
            {
                crate::core::facts::compiled_rules_view(py, &rules)?
            } else if let Some(values) = bela_native::ops::slim_co2_containers::exported_tuple(&o)
                .map_err(|e| super::error(py, e))?
            {
                let value = super::with_ctx(py, |c| {
                    bela_native::ops::slim_co2_containers::runtime_tuple(c, values)
                })?;
                super::value_to_py(py, value, None)?
            } else if let Some(iterator) =
                bela_native::ops::slim_co2_traversal::exported_iterator(&o)
                    .map_err(|e| super::error(py, e))?
            {
                super::value_to_py(py, iterator, None)?
            } else {
                super::shared::object(py, o)?
            }
        }
        v @ Value::Payload(_) if bela_native::report_transport::class(&v).is_some() => {
            super::reports::wrap(py, v, false)?
        }
        v @ Value::Payload(_) if let Some(view) = super::functions::view(py, &v)? => view,
        Value::RuntimeObject(o) => super::runtime_objects::object(py, &o)?,
        Value::Slice(s) => {
            if let Some(original) = &s.original {
                to_py(py, original.clone(), receiver)?
            } else {
                py.import("builtins")?
                    .getattr(pyo3::intern!(py, "slice"))?
                    .call1((
                        to_py(py, s.start.clone(), receiver)?,
                        to_py(py, s.stop.clone(), receiver)?,
                        to_py(py, s.step.clone(), receiver)?,
                    ))?
            }
        }
        Value::Expr(e) => Out(e).into_pyobject(py)?,
        Value::List(xs) => {
            // Filled in place, as a tuple below.
            // SAFETY: a new list of `len` NULL slots, each set once before
            // it is handed out; on an error it is dropped with the slots set
            // so far (CPython's list dealloc skips NULLs).
            unsafe {
                let l = pyo3::ffi::PyList_New(xs.len() as pyo3::ffi::Py_ssize_t);
                let l = Bound::from_owned_ptr_or_err(py, l)?;
                for (i, x) in xs.into_iter().enumerate() {
                    let item = to_py_published(py, x, receiver)?;
                    pyo3::ffi::PyList_SetItem(
                        l.as_ptr(),
                        i as pyo3::ffi::Py_ssize_t,
                        item.into_ptr(),
                    );
                }
                l
            }
        }
        Value::Tuple(xs) => {
            // Filled in place (no intermediate vector of objects).
            // SAFETY: a new tuple of `len` NULL slots, each set once before
            // it is handed out; on an error it is dropped with the slots set
            // so far (CPython's tuple dealloc skips NULLs).
            unsafe {
                let t = pyo3::ffi::PyTuple_New(xs.len() as pyo3::ffi::Py_ssize_t);
                let t = Bound::from_owned_ptr_or_err(py, t)?;
                for (i, x) in xs.into_iter().enumerate() {
                    let item = to_py_published(py, x, receiver)?;
                    pyo3::ffi::PyTuple_SetItem(
                        t.as_ptr(),
                        i as pyo3::ffi::Py_ssize_t,
                        item.into_ptr(),
                    );
                }
                t
            }
        }
        Value::Dict(kv) => {
            let d = PyDict::new(py);
            for (k, x) in kv {
                d.set_item(
                    to_py_published(py, k, receiver)?,
                    to_py_published(py, x, receiver)?,
                )?;
            }
            d.into_any()
        }
        Value::Set(xs) => {
            let set = pyo3::types::PySet::empty(py)?;
            for x in xs {
                set.add(to_py(py, x, receiver)?)?;
            }
            set.into_any()
        }
        // Built by adding the items in the kernel's order, as SymPy's
        // `frozenset(args)` adds them.
        Value::FrozenSet(xs) => {
            let items = xs
                .into_iter()
                .map(|x| to_py(py, x, receiver))
                .collect::<PyResult<Vec<_>>>()?;
            pyo3::types::PyFrozenSet::new(py, items)?.into_any()
        }
        // A native class by name: SymPy's class of that name.
        Value::Class(n) => class_named(py, &n)?,
        Value::ClassIdentity(class) => {
            let original = class.original().ok_or_else(|| {
                pyo3::exceptions::PyNotImplementedError::new_err(
                    "native class identity has no Python runtime binding",
                )
            })?;
            to_py(py, original.clone(), receiver)?
        }
        Value::Function(f) => crate::wrappers::function_class(py, &f)?,
        // A domain: SymPy's domain object of its kind.
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let d = bela_native_polys::models::transport::DOMAIN
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            crate::polys::domains::wrap_dom(py, d)?
        }
        // A domain element: the domain's element type.
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::ELEM
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = bela_native_polys::models::transport::ELEM
                .into_arc(Value::Payload(__n16_payload_0))
                .expect("checked descriptor");
            if let (bela_polys::domain::Dom::QQ, bela_polys::domain::Coef::Rat(q)) =
                (&e.dom, &e.coef)
            {
                Bound::new(
                    py,
                    crate::polys::domains::mpq::Mpq::from_source(q.clone(), e.rational_source),
                )?
                .into_any()
            } else {
                crate::polys::domains::convert::to_py(py, &e.coef, &e.dom)?
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (_, false))) =>
        {
            let (r, false) = bela_native_polys::models::transport::RING
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            crate::polys::rings::ring_obj(py, &r)?.into_any()
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::RING
                .borrow(&__n16_payload_0)
                .is_some_and(|__n16_data| matches!(__n16_data, (_, true))) =>
        {
            let (r, true) = bela_native_polys::models::transport::RING
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor")
            else {
                unreachable!("checked owner pattern")
            };
            crate::polys::fields::field_obj(py, &r)?.into_any()
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DOMAIN_MATRIX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = bela_native_polys::models::transport::DOMAIN_MATRIX
                .into_arc(Value::Payload(__n16_payload_0))
                .expect("checked descriptor");
            crate::polys::matrices::rep::dm_obj(py, &m, None)?
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::MATRIX_REP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = bela_native_polys::models::transport::MATRIX_REP
                .into_arc(Value::Payload(__n16_payload_0))
                .expect("checked descriptor");
            crate::polys::matrices::rep::rep_obj(py, &m, None)?
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::GROEBNER
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let g = bela_native_polys::models::transport::GROEBNER
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            crate::polys::groebner::groebner_to_py(py, g)?
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::AGCA_MODULE
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let m = bela_native_polys::models::transport::AGCA_MODULE
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                if receiver.is_none_or(|r| r.cast::<crate::polys::agca::homs::PyHom>().is_ok()) {
                    crate::polys::agca::modules::wrap_cached_module(py, m)?
                } else {
                    crate::polys::agca::modules::wrap_module(py, m)?
                }
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::AGCA_ELEMENT
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let e = bela_native_polys::models::transport::AGCA_ELEMENT
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                let parent = to_py(py, e.source.clone(), None)?;
                crate::polys::agca::modules::wrap_elem_kind(
                    &parent,
                    &e.module,
                    e.data.clone(),
                    e.kind,
                )?
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::PUISEUX_RING
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let r = bela_native_polys::models::transport::PUISEUX_RING
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                let identity = std::sync::Arc::as_ptr(&r) as usize;
                super::handles::wrap(py, 81, identity, || {
                    let poly_ring = crate::polys::rings::ring_obj(py, &r)?;
                    Ok(Bound::new(
                        py,
                        crate::polys::puiseux::PyPuiseuxRing {
                            ring: r,
                            poly_ring: poly_ring.unbind(),
                        },
                    )?
                    .into_any())
                })?
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::PUISEUX
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = bela_native_polys::models::transport::PUISEUX
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                let ring = match &p.source {
                    Some(source) => to_py(py, source.clone(), None)?
                        .cast_into::<crate::polys::puiseux::PyPuiseuxRing>()?,
                    None => {
                        let poly_ring = crate::polys::rings::ring_obj(py, &p.p.ring)?;
                        Bound::new(
                            py,
                            crate::polys::puiseux::PyPuiseuxRing {
                                ring: p.p.ring.clone(),
                                poly_ring: poly_ring.unbind(),
                            },
                        )?
                    }
                };
                Bound::new(
                    py,
                    crate::polys::puiseux::PyPuiseuxPoly {
                        p: p.p.clone(),
                        ring: ring.unbind(),
                    },
                )?
                .into_any()
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::ANP
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let a = bela_native_polys::models::transport::ANP
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            Bound::new(py, crate::polys::polyclasses::anp::PyANP { inner: a })?.into_any()
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::DENSE_POLYNOMIAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let polynomial = bela_native_polys::models::transport::DENSE_POLYNOMIAL
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                if let Some(source) = &polynomial.source {
                    to_py(py, source.clone(), None)?
                } else {
                    let mut storage = crate::polys::polyclasses::PyDMP::new(
                        polynomial.rep.clone(),
                        polynomial.lev,
                        polynomial.dom.clone(),
                    );
                    storage.raw_rep = polynomial.raw_rep.clone();
                    Bound::new(py, storage)?.into_any()
                }
            }
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::AGCA_IDEAL
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let i = bela_native_polys::models::transport::AGCA_IDEAL
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            crate::polys::agca::ideals::PyIdeal::from_data(py, i)?
        }
        Value::Payload(__n16_payload_0)
            if bela_native_polys::models::transport::POLY
                .borrow(&__n16_payload_0)
                .is_some() =>
        {
            let p = bela_native_polys::models::transport::POLY
                .into_arc(Value::Payload(__n16_payload_0))
                .map(std::sync::Arc::unwrap_or_clone)
                .expect("checked descriptor");
            {
                let bela_native::PolyValue { poly, pure } = Arc::unwrap_or_clone(p);
                crate::wrappers::_poly_basic(py, Bound::new(py, crate::pp(poly))?, pure)?
            }
        }
        Value::Payload(p) => super::codecs::encode(py, Value::Payload(p), receiver)?,

        Value::Builtin(n) => match n {
            "Ellipsis" => py.Ellipsis().into_bound(py),
            "ZZ" => py.import("sympy_bela.sympy")?.getattr("ZZ")?,
            "_lambda" => crate::Out(
                bela_native::ops::polys::eigen::default_lambda(crate::ctx()).map_err(crate::err)?,
            )
            .into_bound_py_any(py)?,
            "t" => crate::Out(
                crate::ctx()
                    .symbol_with("t", &[(bela_core::assume::Fact::Integer, true)])
                    .map_err(crate::err)?,
            )
            .into_bound_py_any(py)?,
            "137.035999037000" => crate::core::classes::float(py)?.call1(("137.035999037",))?,
            "_iszero" => py
                .import("sympy_bela.matrices.utilities")?
                .getattr("_iszero")?,
            "count_ops" => py
                .import("sympy_bela.core.function")?
                .getattr("count_ops")?,
            "fu_measure" => py
                .import("sympy_bela.simplify.fu")?
                .getattr("_default_measure")?,
            "Reals" => py
                .import("sympy_bela.core")?
                .getattr("S")?
                .getattr("Reals")?,
            "oo" => py
                .import("sympy_bela.core")?
                .getattr("S")?
                .getattr("Infinity")?,
            "zoo" => crate::core::classes::s(py, "ComplexInfinity")?,
            // `S.Half` (`Heaviside.eval`'s `H0`).
            "1/2" => py
                .import("sympy_bela.core")?
                .getattr("S")?
                .getattr("Half")?,
            "abs" => crate::core::classes::py_abs(py)?,
            "Complexes" => py
                .import("sympy_bela.core")?
                .getattr("S")?
                .getattr("Complexes")?,
            "global_assumptions" => py
                .import("sympy_bela.assumptions.assume")?
                .getattr("global_assumptions")?,
            "lex" => py.import("sympy_bela.polys.orderings")?.getattr("lex")?,
            "Symbol" => crate::core::classes::symbol(py)?,
            // `symbols('x')` (`rational_interpolate`'s `X`).
            "x" => crate::core::classes::symbol(py)?.call1(("x",))?,
            "n" => crate::core::classes::symbol(py)?.call1(("n",))?,
            "a" => crate::wrappers::function_class(
                py,
                &bela_core::raw::FunctionRef::Head(
                    bela_core::function::FunctionHead::undefined("a", &[]).map_err(crate::err)?,
                ),
            )?,
            "_simplify" => py
                .import("sympy_bela.matrices.utilities")?
                .getattr("_simplify")?,
            "cancel" => py
                .import("sympy_bela._sympy_bela.polys.polytools")?
                .getattr("cancel")?,
            // Genuine runtime builtins: classes/factories and native callable
            // defaults (for example a parent's captured leading-exponent key).
            name @ ("int" | "tuple" | "list" | "dict" | "set" | "frozenset" | "float" | "str"
            | "bool" | "object" | "max" | "isinstance") => py.import("builtins")?.getattr(name)?,
            "MPQ(3,4)" => py
                .import("sympy_bela.polys.domains")?
                .getattr("QQ")?
                .call1((3, 4))?,
            // A decimal `Float` default (`maximal_fiber_velocity=Float('10.0')`).
            other if other.starts_with("Float('") && other.ends_with("')") => {
                crate::core::classes::float(py)?.call1((&other[7..other.len() - 2],))?
            }
            other => {
                if let Some(expression) = bela_native::expression_default(crate::ctx(), other) {
                    crate::Out(expression.map_err(crate::err)?).into_bound_py_any(py)?
                } else {
                    return Err(pyo3::exceptions::PyRuntimeError::new_err(format!(
                        "no Python object for the native default {other}"
                    )));
                }
            }
        },
        // A Python generator over the native sequence, as SymPy's
        // generator functions return (`type(v).__name__ == "generator"`,
        // `close()`).
        // A runtime's own iterator is itself; a native list iterator is
        // the runtime's `list_iterator` over the exported list at its index
        // (contract A3.4).
        Value::Iter(it) => match bela_native::object::generator::kind(&it) {
            bela_native::object::generator::Kind::Runtime(object) => {
                return to_py(py, object, None);
            }
            bela_native::object::generator::Kind::List {
                list: Some(list),
                index,
            } => {
                let list = to_py(py, Value::Shared(list.object()), None)?;
                let iterator = list.try_iter()?.into_any();
                iterator.call_method1("__setstate__", (index,))?;
                iterator
            }
            _ => generator(py)?.call1((Bound::new(py, NativeIter { it, native: false })?,))?,
        },

        Value::Foreign(f) => match f.downcast_ref::<PyObj>() {
            Some(o) => o.0.bind(py).clone(),
            None => {
                return Err(pyo3::exceptions::PyRuntimeError::new_err(
                    "a foreign value of another host",
                ));
            }
        },
    })
}

/// A retained native value's runtime edges, without cloning its owner graph.
pub(crate) fn visit_value(
    value: &Value,
    visit: pyo3::PyVisit<'_>,
) -> Result<(), pyo3::PyTraverseError> {
    bela_native::object::generator::value_edges(value, &mut |object| {
        if let Some(object) = object.downcast_ref::<Py<PyAny>>() {
            return visit.call(object);
        }
        if let Some(object) = object.downcast_ref::<PyObj>() {
            return visit.call(&object.0);
        }
        Ok(())
    })
}

/// A lazy native sequence (`Value::Iter`) under Python's iterator protocol.
#[pyclass(name = "LseriesIter", module = "sympy_bela._sympy_bela", frozen)]
pub(crate) struct NativeIter {
    native: bool,
    it: Arc<std::sync::Mutex<bela_native::NativeIter>>,
}

#[pymethods]
impl NativeIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    /// The runtime objects a native generator's frame alone owns (its
    /// captured receiver), so an owner-to-generator cycle is collected
    /// (contract A3.4).
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        bela_native::object::generator::gc_edges(&self.it, &mut |object| {
            if let Some(object) = object.downcast_ref::<Py<PyAny>>() {
                return visit.call(object);
            }
            if let Some(object) = object.downcast_ref::<PyObj>() {
                return visit.call(&object.0);
            }
            Ok(())
        })
    }

    fn __clear__(&self) {
        bela_native::object::generator::gc_clear(&self.it);
    }

    fn __next__(&self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let next = {
            let mut it = self
                .it
                .lock()
                .map_err(|_| pyo3::exceptions::PyRuntimeError::new_err("iterator poisoned"))?;
            let host = super::host::PyHost::new(py);
            // Catch inside the lock and retire an interrupted generator.
            // Its mutated frame cannot be resumed, and its Python objects
            // must be released only after the lock has been dropped.
            match crate::panics::dispatch(|| Ok(bela_native::with_iter_host(&host, &mut *it))) {
                Ok(next) => next,
                Err(panic) => {
                    let interrupted = std::mem::replace(&mut *it, Box::new(|| Ok(None)));
                    drop(it);
                    drop(interrupted);
                    return Err(panic);
                }
            }
        };
        crate::take_callback_error()?;
        match next.map_err(|e| super::error(py, e))? {
            Some(v) if self.native => Ok(Some(to_native_view(py, v)?.unbind())),
            Some(v) => Ok(Some(to_py(py, v, None)?.unbind())),
            None => Ok(None),
        }
    }
}

/// `def g(it): yield from it`: wraps a native sequence in a generator.
fn generator(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static GEN: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    GEN.get_or_try_init(py, || {
        PyModule::from_code(
            py,
            c"def generator(it):\n    yield from it\n",
            c"<bela native generator>",
            c"sympy_bela._native_generator",
        )?
        .getattr("generator")
        .map(Bound::unbind)
    })
    .map(|g| g.bind(py))
}

/// SymPy's class named `name`: a registered node class, a base class of
/// the core, else the `bela` namespace's.
fn class_named<'py>(py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
    crate::await_deferred(py)?;
    if let Some(class) = super::classes::get(py, name)? {
        return Ok(class);
    }
    // The class may be one the deferred part of `import sympy_bela` registers.
    if crate::load_deferred(py)? {
        return class_named(py, name);
    }
    // Fully qualified runtime classes are mechanical type references, not
    // symbolic function names (e.g. a set subclass retains its identity).
    if let Some(name) = name.strip_prefix("builtins.") {
        return py.import("builtins")?.getattr(name);
    }
    if let Some(path) = name.strip_prefix("sympy.") {
        if let Some((module, class)) = path.rsplit_once('.') {
            return py
                .import(format!("sympy_bela.{module}").as_str())?
                .getattr(class);
        }
    }
    if let Some(c) = crate::wrappers::registered_class(py, name) {
        return Ok(c.into_any());
    }
    static WILD: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    match name {
        "DMP" => Ok(py
            .get_type::<crate::polys::polyclasses::PyDMPBase>()
            .into_any()),
        "ANP" => Ok(py
            .get_type::<crate::polys::polyclasses::anp::PyANP>()
            .into_any()),
        "DMP_Python" => Ok(py.get_type::<crate::polys::polyclasses::PyDMP>().into_any()),
        "Basic" => crate::core::classes::basic(py),
        "Expr" => crate::core::classes::expr(py),
        // Not a top-level name (`sympy.logic.boolalg.Boolean`).
        "Boolean" => crate::core::classes::boolean(py),
        "BooleanFunction" => py
            .import("sympy_bela.core._boolalg")?
            .getattr("BooleanFunction"),
        "WildFunction" => WILD
            .get_or_try_init(py, || {
                Ok::<_, PyErr>(
                    py.import("sympy_bela.core.function")?
                        .getattr("WildFunction")?
                        .unbind(),
                )
            })
            .map(|c| c.bind(py).clone()),
        // Python's own types, which the kernels name for instance checks.
        "int" | "float" | "bool" | "str" | "list" | "tuple" | "dict" | "object" => {
            py.import("builtins")?.getattr(name)
        }
        _ => py.import("sympy_bela.sympy")?.getattr(name),
    }
}
