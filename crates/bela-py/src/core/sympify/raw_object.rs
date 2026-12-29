//! A Python object kept as it is among the arguments of a `Tuple` built
//! with `sympify=False` (a plot's rendering dict, a callable): SymPy
//! stores the object itself. The node is an atom standing for the object,
//! which the bindings hand out again (the same object, so a dict edited in
//! place shows the edit).

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Mutex, OnceLock};

use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use bela_core::{Expr, Node, WeakExpr};
use pyo3::prelude::*;

/// A held object, its hash (None for an unhashable one), and its node.
struct Entry {
    node: WeakExpr,
    object: Py<PyAny>,
    hash: Option<isize>,
}

/// The held objects, by serial number (an entry goes once its node is gone).
type Held = HashMap<i64, Entry>;

fn held() -> &'static Mutex<Held> {
    static HELD: OnceLock<Mutex<Held>> = OnceLock::new();
    HELD.get_or_init(Default::default)
}

static NONE: OnceLock<Expr> = OnceLock::new();

struct RawObject;

impl RawObject {
    /// The object printed by the bela printer `printer` (`sstr`, `srepr`),
    /// as SymPy's printers print a non-SymPy object among the arguments.
    fn text(e: &Expr, printer: &str) -> Option<String> {
        crate::host_attach(|py| {
            let o = object(py, e)?;
            let printed = py
                .import("sympy_bela.printing")
                .and_then(|m| m.getattr(printer))
                .and_then(|p| p.call1((o,)))
                .and_then(|s| s.extract::<String>());
            match printed {
                Ok(s) => Some(s),
                Err(err) => {
                    crate::stash(err);
                    Some(String::new())
                }
            }
        })
    }
}

impl OpaqueDef for RawObject {
    fn is_none(&self, e: &Expr) -> bool {
        NONE.get().is_some_and(|none| none == e)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn str(&self, e: &Expr) -> Option<String> {
        Self::text(e, "sstr")
    }

    fn repr(&self, e: &Expr) -> Option<String> {
        Self::text(e, "srepr")
    }

    fn python_repr(&self, e: &Expr) -> Option<bela_core::Result<String>> {
        crate::host_attach(|py| {
            let o = object(py, e)?;
            Some(
                o.repr()
                    .and_then(|s| s.extract::<String>())
                    .map_err(crate::foreign_errors::foreign),
            )
        })
    }

    fn free_symbols(&self, _e: &Expr) -> Option<Vec<Expr>> {
        Some(vec![])
    }
}

fn class() -> &'static OpaqueClass {
    static CLASS: OnceLock<OpaqueClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        OpaqueClass::new(
            ClassSpec {
                name: "object".into(),
                class_key: (5, 0),
                kind: OpaqueKind::Basic,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: hooks::STR | hooks::REPR | hooks::FREE_SYMBOLS,
            },
            Box::new(RawObject),
        )
        .expect("no assumptions")
    })
}

/// The node standing for the Python object `o`. Equal hashable objects of one
/// class have one node, so that `Basic(o) == Basic(o)` as their `args` are
/// equal; an unhashable object (a list, which may change) is only itself.
pub(crate) fn hold(o: &Bound<'_, PyAny>) -> PyResult<Expr> {
    // `None` is one object: one node, kept for good.
    if o.is_none() {
        if let Some(e) = NONE.get() {
            return Ok(e.clone());
        }
        let e = hold_new(o, None)?;
        return Ok(NONE.get_or_init(|| e).clone());
    }
    let hash = o.hash().ok();
    match held_node(o, hash) {
        Some(e) => Ok(e),
        None => hold_new(o, hash),
    }
}

/// The live node of an object equal to `o`.
fn held_node(o: &Bound<'_, PyAny>, hash: Option<isize>) -> Option<Expr> {
    // `==` may run Python code, which may hold another object: compare after
    // releasing the lock.
    let candidates: Vec<(Expr, Bound<'_, PyAny>)> = {
        let held = held().lock().unwrap();
        held.values()
            .filter(|entry| entry.hash == hash)
            .filter_map(|entry| Some((entry.node.upgrade()?, entry.object.bind(o.py()).clone())))
            .collect()
    };
    candidates
        .into_iter()
        .find(|(_, held)| {
            held.is(o)
                || hash.is_some()
                    && held.get_type().is(&o.get_type())
                    && held.eq(o).unwrap_or(false)
        })
        .map(|(e, _)| e)
}

fn hold_new(o: &Bound<'_, PyAny>, hash: Option<isize>) -> PyResult<Expr> {
    static NEXT: AtomicI64 = AtomicI64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let c = crate::ctx();
    let e = c.opaque(class(), &[c.integer(n)]).map_err(crate::err)?;
    let mut held = held().lock().unwrap();
    held.retain(|_, entry| entry.node.is_alive());
    held.insert(
        n,
        Entry {
            node: e.downgrade(),
            object: o.clone().unbind(),
            hash,
        },
    );
    Ok(e)
}

/// The Python object a [`hold`] node stands for.
pub(crate) fn object<'py>(py: Python<'py>, e: &Expr) -> Option<Bound<'py, PyAny>> {
    let Node::Opaque(c, a) = e.node() else {
        return None;
    };
    if !c.def().as_any().is::<RawObject>() {
        return None;
    }
    let bela_core::Number::Integer(n) = a.first()?.as_number()? else {
        return None;
    };
    let n = n.to_i64()?;
    let held = held().lock().unwrap();
    held.get(&n).map(|entry| entry.object.bind(py).clone())
}
