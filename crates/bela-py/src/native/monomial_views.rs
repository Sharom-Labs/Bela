//! Monomial class/slot projection; constructor and arithmetic policy are native.
use bela_native::{
    Value,
    class_identity::{CallerConstructor, Class, Constructor, Identity, Info, Metadata},
    ops::polys::monomial_objects as m,
};
use pyo3::{
    prelude::*,
    types::{PyDict, PyTuple, PyType},
};
use std::sync::Arc;
struct ClassMetadata(Class);
impl Metadata for ClassMetadata {
    fn info(&self) -> bela_native::Result<Info> {
        self.0.info()
    }
    fn bases(&self) -> bela_native::Result<Vec<Class>> {
        self.0.bases()
    }
    fn original(&self) -> Option<&Value> {
        self.0.original()
    }
}
struct Caller(Value);
impl CallerConstructor for Caller {
    fn call(
        &self,
        _: &bela_native::Ctx<'_>,
        args: &[Value],
        kwargs: &bela_native::class_identity::Keywords,
    ) -> bela_native::Result<Value> {
        crate::host_attach(|py| {
            let class = super::convert::foreign(py, &self.0).expect("caller callable");
            let args = args
                .iter()
                .cloned()
                .map(|v| super::value_to_py(py, v, None))
                .collect::<PyResult<Vec<_>>>()?;
            let kw = PyDict::new(py);
            for (k, v) in kwargs {
                kw.set_item(k, super::value_to_py(py, v.clone(), None)?)?;
            }
            super::to_value(&class.call(PyTuple::new(py, args)?, Some(&kw))?)
        })
        .map_err(super::host::py_err)
    }
}
#[pyclass(
    name = "_MonomialState",
    module = "sympy_bela._sympy_bela.polys.monomials"
)]
pub(crate) struct View {
    pub state: m::State,
}
impl View {
    fn create(
        py: Python<'_>,
        monom: &Bound<'_, PyAny>,
        gens: &Bound<'_, PyAny>,
        class: &Bound<'_, PyType>,
        base: &Bound<'_, PyType>,
        source: &Bound<'_, PyAny>,
        restore: bool,
    ) -> PyResult<Self> {
        let captured = super::class_identity::capture(class)?;
        // Only an unchanged default constructor uses the native constructor slot.
        // Overridden caller constructors remain explicitly caller-provided hooks.
        let has_hook = !class.getattr("rebuild")?.is(base.getattr("rebuild")?);
        let hook = if has_hook {
            Some(super::free_groups::raw(source.getattr("rebuild")?))
        } else {
            None
        };
        let trusted = class.getattr("__init__")?.is(base.getattr("__init__")?)
            && class.getattr("__new__")?.is(base.getattr("__new__")?)
            && !has_hook;
        let ctor = if trusted {
            Constructor::Native(m::construct)
        } else {
            Constructor::Caller(Arc::new(Caller(
                captured.original().expect("caller class").clone(),
            )))
        };
        let class = Identity::with_token(captured.token(), Arc::new(ClassMetadata(captured)), ctor);
        let values = vec![
            super::physics_data::encode(monom)?,
            super::physics_data::encode(gens)?,
        ];
        let state = super::with_ctx(py, |c| {
            let op = if restore { &m::RESTORE } else { &m::NEW };
            let args = bela_native::bind(op, values, Vec::<(String, Value)>::new())?;
            let value = op.run(c, &args)?;
            let state = m::receiver(c, &value)?;
            {
                let mut o = state.lock().unwrap();
                o.class = Some(class);
                o.native_constructor = trusted;
                o.rebuild_hook = hook
                    .clone()
                    .map(|v| Arc::new(Caller(v)) as Arc<dyn CallerConstructor>);
                o.rebuild_hook_origin = hook;
            }
            Ok(state)
        })?;
        Ok(Self { state })
    }
}
#[pymethods]
impl View {
    #[new]
    fn new(
        py: Python<'_>,
        monom: &Bound<'_, PyAny>,
        gens: &Bound<'_, PyAny>,
        class: &Bound<'_, PyType>,
        base: &Bound<'_, PyType>,
        source: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Self::create(py, monom, gens, class, base, source, false)
    }
    #[staticmethod]
    fn from_slots(
        py: Python<'_>,
        exponents: &Bound<'_, PyAny>,
        gens: &Bound<'_, PyAny>,
        class: &Bound<'_, PyType>,
        base: &Bound<'_, PyType>,
        source: &Bound<'_, PyAny>,
    ) -> PyResult<Self> {
        Self::create(py, exponents, gens, class, base, source, true)
    }
    #[getter]
    fn exponents<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let v = m::snapshot(&self.state)
            .map_err(|e| super::error(py, e))?
            .exponents;
        super::value_to_py(py, v, None)
    }
    #[setter]
    fn set_exponents(&self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = super::physics_data::encode(value)?;
        let old = std::mem::replace(&mut self.state.lock().unwrap().exponents, value);
        drop(old);
        Ok(())
    }
    #[getter]
    fn gens<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        let v = m::snapshot(&self.state)
            .map_err(|e| super::error(py, e))?
            .gens;
        super::value_to_py(py, v, None)
    }
    #[setter]
    fn set_gens(&self, value: &Bound<'_, PyAny>) -> PyResult<()> {
        let value = super::physics_data::encode(value)?;
        let old = std::mem::replace(&mut self.state.lock().unwrap().gens, value);
        drop(old);
        Ok(())
    }
    fn render(&self, py: Python<'_>) -> PyResult<String> {
        let o = m::snapshot(&self.state).map_err(|e| super::error(py, e))?;
        super::with_ctx(py, |c| m::display(c, &o))
    }
    fn __richcmp__(
        &self,
        other: &Bound<'_, PyAny>,
        op: pyo3::basic::CompareOp,
        py: Python<'_>,
    ) -> PyResult<Py<PyAny>> {
        use pyo3::basic::CompareOp;
        let Ok(other) = other.cast::<Self>() else {
            return Ok(py.NotImplemented());
        };
        if !matches!(op, CompareOp::Eq | CompareOp::Ne) {
            return Ok(py.NotImplemented());
        }
        // Snapshot separately, releasing engine locks before any caller's
        // element equality runs. Allocation identity is not serialized state.
        let left = m::snapshot(&self.state).map_err(|e| super::error(py, e))?;
        let right = m::snapshot(&other.borrow().state).map_err(|e| super::error(py, e))?;
        let equal = super::value_to_py(py, left.exponents, None)?.eq(super::value_to_py(
            py,
            right.exponents,
            None,
        )?)? && super::value_to_py(py, left.gens, None)?
            .eq(super::value_to_py(py, right.gens, None)?)?;
        let equal = if matches!(op, CompareOp::Eq) {
            equal
        } else {
            !equal
        };
        Ok(equal.into_pyobject(py)?.to_owned().into_any().unbind())
    }
    fn __traverse__(&self, visit: pyo3::PyVisit<'_>) -> Result<(), pyo3::PyTraverseError> {
        if !self.state.uniquely_owned() {
            return Ok(());
        }
        let Ok(o) = self.state.lock() else {
            return Ok(());
        };
        if let Some(class) = &o.class {
            if let Some(Value::Foreign(v)) = class.original() {
                if let Some(v) = v.downcast_ref::<super::convert::PyObj>() {
                    visit.call(&v.0)?;
                }
            }
        }
        if let Some(Value::Foreign(v)) = &o.rebuild_hook_origin
            && let Some(v) = v.downcast_ref::<super::convert::PyObj>()
        {
            visit.call(&v.0)?;
        }
        for value in [&o.exponents, &o.gens] {
            if let Value::Shared(shared) = value {
                if let Some(container) = shared.typed::<bela_native::physics_data::Container>() {
                    if let Ok(Some(origin)) = bela_native::physics_data::origin(&container) {
                        if let Value::Foreign(v) = origin.object() {
                            if let Some(v) = v.downcast_ref::<super::convert::PyObj>() {
                                visit.call(&v.0)?;
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
    fn __clear__(&self) {
        if self.state.uniquely_owned() {
            let old = {
                let mut o = self.state.lock().unwrap();
                (
                    std::mem::replace(&mut o.exponents, Value::None),
                    std::mem::replace(&mut o.gens, Value::None),
                    o.class.take(),
                    o.rebuild_hook.take(),
                    o.rebuild_hook_origin.take(),
                )
            };
            drop(old);
        }
    }
}
pub(super) fn object(py: Python<'_>, state: m::State) -> PyResult<Bound<'_, PyAny>> {
    let o = m::snapshot(&state).map_err(|e| super::error(py, e))?;
    let class = match o.class.and_then(|c| c.original().cloned()) {
        Some(class) => super::value_to_py(py, class, None)?,
        None => py
            .import("sympy_bela.polys.monomials")?
            .getattr("Monomial")?,
    };
    let object = py
        .get_type::<pyo3::types::PyAny>()
        .getattr("__new__")?
        .call1((&class,))?;
    object.setattr("_monomial_state", Bound::new(py, View { state })?)?;
    Ok(object)
}
pub(crate) fn register(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_class::<View>()
}
