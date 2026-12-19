//! Wrapper identity is runtime metadata; mutable state belongs to the engine.
use pyo3::{prelude::*, sync::PyOnceLock};
use bela_core::matrix_data::MatrixStorage;
use bela_native::shared::SharedObject;

fn wrappers(py: Python<'_>) -> PyResult<&Bound<'_, PyAny>> {
    static CACHE: PyOnceLock<Py<PyAny>> = PyOnceLock::new();
    Ok(CACHE
        .get_or_try_init(py, || {
            py.import("weakref")?
                .getattr("WeakValueDictionary")?
                .call0()
                .map(Bound::unbind)
        })?
        .bind(py))
}
fn typed_state(st: &Bound<'_, PyAny>) -> Option<SharedObject> {
    if let Ok(st) = st.cast::<crate::combinatorics::coset_table::PyCosetTable>() {
        Some(st.borrow().ct.object())
    } else if let Ok(st) = st.cast::<crate::combinatorics::rewriting::PyRewriting>() {
        Some(st.borrow().rs.object())
    } else {
        None
    }
}
/// Lease an actual mutable matrix payload before broad class adoption. Its
/// existing weak view preserves aliases without retaining Python mathematics.
pub(super) fn matrix_storage(obj: &Bound<'_, PyAny>) -> PyResult<Option<SharedObject>> {
    let Ok(rep) = obj.getattr(pyo3::intern!(obj.py(), "_storage")) else {
        return Ok(None);
    };
    let Ok(rep) = rep.cast::<crate::matrices::rep::DenseRep>() else {
        return Ok(None);
    };
    let shared = rep.borrow().m.object();
    wrappers(obj.py())?.set_item(shared.identity(), obj)?;
    Ok(Some(shared))
}

pub(super) fn extract(obj: &Bound<'_, PyAny>) -> PyResult<Option<SharedObject>> {
    // The private LRA view leases its engine state, like DenseRep below.
    if let Ok(view) = obj.cast::<crate::lra::PyLra>() {
        return Ok(Some(view.borrow().state.object()));
    }
    // A representation transport is a direct storage lease, not the public
    // matrix view. Never publish it into that view's weak identity cache.
    if let Ok(rep) = obj.cast::<crate::matrices::rep::DenseRep>() {
        return Ok(Some(rep.borrow().m.object()));
    }
    if let Ok(state) = obj.cast::<crate::combinatorics::PyPerm>() {
        return Ok(Some(state.borrow().state.object()));
    }
    if let Ok(state) = obj.cast::<crate::combinatorics::prufer::PruferState>() {
        return Ok(Some(state.borrow().state.object()));
    }
    if let Ok(state) = obj.cast::<crate::combinatorics::subsets::GrayState>() {
        return Ok(Some(state.borrow().state.object()));
    }
    if let Ok(iterator) = obj.cast::<crate::combinatorics::subsets::GrayIter>() {
        return Ok(Some(iterator.borrow().iterator.object()));
    }
    if let Ok(state) = obj.cast::<crate::combinatorics::homomorphisms::PyHom>() {
        return Ok(Some(state.borrow().state.object()));
    }
    // Native-class views adopt into their Hosted engine instance (A2.5).
    // Builtin containers keep their existing extraction (none) here.
    if !obj.is_exact_instance_of::<pyo3::types::PyList>()
        && !obj.is_exact_instance_of::<pyo3::types::PyDict>()
        && let Some(handle) = super::object::adopt_view(obj)?
    {
        return Ok(Some(handle));
    }
    if let Ok(element) = obj.cast_exact::<crate::polys::rings::PyPolyElement>() {
        let owner = element.borrow().value.owner.object();
        crate::polys::rings::remember_element(element)?;
        return Ok(Some(owner));
    }
    if let Ok(element) = obj.cast_exact::<crate::polys::fields::PyFracElement>() {
        let owner = element.get().owner.object();
        crate::polys::fields::remember_fraction(element)?;
        return Ok(Some(owner));
    }
    if let Ok(parent) = obj.cast::<crate::polys::rings::PyPolyRing>() {
        return Ok(Some(parent.get().state.object()));
    }
    if let Ok(parent) = obj.cast::<crate::polys::fields::PyFracField>() {
        return Ok(Some(parent.get().state.object()));
    }
    if let Some(state) = super::physics_data::lookup(obj) {
        return Ok(Some(state));
    }
    if let Ok(h) = obj.cast::<crate::polys::agca::homs::PyHom>() {
        return Ok(Some(h.get().state.object()));
    }
    let shared = if let Ok(view) = obj.getattr("_monomial_state")
        && let Ok(view) = view.cast::<super::monomial_views::View>()
    {
        view.borrow().state.object()
    } else if let Ok(map) = obj.cast::<super::shared_map::Mapping>() {
        map.borrow().state.object()
    } else if let Ok(record) = obj.cast::<super::record::Record>() {
        record.borrow().state.object()
    } else if let Ok(record) = obj.getattr(pyo3::intern!(obj.py(), "_shared_state"))
        && let Ok(record) = record.cast::<super::record::Record>()
    {
        record.borrow().state.object()
    } else if let Ok(st) = obj.cast::<crate::combinatorics::coset_table::PyCosetTable>() {
        st.borrow().ct.object()
    } else if let Ok(st) = obj.cast::<crate::combinatorics::rewriting::PyRewriting>() {
        st.borrow().rs.object()
    } else if let Ok(st) = obj.getattr(pyo3::intern!(obj.py(), "_st"))
        && let Some(shared) = typed_state(&st)
    {
        if let Some(state) = shared.typed::<bela_combinatorics::coset_table::CosetTable>() {
            let maximum: usize = obj
                .py()
                .import("sympy_bela.combinatorics.coset_table")?
                .getattr("CosetTable")?
                .getattr("max_stack_size")?
                .extract()?;
            state
                .lock()
                .map_err(|_| {
                    pyo3::exceptions::PyRuntimeError::new_err("shared coset state poisoned")
                })?
                .max_stack_size = maximum;
        }
        shared
    } else if let Ok(rep) = obj.getattr(pyo3::intern!(obj.py(), "_storage"))
        && let Ok(rep) = rep.cast::<crate::matrices::rep::DenseRep>()
    {
        rep.borrow().m.object()
    } else {
        return Ok(None);
    };
    // A transport handle is not the public Cartan view. Do not replace that
    // view in the weak identity cache when a field bridge sees its handle.
    if !((bela_native::record::is_cartan(shared.kind())
        || bela_native::record::is_control(shared.kind())
        || bela_native::record::is_units(shared.kind()))
        && obj.cast::<super::record::Record>().is_ok())
    {
        wrappers(obj.py())?.set_item(shared.identity(), obj)?;
    }
    Ok(Some(shared))
}
/// Python views of engine payloads, by protocol table name (contract A1):
/// one registration per payload instead of a typed arm.
type View = for<'py> fn(Python<'py>, &SharedObject) -> PyResult<Option<Bound<'py, PyAny>>>;
static VIEWS: &[(&str, View)] = &[
    ("physics_data", |py, shared| {
        shared
            .typed::<bela_native::physics_data::Container>()
            .map(|state| super::physics_data::object(py, state))
            .transpose()
    }),
    ("object", |py, shared| super::object::object(py, shared)),
    ("agca_hom", |py, shared| {
        shared
            .typed::<std::sync::Arc<bela_polys::agca::hom::Hom>>()
            .map(|state| {
                crate::polys::agca::homs::PyHom::from_shared(py, state).map(Bound::into_any)
            })
            .transpose()
    }),
    ("parent", |py, shared| {
        let Some((ring, field)) =
            bela_native::ops::polys::parents::core(shared).map_err(|e| super::error(py, e))?
        else {
            return Ok(None);
        };
        Ok(Some(if field {
            crate::polys::fields::field_obj(py, &ring)?.into_any()
        } else {
            crate::polys::rings::ring_obj(py, &ring)?.into_any()
        }))
    }),
    ("element", |py, shared| {
        let Some(owner) = shared.typed::<bela_native::ops::polys::element_state::Owner>() else {
            return Ok(None);
        };
        let storage = owner.lock().unwrap().storage.clone();
        let fraction = matches!(
            storage.lock().unwrap().dom,
            bela_polys::domain::Dom::Frac(_)
        );
        Ok(Some(if fraction {
            crate::polys::fields::owned_fraction(py, owner)?.into_any()
        } else {
            crate::polys::rings::owned_element(py, owner)?.into_any()
        }))
    }),
    ("monomial", |py, shared| {
        cached(py, shared, |py| {
            let state = shared
                .typed::<bela_native::ops::polys::monomial_objects::Object>()
                .expect("a monomial");
            super::monomial_views::object(py, state)
        })
    }),
    ("shared_map", |py, shared| {
        cached(py, shared, |py| {
            let state = shared
                .typed::<bela_native::shared_map::Mapping>()
                .expect("a mapping");
            Ok(Bound::new(py, super::shared_map::Mapping { state })?.into_any())
        })
    }),
    ("rewriting", |py, shared| {
        cached(py, shared, |py| {
            let rs = shared
                .typed::<bela_combinatorics::rewriting::RewritingSystem>()
                .expect("a rewriting system");
            Ok(Bound::new(py, crate::combinatorics::rewriting::PyRewriting { rs })?.into_any())
        })
    }),
    ("record", |py, shared| {
        cached(py, shared, |py| record_view(py, shared))
    }),
    ("slim_cb1_perm", |py, shared| {
        let state = shared
            .typed::<bela_combinatorics::slim_cb1_perm::State>()
            .expect("a permutation state");
        Ok(Some(
            Bound::new(py, crate::combinatorics::PyPerm { state })?.into_any(),
        ))
    }),
    ("slim_cb1_hom", |py, shared| {
        let state = shared
            .typed::<bela_native::ops::slim_cb1_hom::State>()
            .expect("a homomorphism state");
        Ok(Some(
            Bound::new(py, crate::combinatorics::homomorphisms::PyHom { state })?.into_any(),
        ))
    }),
    ("slim_cb1_gray", |py, shared| {
        let state = shared
            .typed::<bela_native::ops::slim_cb1_gray::State>()
            .expect("a GrayCode state");
        Ok(Some(
            Bound::new(
                py,
                crate::combinatorics::subsets::GrayState {
                    state,
                    rank_cache: None,
                },
            )?
            .into_any(),
        ))
    }),
    ("slim_cb1_gray_iter", |py, shared| {
        let iterator = shared
            .typed::<bela_native::ops::slim_cb1_gray::Iter>()
            .expect("a GrayCode iterator");
        Ok(Some(
            Bound::new(
                py,
                crate::combinatorics::subsets::GrayIter {
                    iterator,
                    _state_view: None,
                },
            )?
            .into_any(),
        ))
    }),
    ("slim_cb1_prufer", |py, shared| {
        let state = shared
            .typed::<bela_combinatorics::slim_cb1_prufer::State>()
            .expect("a Prufer state");
        Ok(Some(
            Bound::new(py, crate::combinatorics::prufer::PruferState { state })?.into_any(),
        ))
    }),
    ("coset", |py, shared| {
        cached(py, shared, |py| {
            let ct = shared
                .typed::<bela_combinatorics::coset_table::CosetTable>()
                .expect("a coset table");
            Ok(Bound::new(py, crate::combinatorics::coset_table::PyCosetTable { ct })?.into_any())
        })
    }),
    ("matrix", |py, shared| {
        cached(py, shared, |py| {
            let matrix = shared.typed::<MatrixStorage>().expect("a matrix");
            let cls = py
                .import("sympy_bela.matrices.dense")?
                .getattr("MutableDenseMatrix")?;
            let obj = py
                .import("builtins")?
                .getattr("object")?
                .call_method1("__new__", (cls,))?;
            obj.setattr(
                "_storage",
                Bound::new(py, crate::matrices::rep::DenseRep { m: matrix })?,
            )?;
            Ok(obj)
        })
    }),
];

/// The weakly cached wrapper of `shared`, made by `make` the first time.
fn cached<'py>(
    py: Python<'py>,
    shared: &SharedObject,
    make: impl FnOnce(Python<'py>) -> PyResult<Bound<'py, PyAny>>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let cache = wrappers(py)?;
    let existing = cache.call_method1("get", (shared.identity(),))?;
    if !existing.is_none() {
        return Ok(Some(existing));
    }
    let object = make(py)?;
    cache.set_item(shared.identity(), &object)?;
    Ok(Some(object))
}

/// The Python view of a record, as its kind declares (`record::View`).
fn record_view<'py>(py: Python<'py>, shared: &SharedObject) -> PyResult<Bound<'py, PyAny>> {
    use bela_native::record::View;
    let state = shared
        .typed::<bela_native::record::Record>()
        .expect("a record");
    let kind = bela_native::record::kind(shared.kind()).expect("a declared record kind");
    let record = Bound::new(py, super::record::Record { state })?.into_any();
    let class = || -> PyResult<Bound<'py, PyAny>> {
        py.import(kind.python_module().as_str())?
            .getattr(kind.class.name)
    };
    Ok(match kind.view {
        View::Node => {
            let node = bela_native::record::get(
                &record.cast::<super::record::Record>()?.borrow().state,
                "_node",
            )
            .map_err(|e| super::error(py, e))?;
            let bela_native::Value::Expr(node) = node else {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "control record lacks its native Basic arguments",
                ));
            };
            let cls = crate::wrappers::registered_class(py, shared.kind()).ok_or_else(|| {
                pyo3::exceptions::PyTypeError::new_err("unregistered control class")
            })?;
            let obj = crate::wrappers::new_instance_raw(py, &cls, node)?;
            obj.setattr("_shared_state", &record)?;
            obj
        }
        View::Object => {
            let obj = py
                .import("builtins")?
                .getattr("object")?
                .call_method1("__new__", (class()?,))?;
            obj.setattr("_shared_state", &record)?;
            obj
        }
        View::FromState => class()?.call_method1("_from_shared_state", (record,))?,
        View::Record => record,
    })
}

pub(super) fn object(py: Python<'_>, shared: SharedObject) -> PyResult<Bound<'_, PyAny>> {
    if let Some(state) = shared.typed::<bela_logic::lra::preprocess::Preprocessed>() {
        return Ok(Py::new(py, crate::lra::PyLra { state })?
            .into_bound(py)
            .into_any());
    }
    if let Some(name) = shared.protocols().map(|p| p.name)
        && let Some((_, view)) = VIEWS.iter().find(|(n, _)| *n == name)
        && let Some(object) = view(py, &shared)?
    {
        return Ok(object);
    }
    Err(pyo3::exceptions::PyTypeError::new_err(
        "unsupported shared object kind",
    ))
}
