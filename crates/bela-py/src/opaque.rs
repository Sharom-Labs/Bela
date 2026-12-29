//! Bindings for user-defined subclasses of `Basic` and `Expr`
//! (`bela_core::opaque`).
//!
//! A Python class registers an [`OpaqueClass`] the first time it is
//! instantiated (`sympy_bela._sympy_bela.core.basic._opaque_register`). Its
//! [`OpaqueDef`] calls back into Python through one dispatcher,
//! `core::basic::opaque_hook`, which calls the class's `_eval_*` methods
//! and printer hooks; it returns None for "no answer". The core only calls
//! the hooks the class defines.

use std::cell::RefCell;
use std::sync::atomic::Ordering::Relaxed;

use bela_core::assume::Fact;
use bela_core::opaque::{ClassSpec, NumOp, OpaqueClass, OpaqueDef, OpaqueKind, RichCmp, hooks};
use bela_core::{Context, Expr, Node};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyTuple, PyType};

use super::{
    Out, PyExpr, ctx, err, exprs, given_assumptions, new_instance, node_state, require, stash,
};

thread_local! {
    /// The hooks running on this thread, as (node, hook kind): a hook that
    /// re-enters itself for the same node (a `super()` call reaching the
    /// native method) gets SymPy's default instead of recursing forever.
    static RUNNING: RefCell<Vec<(usize, &'static str)>> = const { RefCell::new(Vec::new()) };
}

/// A member of a set, with the element it was asked about.
type SetMember = (usize, &'static str, Option<usize>);

thread_local! {
    /// The members of Python-defined sets running on this thread.
    static SET_MEMBERS: RefCell<Vec<SetMember>> = const { RefCell::new(Vec::new()) };
}

/// An `OpaqueDef` implemented by a Python class.
struct PyOpaqueDef {
    cls: Py<PyType>,
    matrix_class: Option<bela_matrices::MatClass>,
    assoc_is_mul: Option<bool>,
    set_kind: Option<bela_core::Compound>,
    limits_kind: Option<bela_core::Compound>,
    lattice_kind: Option<bela_core::Compound>,
    /// Whether instances have a `__dict__`: then attributes set on the
    /// Python object of a node (in `__new__`, say) stay with the node, as
    /// they would with a SymPy object that a sum holds on to (see
    /// `node_state`).
    keep_instances: bool,
    /// The class's `_op_priority`.
    op_priority: f64,
    /// The `is_number` and `is_comparable` bools the user class sets.
    is_number: Option<bool>,
    is_comparable: Option<bool>,
    /// Whether the class derives from `Number`.
    number: bool,
}

impl PyOpaqueDef {
    /// SymPy's abstract `Number.<name>` (`__neg__`, `_as_mpf_val`), which
    /// raises `NotImplementedError`, for a `Number` subclass that leaves
    /// `name` to bela's own method: that method would ask the engine,
    /// which asks the class again.
    fn abstract_number_method(&self, py: Python<'_>, name: &str, message: String) -> PyResult<()> {
        if !self.number {
            return Ok(());
        }
        let own = self.cls.bind(py).getattr(name)?;
        let native = |base: Bound<'_, PyAny>| base.getattr(name).is_ok_and(|m| m.is(&own));
        if native(py.get_type::<PyExpr>().into_any()) || native(crate::core::classes::number(py)?) {
            return Err(pyo3::exceptions::PyNotImplementedError::new_err(message));
        }
        Ok(())
    }
}

thread_local! {
    /// How deeply a `Number` subclass's arithmetic is nested on this
    /// thread: a class whose operators reach the native ones for numbers
    /// (`Number.__add__(self, 2)`) recurses through `Add.flatten` without
    /// end, which SymPy reports as a `RecursionError`. (Python's own limit
    /// would come only after the native stack ran out.)
    static NUMBER_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Run a `Number` subclass's arithmetic `f`, as a `RecursionError` once
/// nested too deeply (see `NUMBER_DEPTH`).
fn number_arith<T>(f: impl FnOnce() -> bela_core::Result<T>) -> bela_core::Result<T> {
    const LIMIT: u32 = 48;
    let depth = NUMBER_DEPTH.get();
    if depth >= LIMIT {
        return Err(bela_core::Error::Recursion(
            "maximum recursion depth exceeded".into(),
        ));
    }
    NUMBER_DEPTH.set(depth + 1);
    let _level = bela_core::unwind::OnDrop(|| NUMBER_DEPTH.set(depth));
    f()
}

/// A Python error from a `Number` subclass's method, for the engine.
fn number_error(e: PyErr) -> bela_core::Error {
    crate::host_attach(|py| {
        if e.is_instance_of::<pyo3::exceptions::PyTypeError>(py) {
            bela_core::Error::Type(e.value(py).to_string())
        } else {
            crate::foreign_errors::foreign(e)
        }
    })
}

impl PyOpaqueDef {
    /// The hook `kind` of the class, called on `e` with `args`,
    /// converting the result with `f`.
    fn call<T>(
        &self,
        e: &Expr,
        kind: &'static str,
        args: impl FnOnce(Python<'_>) -> PyResult<Vec<Py<PyAny>>>,
        f: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>,
    ) -> Option<T> {
        let key = (e.id(), kind);
        if RUNNING.with_borrow(|r| r.contains(&key)) {
            return None;
        }
        RUNNING.with_borrow_mut(|r| r.push(key));
        let running =
            bela_core::unwind::OnDrop(|| RUNNING.with_borrow_mut(|r| r.retain(|k| *k != key)));
        let r = crate::host_attach(|py| -> PyResult<Option<T>> {
            let obj = Out(e.clone()).into_pyobject(py)?;
            let args = args(py)?;
            let r = crate::core::basic::opaque_hook(py, kind, &obj, &args)?;
            if r.is_none() {
                return Ok(None);
            }
            f(&r).map(Some)
        });
        drop(running);
        match r {
            Ok(v) => v,
            Err(e) => {
                stash(e);
                None
            }
        }
    }

    /// Mirror a slot shadowing an inherited descriptor with a class bool/None.
    fn bind_assoc_slot(&self, obj: &Bound<'_, PyAny>, e: &Expr) -> PyResult<()> {
        if self.assoc_is_mul.is_some()
            && let Some(slot) = e.assoc_commutative()
        {
            let attr = self.cls.bind(obj.py()).getattr("is_commutative")?;
            if attr.is_none() || attr.is_instance_of::<PyBool>() {
                obj.setattr("is_commutative", slot)?;
            }
        }
        Ok(())
    }

    /// A new Python object for `e` (`Out` reuses the live one, if any):
    /// sharing the node's attribute dict, or, `fresh` (a construction),
    /// with attributes of its own, made the node's.
    pub(crate) fn instance<'py>(
        &self,
        py: Python<'py>,
        e: &Expr,
        fresh: bool,
    ) -> PyResult<Bound<'py, PyAny>> {
        if !fresh {
            let name: String = self.cls.bind(py).getattr("__name__")?.extract()?;
            if bela_native::object::class::has_basic_slots(&name) {
                let args = pyo3::types::PyTuple::new(
                    py,
                    bela_core::order::sympy_args_iter(e).cloned().map(Out),
                )?;
                return self.cls.bind(py).call(args, None);
            }
        }
        let obj = new_instance(py, self.cls.bind(py), e.clone())?;
        if !self.keep_instances {
            self.bind_assoc_slot(&obj, e)?;
            node_state::attach(&obj, e);
            return Ok(obj);
        }
        match node_state::get(py, e).filter(|_| !fresh) {
            // The generic setter, never a subclass's `__setattr__`: the
            // rewrap is not an assignment in the source (G9).
            Some(d) => node_state::generic_set_dict(&obj, d.bind(py))?,
            None => node_state::keep(e, node_state::own_dict(&obj)?.unbind()),
        }
        self.bind_assoc_slot(&obj, e)?;
        if matches!(e.node(), Node::Symbol(_)) {
            // Its expressions keep its objects (see `keep_args`).
            super::wrappers::several_objects();
        }
        node_state::attach(&obj, e);
        Ok(obj)
    }
}

fn expr_of(r: &Bound<'_, PyAny>) -> PyResult<Expr> {
    require(r)
}

fn obj(py: Python<'_>, e: &Expr) -> PyResult<Py<PyAny>> {
    Ok(Out(e.clone()).into_pyobject(py)?.unbind())
}

impl OpaqueDef for PyOpaqueDef {
    fn is_pure(&self) -> bool {
        crate::host_attach(|py| crate::attr::pure_marked(self.cls.bind(py)))
    }

    fn needs_host(&self) -> bool {
        true
    }

    fn assoc_is_mul(&self) -> Option<bool> {
        self.assoc_is_mul
    }

    fn matrix_class(&self) -> Option<bela_core::ext::ExtHead> {
        self.matrix_class.map(bela_matrices::MatClass::ext_head)
    }

    fn set_kind(&self) -> Option<bela_core::Compound> {
        self.set_kind
    }

    fn set_member(
        &self,
        e: &Expr,
        names: &[&'static str],
        args: &[Expr],
    ) -> Option<bela_core::Result<Option<Expr>>> {
        self.set_kind?;
        let result = crate::host_attach(|py| -> PyResult<Option<Option<Expr>>> {
            let cls = self.cls.bind(py);
            let base = py.import("sympy_bela.sets")?.getattr("Set")?;
            for &name in names {
                let Some(own) = cls.getattr_opt(name)? else {
                    continue;
                };
                if base
                    .getattr_opt(name)?
                    .is_some_and(|inherited| own.is(&inherited))
                {
                    continue;
                }
                // A `super()` call for the same element.
                let key = (e.id(), name, args.first().map(Expr::id));
                if SET_MEMBERS.with_borrow(|running| running.contains(&key)) {
                    continue;
                }
                SET_MEMBERS.with_borrow_mut(|running| running.push(key));
                let _running = bela_core::unwind::OnDrop(|| {
                    SET_MEMBERS.with_borrow_mut(|running| {
                        running.pop();
                    });
                });
                let member = Out(e.clone()).into_pyobject(py)?.getattr(name)?;
                let value = if member.is_callable() {
                    let args = args.iter().cloned().map(Out);
                    member.call1(pyo3::types::PyTuple::new(py, args)?)?
                } else {
                    member
                };
                let value = if name == "__iter__" {
                    pyo3::types::PyTuple::new(py, value.try_iter()?.collect::<PyResult<Vec<_>>>()?)?
                        .into_any()
                } else {
                    value
                };
                return Ok(Some(if value.is_none() {
                    None
                } else {
                    Some(crate::core::sympify::sympify_expr(&value)?)
                }));
            }
            Ok(None)
        });
        match result {
            Ok(value) => value.map(Ok),
            Err(error) => Some(Err(crate::host_attach(|py| {
                if error.is_instance_of::<pyo3::exceptions::PyNotImplementedError>(py) {
                    bela_core::Error::NotImplemented(error.value(py).to_string())
                } else {
                    crate::foreign_errors::foreign(error)
                }
            }))),
        }
    }

    fn limits_kind(&self) -> Option<bela_core::Compound> {
        self.limits_kind
    }

    fn lattice_kind(&self) -> Option<bela_core::Compound> {
        self.lattice_kind
    }

    fn type_repr(&self) -> Option<String> {
        crate::host_attach(|py| {
            self.cls
                .bind(py)
                .repr()
                .ok()
                .map(|value| value.to_string_lossy().into_owned())
        })
    }

    fn op_priority(&self) -> f64 {
        self.op_priority
    }

    fn class_is_number(&self) -> Option<bool> {
        self.is_number
    }

    fn class_is_comparable(&self) -> Option<bool> {
        self.is_comparable
    }

    fn number_op(&self, lhs: &Expr, rhs: &Expr, op: NumOp) -> Option<bela_core::Result<Expr>> {
        Some(number_arith(|| {
            crate::host_attach(|py| -> PyResult<Expr> {
                let x = Out(lhs.clone()).into_pyobject(py)?;
                let y = Out(rhs.clone()).into_pyobject(py)?;
                require(&match op {
                    NumOp::Add => x.add(&y)?,
                    NumOp::Mul => x.mul(&y)?,
                })
            })
            .map_err(number_error)
        }))
    }

    fn reflected_op(
        &self,
        this: &Expr,
        other: &Expr,
        op: NumOp,
    ) -> Option<bela_core::Result<Expr>> {
        Some(number_arith(|| {
            crate::host_attach(|py| -> PyResult<Expr> {
                let x = Out(this.clone()).into_pyobject(py)?;
                let y = Out(other.clone()).into_pyobject(py)?;
                let (method, symbol) = match op {
                    NumOp::Add => (pyo3::intern!(py, "__radd__"), "+"),
                    NumOp::Mul => (pyo3::intern!(py, "__rmul__"), "*"),
                };
                let r = x.call_method1(method, (&y,))?;
                if r.is(py.NotImplemented()) {
                    return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                        "unsupported operand type(s) for {symbol}: '{}' and '{}'",
                        y.get_type().name()?,
                        x.get_type().name()?
                    )));
                }
                require(&r)
            })
            .map_err(number_error)
        }))
    }

    fn as_mpf_val(
        &self,
        e: &Expr,
        prec: i64,
    ) -> Option<bela_core::Result<bela_core::bela_mp::Mpf>> {
        Some(number_arith(|| {
            crate::host_attach(|py| -> PyResult<bela_core::bela_mp::Mpf> {
                let obj = Out(e.clone()).into_pyobject(py)?;
                self.abstract_number_method(
                    py,
                    "_as_mpf_val",
                    format!("{} needs ._as_mpf_val() method", self.cls.bind(py).name()?),
                )?;
                let t: crate::MpfTuple = obj
                    .call_method1(pyo3::intern!(py, "_as_mpf_val"), (prec,))?
                    .extract()?;
                Ok(crate::mpf_of(&t))
            })
            .map_err(crate::foreign_errors::foreign)
        }))
    }

    fn rational_value(&self, e: &Expr) -> Option<bela_core::Number> {
        crate::host_attach(|py| {
            let obj = Out(e.clone()).into_pyobject(py).ok()?;
            let v = crate::number_subclass_value(e, &obj).ok()??;
            v.as_number().cloned()
        })
    }

    fn negate(&self, e: &Expr) -> Option<bela_core::Result<Expr>> {
        Some(number_arith(|| {
            crate::host_attach(|py| -> PyResult<Expr> {
                self.abstract_number_method(py, "__neg__", String::new())?;
                let value = Out(e.clone()).into_pyobject(py)?;
                require(&value.neg()?)
            })
            .map_err(crate::foreign_errors::foreign)
        }))
    }

    fn rich_compare(
        &self,
        x: &Expr,
        y: &Expr,
        op: RichCmp,
    ) -> Option<bela_core::Result<Option<bool>>> {
        use pyo3::basic::CompareOp;
        let op = match op {
            RichCmp::Lt => CompareOp::Lt,
            RichCmp::Le => CompareOp::Le,
            RichCmp::Gt => CompareOp::Gt,
            RichCmp::Ge => CompareOp::Ge,
        };
        Some(
            crate::host_attach(|py| -> PyResult<Option<bool>> {
                let x = Out(x.clone()).into_pyobject(py)?;
                let y = Out(y.clone()).into_pyobject(py)?;
                let v = x.rich_compare(&y, op)?;
                // `if not v.is_Relational: return t if v else f`
                if v.getattr(pyo3::intern!(py, "is_Relational"))?.is_truthy()? {
                    return Ok(None);
                }
                Ok(Some(v.is_truthy()?))
            })
            .map_err(|e| {
                crate::host_attach(|py| {
                    if e.is_instance_of::<pyo3::exceptions::PyTypeError>(py) {
                        bela_core::Error::Type(e.value(py).to_string())
                    } else {
                        crate::foreign_errors::foreign(e)
                    }
                })
            }),
        )
    }

    fn multiply(&self, e: &Expr, other: &Expr, reflected: bool) -> Option<bela_core::Result<Expr>> {
        Some(
            crate::host_attach(|py| -> PyResult<Expr> {
                let value = Out(e.clone()).into_pyobject(py)?;
                let other = Out(other.clone()).into_pyobject(py)?;
                let product = if reflected {
                    other.mul(&value)?
                } else {
                    value.mul(&other)?
                };
                require(&product)
            })
            .map_err(crate::foreign_errors::foreign),
        )
    }

    fn rebuild(&self, _ctx: &Context, args: &[Expr]) -> Option<Expr> {
        crate::host_attach(|py| {
            let r = PyTuple::new(py, args.iter().map(|a| Out(a.clone())))
                .and_then(|a| self.cls.bind(py).call1(a))
                .and_then(|r| expr_of(&r));
            match r {
                Ok(e) => Some(e),
                Err(e) => {
                    stash(e);
                    None
                }
            }
        })
    }

    fn rebuild_from(&self, _ctx: &Context, old: &Expr, args: &[Expr]) -> Option<Expr> {
        crate::host_attach(|py| {
            let r = Out(old.clone())
                .into_pyobject(py)
                .and_then(|o| o.getattr(pyo3::intern!(py, "func")))
                .and_then(|f| {
                    let a = PyTuple::new(py, args.iter().map(|a| Out(a.clone())))?;
                    f.call1(a)
                })
                .and_then(|r| expr_of(&r));
            match r {
                Ok(e) => Some(e),
                Err(e) => {
                    stash(e);
                    None
                }
            }
        })
    }

    fn constructed(&self, e: &Expr) {
        // The node's next object is a new one, with no attributes (unless
        // a container holding the node's current object gives that back).
        super::wrappers::forget(e);
        if self.keep_instances {
            crate::host_attach(|py| node_state::keep(e, PyDict::new(py).into_any().unbind()));
        }
    }

    fn fact(&self, e: &Expr, fact: Fact) -> Option<bool> {
        self.call(
            e,
            "fact",
            |py| Ok(vec![fact.name().into_pyobject(py)?.into_any().unbind()]),
            |r| r.is_truthy(),
        )
    }

    fn subs(&self, e: &Expr, old: &Expr, new: &Expr) -> Option<Expr> {
        self.call(
            e,
            "subs",
            |py| Ok(vec![obj(py, old)?, obj(py, new)?]),
            expr_of,
        )
    }

    fn derivative(&self, e: &Expr, s: &Expr) -> Option<Expr> {
        self.call(e, "derivative", |py| Ok(vec![obj(py, s)?]), expr_of)
    }

    fn expand(&self, e: &Expr, hint: &str) -> Option<Expr> {
        let hint = hint.to_string();
        self.call(
            e,
            "expand",
            |py| Ok(vec![hint.into_pyobject(py)?.into_any().unbind()]),
            expr_of,
        )
    }

    fn evalf(&self, e: &Expr, prec: u32) -> Option<Expr> {
        self.call(
            e,
            "evalf",
            |py| Ok(vec![prec.into_pyobject(py)?.into_any().unbind()]),
            expr_of,
        )
    }

    fn as_real_imag(&self, e: &Expr) -> Option<(Expr, Expr)> {
        self.call(
            e,
            "as_real_imag",
            |_| Ok(vec![]),
            |r| {
                let (a, b): (Bound<'_, PyAny>, Bound<'_, PyAny>) = r.extract()?;
                Ok((expr_of(&a)?, expr_of(&b)?))
            },
        )
    }

    fn power(&self, e: &Expr, exp: &Expr) -> Option<Expr> {
        self.call(e, "power", |py| Ok(vec![obj(py, exp)?]), expr_of)
    }

    fn conjugate(&self, e: &Expr) -> Option<Expr> {
        self.call(e, "conjugate", |_| Ok(vec![]), expr_of)
    }

    fn adjoint(&self, e: &Expr) -> Option<Expr> {
        self.call(e, "adjoint", |_| Ok(vec![]), expr_of)
    }

    fn bound_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        // AttributeError means the optional structural protocol is absent,
        // as with hasattr. A present but non-iterable value (including None)
        // is an error, not the generic _eval_* hook's "no answer" sentinel.
        let result = crate::host_attach(|py| -> PyResult<Option<Vec<Expr>>> {
            let object = Out(e.clone()).into_pyobject(py)?;
            let bound = match object.getattr(pyo3::intern!(py, "bound_symbols")) {
                Ok(bound) => bound,
                Err(error) if error.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) => {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
            bound
                .try_iter()?
                .map(|s| require(&s?))
                .collect::<PyResult<_>>()
                .map(Some)
        });
        match result {
            Ok(value) => value,
            Err(error) => {
                stash(error);
                None
            }
        }
    }

    fn runtime_args(&self, e: &Expr) -> Option<Vec<Expr>> {
        if !self.keep_instances {
            return None;
        }
        crate::host_attach(|py| {
            let state = node_state::get(py, e)?;
            let state = state.bind(py).cast::<PyDict>().ok()?;
            state
                .get_item(pyo3::intern!(py, "_args"))
                .and_then(|args| args.map(|args| exprs(&args)).transpose())
                .unwrap_or_else(|err| {
                    stash(err);
                    None
                })
        })
    }

    fn free_symbols(&self, e: &Expr) -> Option<Vec<Expr>> {
        self.call(
            e,
            "free_symbols",
            |_| Ok(vec![]),
            |r| r.try_iter()?.map(|s| require(&s?)).collect(),
        )
    }

    fn str(&self, e: &Expr) -> Option<String> {
        self.call(e, "str", |_| Ok(vec![]), |r| r.extract())
    }

    fn predicate_name(&self, e: &Expr) -> Option<String> {
        let result = crate::host_attach(|py| -> PyResult<String> {
            let name = self.instance(py, e, false)?.getattr("name")?;
            Ok(name.str()?.to_string_lossy().into_owned())
        });
        result.map_err(stash).ok()
    }

    fn repr(&self, e: &Expr) -> Option<String> {
        self.call(e, "repr", |_| Ok(vec![]), |r| r.extract())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The Python object for an instance of a user class: an instance of the
/// class itself (`None` if the class isn't a Python one).
pub(crate) fn instance<'py>(py: Python<'py>, e: &Expr) -> Option<PyResult<Bound<'py, PyAny>>> {
    let c = match e.node() {
        Node::Opaque(c, _) => c,
        // A symbol of a user subclass of Symbol.
        Node::Symbol(s) => s.subclass()?,
        _ => return None,
    };
    let def = c.def().as_any().downcast_ref::<PyOpaqueDef>()?;
    Some(def.instance(py, e, false))
}

/// A new object of `e`, an instance of a user class, with attributes of
/// its own, made the node's object (a construction, as SymPy's); None if
/// the class isn't a Python one.
pub(crate) fn fresh_object<'py>(py: Python<'py>, e: &Expr) -> PyResult<Option<Bound<'py, PyAny>>> {
    let Some(def) = def_of(e) else {
        return Ok(None);
    };
    super::wrappers::forget(e);
    let obj = def.instance(py, e, true)?;
    super::wrappers::remember(&obj);
    super::wrappers::several_objects();
    Ok(Some(obj))
}

/// Whether `e` is an instance of a user class whose objects have a
/// `__dict__`.
pub(crate) fn keeps_instances(e: &Expr) -> bool {
    def_of(e).is_some_and(|d| d.keep_instances)
}

/// The definition of the user class of `e`, if it is an instance of one.
fn def_of(e: &Expr) -> Option<&PyOpaqueDef> {
    let c = match e.node() {
        Node::Opaque(c, _) => c,
        Node::Symbol(s) => s.subclass()?,
        _ => return None,
    };
    c.def().as_any().downcast_ref::<PyOpaqueDef>()
}

/// `obj`, an object of `e`, is given as an argument (to a constructor, an
/// operation). SymPy's containers keep the object they are given, so for
/// an instance of a user class, of which several objects may live (each
/// construction makes one), it becomes the node's object: the one a
/// container made from it gives back, with its attributes (see
/// `node_state`).
#[inline]
pub(crate) fn crossed(obj: &Bound<'_, PyAny>, e: &Expr) {
    if !node_state::stateful(e) || e.host_slot().load(Relaxed).cast() == obj.as_ptr() {
        return;
    }
    if let Err(err) = make_current(obj, e) {
        stash(err);
    }
}

/// Make `obj`, an object of `e`, the node's object (see `crossed`).
fn make_current(obj: &Bound<'_, PyAny>, e: &Expr) -> PyResult<()> {
    let Ok(w) = obj.cast::<PyExpr>() else {
        return Ok(());
    };
    // An object of a replaced class is never the node's object again.
    if w.get().epoch.load(std::sync::atomic::Ordering::Relaxed) != super::wrappers::epoch() {
        return Ok(());
    }
    super::wrappers::remember(obj);
    if let Some(def) = def_of(e)
        && def.keep_instances
    {
        let py = obj.py();
        // Every object of the class has a dict of its own (`instance`).
        let d = obj.getattr(pyo3::intern!(py, "__dict__"))?;
        if !node_state::get(py, e).is_some_and(|k| k.bind(py).is(&d)) {
            node_state::keep(e, d.unbind());
        }
        node_state::attach(obj, e);
    }
    Ok(())
}

/// Make the attributes of `obj`, an object of `e` (an instance of a user
/// class whose instances keep theirs), the attributes of the objects of
/// `e`.
pub(crate) fn keep_instance_dict(obj: &Bound<'_, PyAny>, e: &Expr) -> PyResult<()> {
    let c = match e.node() {
        Node::Opaque(c, _) => c,
        Node::Symbol(s) => match s.subclass() {
            Some(c) => c,
            None => return Ok(()),
        },
        _ => return Ok(()),
    };
    if let Some(def) = c.def().as_any().downcast_ref::<PyOpaqueDef>()
        && def.keep_instances
    {
        node_state::keep(e, node_state::own_dict(obj)?.unbind());
        node_state::attach(obj, e);
    }
    Ok(())
}

/// The Python class of an instance of a user class.
pub(crate) fn class_of<'py>(py: Python<'py>, e: &Expr) -> Option<Bound<'py, PyType>> {
    let c = match e.node() {
        Node::Opaque(c, _) => c,
        Node::Symbol(s) => s.subclass()?,
        _ => return None,
    };
    let def = c.def().as_any().downcast_ref::<PyOpaqueDef>()?;
    Some(def.cls.bind(py).clone())
}

/// Report the class reference when a single Python wrapper owns its only
/// native node. The class handle cannot report it in that case (holders=2),
/// but treating the node as an external Rust owner hides class/instance
/// cycles, including singleton classes. External nodes/handles conservatively
/// keep the class alive.
pub(crate) fn traverse_owned_class(
    e: &Expr,
    visit: &pyo3::PyVisit<'_>,
) -> Result<(), pyo3::PyTraverseError> {
    if e.strong_count() == 1
        && let Node::Opaque(class, _) = e.node()
        && class.holders() == 2
        && let Some(def) = class.def().as_any().downcast_ref::<PyOpaqueDef>()
    {
        visit.call(&def.cls)?;
    }
    Ok(())
}

/// A registered user class, as held by its Python class.
#[pyclass(frozen, name = "OpaqueClass", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyOpaqueClass {
    inner: OpaqueClass,
}

impl PyOpaqueClass {
    pub(crate) fn class(&self) -> &OpaqueClass {
        &self.inner
    }
}

#[pymethods]
impl PyOpaqueClass {
    #[getter]
    fn name(&self) -> &str {
        self.inner.name()
    }

    #[getter]
    fn id(&self) -> u64 {
        self.inner.id()
    }

    /// The Python class, while this handle (which the class keeps as its
    /// `_bela_class`) is the class's only one: then that reference cycle
    /// is the collector's to find, so a class nothing else uses is freed,
    /// as in SymPy. (While instances live, their nodes keep the class.)
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        if self.inner.holders() == 1
            && let Some(def) = self.inner.def().as_any().downcast_ref::<PyOpaqueDef>()
        {
            visit.call(&def.cls)?;
        }
        Ok(())
    }
}

fn hook_bit(name: &str) -> PyResult<u32> {
    Ok(match name {
        "rebuild" => hooks::REBUILD,
        "subs" => hooks::SUBS,
        "derivative" => hooks::DERIVATIVE,
        "evalf" => hooks::EVALF,
        "as_real_imag" => hooks::AS_REAL_IMAG,
        "str" => hooks::STR,
        "repr" => hooks::REPR,
        "expand_basic" => hooks::EXPAND_BASIC,
        "expand_complex" => hooks::EXPAND_COMPLEX,
        "expand_log" => hooks::EXPAND_LOG,
        "expand_multinomial" => hooks::EXPAND_MULTINOMIAL,
        "expand_mul" => hooks::EXPAND_MUL,
        "expand_power_base" => hooks::EXPAND_POWER_BASE,
        "expand_power_exp" => hooks::EXPAND_POWER_EXP,
        "expand_trig" => hooks::EXPAND_TRIG,
        "diff_wrt" => hooks::DIFF_WRT,
        "lattice" => hooks::LATTICE,
        "power" => hooks::POWER,
        "conjugate" => hooks::CONJUGATE,
        "adjoint" => hooks::ADJOINT,
        "keyed" => hooks::KEYED,
        "delegate_facts" => hooks::DELEGATE_FACTS,
        "free_symbols" => hooks::FREE_SYMBOLS,
        "bound_symbols" => hooks::BOUND_SYMBOLS,
        "richcmp" => hooks::RICHCMP,
        "boolean" => hooks::BOOLEAN,
        "predicate" => hooks::PREDICATE,
        "not_scalar" => hooks::NOT_SCALAR,
        "func" => hooks::FUNC,
        _ => return Err(PyValueError::new_err(format!("unknown hook {name:?}"))),
    })
}

/// Register the user class `cls`: `kind` is "Basic", "Atom", "Expr" or
/// "AtomicExpr"; `assumptions` its `is_<fact>` class attributes;
/// `fact_hooks` the facts it has `_eval_is_<fact>` for; `hooks` the names
/// of the other hooks it defines (see `hook_bit`).
pub(crate) fn opaque_class(
    cls: &Bound<'_, PyType>,
    class_key: (i64, i64),
    kind: &str,
    precedence: Option<u32>,
    assumptions: Option<&Bound<'_, PyDict>>,
    fact_hooks: &[&str],
    hook_names: &[&str],
) -> PyResult<PyOpaqueClass> {
    let py = cls.py();
    if let Some(inner) = crate::diffgeom::canonical_class(cls)? {
        return Ok(PyOpaqueClass { inner });
    }
    if !cls.is_subclass(&py.get_type::<PyExpr>())? {
        return Err(pyo3::exceptions::PyTypeError::new_err(format!(
            "{cls} is not a subclass of Base"
        )));
    }
    let kind = match kind {
        "Basic" => OpaqueKind::Basic,
        "Atom" => OpaqueKind::Atom,
        "Expr" => OpaqueKind::Expr,
        "AtomicExpr" => OpaqueKind::AtomicExpr,
        "NumberSymbol" => OpaqueKind::NumberSymbol,
        "Number" => OpaqueKind::Number,
        _ => return Err(PyValueError::new_err(format!("unknown kind {kind:?}"))),
    };
    let mut facts = 0u64;
    for f in fact_hooks {
        let f = Fact::from_name(f)
            .ok_or_else(|| PyValueError::new_err(format!("unknown fact {f:?}")))?;
        facts |= 1 << (f as u32);
    }
    let mut bits = 0;
    for h in hook_names {
        bits |= hook_bit(h)?;
    }
    let keep_instances = cls.getattr("__dictoffset__")?.extract::<isize>()? != 0;
    let spec = ClassSpec {
        name: cls.getattr("__name__")?.extract()?,
        class_key,
        kind,
        precedence,
        given: given_assumptions(assumptions)?,
        fact_hooks: facts,
        hooks: bits,
    };
    // Inspect registered type identity, never a user-provided class name.
    // Clone under the registry lock; Python MRO checks run after releasing it.
    let matrix_symbol = crate::REGISTRY
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|r| r.classes.get("MatrixSymbol"))
        .map(|base| base.clone_ref(py));
    let matrix_class = match matrix_symbol {
        Some(base) if cls.is_subclass(base.bind(py))? => {
            Some(bela_matrices::MatClass::MatrixSymbol)
        }
        _ => None,
    };
    let assoc_bases = {
        let registry = crate::REGISTRY.lock().unwrap();
        registry
            .as_ref()
            .map(|r| ["Add", "Mul"].map(|name| r.classes.get(name).map(|base| base.clone_ref(py))))
    };
    let mut assoc_is_mul = None;
    if let Some(bases) = assoc_bases {
        for (mul, base) in [false, true].into_iter().zip(bases) {
            if let Some(base) = base
                && cls.is_subclass(base.bind(py))?
            {
                assoc_is_mul = Some(mul);
                break;
            }
        }
    }
    let set_bases = {
        let registry = crate::REGISTRY.lock().unwrap();
        registry
            .as_ref()
            .map(|r| {
                [
                    "Interval",
                    "FiniteSet",
                    "Union",
                    "Intersection",
                    "Complement",
                    "SymmetricDifference",
                    "ProductSet",
                    "Range",
                    "ConditionSet",
                    // A set the engine knows nothing about.
                    "Set",
                ]
                .into_iter()
                .filter_map(|name| r.classes.get(name).map(|base| (name, base.clone_ref(py))))
                .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };
    let mut set_kind = None;
    for (name, base) in set_bases {
        if cls.is_subclass(base.bind(py))? {
            set_kind = bela_sets::set_class(name);
            break;
        }
    }
    let op_priority = cls
        .getattr(pyo3::intern!(py, "_op_priority"))
        .and_then(|p| p.extract::<f64>())
        .unwrap_or(10.0);
    let def = PyOpaqueDef {
        cls: cls.clone().unbind(),
        matrix_class,
        assoc_is_mul,
        set_kind,
        limits_kind: crate::concrete::limits_kind(cls)?.map(|(kind, _)| kind),
        lattice_kind: crate::core::boolalg::lattice_kind(cls).map(|(kind, _)| kind),
        keep_instances,
        op_priority,
        number: kind == OpaqueKind::Number,
        is_number: own_bool_attribute(cls, "is_number")?,
        is_comparable: own_bool_attribute(cls, "is_comparable")?,
    };
    Ok(PyOpaqueClass {
        inner: OpaqueClass::new(spec, Box::new(def)).map_err(err)?,
    })
}

/// The bool a user class (not one of bela's own) in `cls`'s MRO sets the
/// attribute `name` to, where it is first defined.
fn own_bool_attribute(cls: &Bound<'_, PyType>, name: &str) -> PyResult<Option<bool>> {
    let py = cls.py();
    for klass in cls.getattr(pyo3::intern!(py, "__mro__"))?.try_iter()? {
        let klass = klass?;
        let Ok(value) = crate::core::basic::vars(&klass)?.get_item(name) else {
            continue;
        };
        if crate::core::basic::is_core(&klass)? {
            return Ok(None);
        }
        return value
            .is_instance_of::<PyBool>()
            .then(|| value.is_truthy())
            .transpose();
    }
    Ok(None)
}

/// `Basic.__new__(cls, *args)`: the unevaluated instance, a new object each
/// time, as in SymPy, with attributes of its own.
#[pyfunction]
pub(crate) fn _opaque_new<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    args: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    opaque_new_exprs(py, class, &exprs(args)?)
}

/// Construct from already-converted native arguments without a Python
/// container/iteration round trip. Shares the same freshness/state handling.
pub(crate) fn opaque_new_exprs<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    args: &[Expr],
) -> PyResult<Bound<'py, PyAny>> {
    let e = ctx().opaque(&class.inner, args).map_err(err)?;
    opaque_object(py, class, e)
}

/// Allocate a Basic node with the exact runtime argument objects already known.
/// This binds representation edges before any source slot observers run.
pub(crate) fn opaque_new_exprs_args<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    args: &[Expr],
    given: &Bound<'py, pyo3::types::PyTuple>,
) -> PyResult<Bound<'py, PyAny>> {
    let e = ctx().opaque(&class.inner, args).map_err(err)?;
    opaque_object_args(py, class, e, Some(given))
}

/// `Basic.__new__(cls, *args)` of a class whose `_hashable_content` is
/// `key` (an expression standing for it) rather than its arguments.
pub(crate) fn opaque_new_keyed<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    args: &[Expr],
    key: &Expr,
) -> PyResult<Bound<'py, PyAny>> {
    let e = ctx().opaque_keyed(&class.inner, args, key).map_err(err)?;
    opaque_object(py, class, e)
}

/// The Python object of the new instance `e` of `class`: a new object, as
/// SymPy's `Basic.__new__` (not cached) makes, with attributes of its own,
/// made the node's object.
fn opaque_object<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    e: Expr,
) -> PyResult<Bound<'py, PyAny>> {
    opaque_object_args(py, class, e, None)
}

fn opaque_object_args<'py>(
    py: Python<'py>,
    class: &PyOpaqueClass,
    e: Expr,
    given: Option<&Bound<'py, pyo3::types::PyTuple>>,
) -> PyResult<Bound<'py, PyAny>> {
    if let Some(obj) = crate::diffgeom::fresh_object(py, &e)? {
        if let Some(args) = given {
            let _ = obj
                .cast::<PyExpr>()?
                .get()
                .args
                .set(args.clone().into_any().unbind());
        }
        super::wrappers::remember(&obj);
        return Ok(obj);
    }
    if matches!(e.node(), Node::Opaque(c, _) if *c == class.inner)
        && let Some(def) = class.inner.def().as_any().downcast_ref::<PyOpaqueDef>()
    {
        super::wrappers::forget(&e);
        super::take_callback_error()?;
        let obj = def.instance(py, &e, true)?;
        if let Some(args) = given {
            let _ = obj
                .cast::<PyExpr>()?
                .get()
                .args
                .set(args.clone().into_any().unbind());
        }
        super::wrappers::remember(&obj);
        super::wrappers::keep_args(py, &obj, &e)?;
        return Ok(obj);
    }
    Out(e).into_pyobject(py)
}

/// The state dict of the node of `obj`, an instance of a user class: it
/// lives as long as the node, unlike the Python objects of the node, so it
/// keeps what SymPy would keep on the object (`Quaternion`'s `real_field`
/// when the quaternion is the argument of a container, say). For a class
/// with a `__dict__`, it is the instances' shared `__dict__`.
#[pyfunction]
fn _opaque_state<'py>(obj: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let e = require(obj)?;
    let c = match e.node() {
        Node::Opaque(c, _) => Some(c),
        Node::Symbol(s) => s.subclass(),
        _ => None,
    };
    let def = c
        .and_then(|c| c.def().as_any().downcast_ref::<PyOpaqueDef>())
        .ok_or_else(|| PyValueError::new_err("not an instance of a user class"))?;
    if def.keep_instances {
        // The object's own attributes, made the node's.
        make_current(obj, &e)?;
        return obj.getattr(pyo3::intern!(py, "__dict__"));
    }
    if let Some(d) = node_state::get(py, &e) {
        return Ok(d.into_bound(py));
    }
    let d = PyDict::new(py).into_any();
    node_state::keep(&e, d.clone().unbind());
    node_state::attach(obj, &e);
    Ok(d)
}

/// A new object of the node of `obj`, an instance of a user class, with
/// attributes of its own (as SymPy makes a new object at each
/// construction), made the node's object: an object of the node made
/// later, once this one is gone (an argument of a container, say), shares
/// its attributes. Its `args` are the objects of `given` whose nodes are
/// the node's arguments, as SymPy's `args` hold the objects the
/// constructor was given.
#[pyfunction]
fn _opaque_fresh<'py>(
    obj: &Bound<'py, PyAny>,
    given: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = obj.py();
    let e = require(obj)?;
    super::wrappers::forget(&e);
    let fresh = new_instance(py, &obj.get_type(), e.clone())?;
    super::wrappers::remember(&fresh);
    keep_instance_dict(&fresh, &e)?;
    let mut known: Vec<(Expr, Bound<'py, PyAny>)> = Vec::new();
    for g in given.try_iter()? {
        let g = g?;
        if let Ok(w) = g.cast::<PyExpr>() {
            known.push((w.get().inner.clone(), g.clone()));
        }
    }
    let args = bela_core::order::sympy_args_iter(&e)
        .map(|a| match known.iter().find(|(k, _)| k == a) {
            Some((_, g)) => Ok(g.clone()),
            None => Out(a.clone()).into_pyobject(py),
        })
        .collect::<PyResult<Vec<_>>>()?;
    let _ = fresh
        .cast::<PyExpr>()?
        .get()
        .args
        .set(PyTuple::new(py, args)?.into_any().unbind());
    Ok(fresh)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyOpaqueClass>()?;
    m.add_function(wrap_pyfunction!(_opaque_new, m)?)?;
    m.add_function(wrap_pyfunction!(_opaque_state, m)?)?;
    m.add_function(wrap_pyfunction!(_opaque_fresh, m)?)?;
    Ok(())
}

/// The Python class of a registered user class.
pub(crate) fn py_class<'py>(py: Python<'py>, c: &OpaqueClass) -> Option<Bound<'py, PyType>> {
    let def = c.def().as_any().downcast_ref::<PyOpaqueDef>()?;
    Some(def.cls.bind(py).clone())
}
