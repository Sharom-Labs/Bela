use super::*;

// ---- Export (A2.3) ----------------------------------------------------------

/// The real `collections.OrderedDict`, captured once: a later rebinding of
/// the module attribute must not change what export materializes.
/// The genuine `collections.defaultdict` type captured at first use.
pub(super) fn default_dict(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static TYPE: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    TYPE.get_or_try_init(py, || {
        py.import("collections")
            .and_then(|m| m.getattr("defaultdict"))
            .map(Bound::unbind)
    })
    .map(|t| t.bind(py).clone())
}

pub(super) fn ordered_dict(py: Python<'_>) -> PyResult<Bound<'_, PyAny>> {
    static TYPE: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
    TYPE.get_or_try_init(py, || {
        py.import("collections")
            .and_then(|m| m.getattr("OrderedDict"))
            .map(Bound::unbind)
    })
    .map(|t| t.bind(py).clone())
}

/// Builds private candidates: fresh, unregistered builtin objects.
pub(in crate::native) struct Builder<'py>(Python<'py>, std::collections::HashMap<usize, Py<PyAny>>);
impl<'py> Builder<'py> {
    pub(in crate::native) fn new(py: Python<'py>) -> Self {
        Self(py, Default::default())
    }
}
impl export::Builder for Builder<'_> {
    fn callable(
        &mut self,
        node: &bela_native::shared::SharedObject,
        rebound: Value,
    ) -> Result<Value> {
        (|| -> PyResult<Value> {
            let py = self.0;
            let view = match super::function_views::get(py, node)? {
                Some(view) => view,
                None => py_value(py, rebound)?,
            };
            let weakref = super::function_views::prepare(py, &view)?;
            self.1.insert(node.identity(), weakref);
            Ok(crate::native::free_groups::raw(view))
        })()
        .map_err(py_err)
    }
    fn native_key(&mut self, key: &Value) -> Result<bool> {
        let py = self.0;
        (|| -> PyResult<bool> {
            // Static lookups only (`inspect.getattr_static` reads class
            // dicts along the MRO): no descriptor or metaclass code runs.
            let object = py_value(py, key.clone())?;
            let static_get = py.import("inspect")?.getattr("getattr_static")?;
            if matches!(key, Value::Function(_)) {
                // A function class key (G19): its class object must be the
                // one every conversion gives (so a Python lookup finds it),
                // and its metaclass must hash and compare as `type` does.
                if !py_value(py, key.clone())?.is(&object) {
                    return Ok(false);
                }
                let meta = object.get_type();
                let builtin = py.import("builtins")?.getattr("type")?;
                for name in ["__hash__", "__eq__"] {
                    let found = static_get.call1((&meta, name))?;
                    let native = static_get.call1((&builtin, name))?;
                    if !found.is(&native) {
                        return Ok(false);
                    }
                }
                return Ok(true);
            }
            let base = py.import("sympy_bela._sympy_bela")?.getattr("Base")?;
            let class = object.get_type();
            for name in ["__hash__", "__eq__"] {
                let found = static_get.call1((&class, name))?;
                let native = static_get.call1((&base, name))?;
                if !found.is(&native) {
                    return Ok(false);
                }
            }
            Ok(true)
        })()
        .map_err(py_err)
    }
    fn fill_cached_set(
        &mut self,
        view: &Arc<dyn bela_native::object::set::HostSet>,
        items: Vec<(Value, Option<&'static bela_native::Op>)>,
    ) -> Result<()> {
        (|| -> PyResult<()> {
            let py = self.0;
            let object = py_value(py, view.object().map_err(|e| crate::native::error(py, e))?)?;
            let set = object.cast_exact::<pyo3::types::PySet>()?;
            // Resolve every object before the proof: conversion may allocate and
            // run GC. Afterwards only static lookup and callback-free hashing.
            let unmarked = items
                .iter()
                .filter(|(_, op)| op.is_none())
                .map(|(value, _)| value.clone())
                .collect::<Vec<_>>();
            let items = items
                .into_iter()
                .map(|(value, op)| Ok((py_value(py, value)?, op)))
                .collect::<PyResult<Vec<_>>>()?;
            fn recheck(builder: &mut Builder<'_>, key: &Value) -> Result<bool> {
                match key {
                    Value::Tuple(items) => {
                        for item in items {
                            if !recheck(builder, item)? {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    }
                    Value::Expr(_) | Value::Function(_) => {
                        export::Builder::native_key(builder, key)
                    }
                    _ => Ok(true),
                }
            }
            for key in &unmarked {
                if !recheck(self, key).map_err(|e| crate::native::error(py, e))? {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "cannot publish a set key with an overridden hash",
                    ));
                }
            }
            for (object, operation) in &items {
                if let Some(expected) = operation {
                    let Some((_, actual)) = crate::native::fast::cached_hash(object)? else {
                        return Err(pyo3::exceptions::PyTypeError::new_err(
                            "cannot publish a set key without a native integer hash cache",
                        ));
                    };
                    if actual.sympy != expected.sympy
                        || actual.cached_hash_field != expected.cached_hash_field
                    {
                        return Err(pyo3::exceptions::PyTypeError::new_err(
                            "cannot publish a set key with an overridden hash",
                        ));
                    }
                }
            }
            let mut hashes = std::collections::HashMap::<isize, bool>::new();
            for (object, operation) in &items {
                let cached = operation.is_some();
                let hash = object.hash()?;
                if let Some(previous) = hashes.insert(hash, cached)
                    && (cached || previous)
                {
                    return Err(pyo3::exceptions::PyTypeError::new_err(
                        "cannot publish colliding cached set keys",
                    ));
                }
            }
            for (object, _) in items {
                set.add(object)?;
            }
            Ok(())
        })()
        .map_err(py_err)
    }
    fn list(&mut self) -> Result<Arc<dyn list::HostList>> {
        let object = PyList::empty(self.0).into_any().unbind();
        Ok(Arc::new(HostedList(Pinned(ManuallyDrop::new(object)))))
    }
    fn dict(&mut self, flavor: dict::Flavor) -> Result<Arc<dyn dict::HostMap>> {
        let object = match flavor {
            dict::Flavor::Dict => PyDict::new(self.0).into_any(),
            dict::Flavor::OrderedDict => ordered_dict(self.0)
                .and_then(|t| t.call0())
                .map_err(py_err)?,
            dict::Flavor::DefaultDict => default_dict(self.0)
                .and_then(|t| t.call0())
                .map_err(py_err)?,
        };
        Ok(Arc::new(HostedMap(Pinned(ManuallyDrop::new(
            object.unbind(),
        )))))
    }
    fn set(
        &mut self,
        flavor: bela_native::object::set::Flavor,
        items: Option<Value>,
    ) -> Result<Arc<dyn bela_native::object::set::HostSet>> {
        let py = self.0;
        // The genuine builtin constructors (`PySet_New`/`PyFrozenSet_New`,
        // which run `set_update_internal`), never the rebindable
        // `builtins.set`/`builtins.frozenset`.
        let iterable = match items {
            Some(items) => Some(py_value(py, items).map_err(py_err)?),
            None => None,
        };
        let raw = iterable
            .as_ref()
            .map_or(std::ptr::null_mut(), |i| i.as_ptr());
        // SAFETY: attached; `raw` is null or a live object; a new reference
        // or null with an exception set comes back.
        let object = unsafe {
            let made = match flavor {
                bela_native::object::set::Flavor::Set => pyo3::ffi::PySet_New(raw),
                bela_native::object::set::Flavor::FrozenSet => pyo3::ffi::PyFrozenSet_New(raw),
            };
            Bound::from_owned_ptr_or_err(py, made)
        }
        .map_err(py_err)?;
        Ok(Arc::new(HostedSet(Pinned(ManuallyDrop::new(
            object.unbind(),
        )))))
    }
    fn instance(
        &mut self,
        spec: &'static ClassSpec,
        class: &bela_native::class_identity::Class,
    ) -> Result<Arc<dyn bela_native::object::instance::HostView>> {
        let py = self.0;
        let cls = match class.original() {
            Some(original) => super::convert::foreign(py, original),
            None => super::classes::get(py, spec.key).map_err(py_err)?,
        }
        .ok_or_else(|| {
            NativeError::from(bela_core::Error::Type(format!(
                "no Python class registered for {}",
                spec.key
            )))
        })?;
        // `object.__new__(cls)` (`dict.__new__`/`list.__new__` for a builtin
        // subclass): no `__init__`, no user `__new__`.
        // The genuine allocators (type objects, not the rebindable
        // `builtins` names).
        let allocator = match bela_native::object::class::layout(spec) {
            bela_native::object::class::Layout::DictSubclass => py.get_type::<PyDict>(),
            bela_native::object::class::Layout::ListSubclass => py.get_type::<PyList>(),
            _ => py.get_type::<PyAny>(),
        };
        let view = allocator.call_method1("__new__", (cls,)).map_err(py_err)?;
        Ok(Arc::new(HostedView(Pinned(ManuallyDrop::new(
            view.unbind(),
        )))))
    }
    fn basic_instance(
        &mut self,
        spec: &'static ClassSpec,
        class: &bela_native::class_identity::Class,
        node: bela_core::Expr,
    ) -> Result<Arc<dyn bela_native::object::instance::HostView>> {
        let py = self.0;
        let cls = match class.original() {
            Some(original) => super::convert::foreign(py, original),
            None => super::classes::get(py, spec.key)
                .map_err(py_err)?
                .or(super::classes::get(py, spec.name).map_err(py_err)?),
        }
        .ok_or_else(|| {
            NativeError::from(bela_core::Error::Type(format!(
                "no Python class registered for {}",
                spec.key
            )))
        })?;
        let cls = cls
            .cast_into::<pyo3::types::PyType>()
            .map_err(|e| py_err(e.into()))?;
        // Preserve the existing node, including atomic subclass keys. Its
        // public args need not contain all representation metadata.
        let view = crate::wrappers::new_instance_raw(py, &cls, node.clone()).map_err(py_err)?;
        let args = pyo3::types::PyTuple::new(py, node.args().iter().cloned().map(crate::Out))
            .map_err(py_err)?;
        crate::core::basic::source_slots::source_writes(&cls, &view, &args).map_err(py_err)?;
        Ok(Arc::new(HostedView(Pinned(ManuallyDrop::new(
            view.unbind(),
        )))))
    }
    fn basic_instance_args(
        &mut self,
        spec: &'static ClassSpec,
        class: &bela_native::class_identity::Class,
        values: Vec<Value>,
    ) -> Result<Arc<dyn bela_native::object::instance::HostView>> {
        let py = self.0;
        let cls = match class.original() {
            Some(original) => super::convert::foreign(py, original),
            None => super::classes::get(py, spec.key)
                .map_err(py_err)?
                .or(super::classes::get(py, spec.name).map_err(py_err)?),
        }
        .ok_or_else(|| {
            NativeError::from(bela_core::Error::Type(format!(
                "no Python class registered for {}",
                spec.key
            )))
        })?;
        // `Basic.__new__(cls, *args)` through the internal allocator (not the
        // rebindable `Basic.__new__`): the class's own `__new__` and
        // `__init__` do not run (representation, not construction). Non-Basic
        // arguments are passed as the exact values (A7.3b).
        let mut args = Vec::new();
        for arg in values {
            args.push(py_value(py, arg).map_err(py_err)?);
        }
        let cls = cls
            .cast_into::<pyo3::types::PyType>()
            .map_err(|e| py_err(e.into()))?;
        let args = pyo3::types::PyTuple::new(py, args).map_err(py_err)?;
        let view = crate::core::basic::basic_new_from(&cls, &args).map_err(py_err)?;
        Ok(Arc::new(HostedView(Pinned(ManuallyDrop::new(
            view.unbind(),
        )))))
    }
    fn tuple_instance(
        &mut self,
        spec: &'static ClassSpec,
        class: &bela_native::class_identity::Class,
        items: Vec<Value>,
    ) -> Result<Arc<dyn bela_native::object::instance::HostView>> {
        let py = self.0;
        let cls = match class.original() {
            Some(original) => super::convert::foreign(py, original),
            None => super::classes::get(py, spec.key).map_err(py_err)?,
        }
        .ok_or_else(|| {
            NativeError::from(bela_core::Error::Type(format!(
                "no Python class registered for {}",
                spec.key
            )))
        })?;
        // `tuple.__new__(cls, items)` through the genuine type object: no
        // class `__new__` (a namedtuple's or the subclass's), no `__init__`
        // (contract A7.3c).
        let mut values = Vec::with_capacity(items.len());
        for item in items {
            values.push(py_value(py, item).map_err(py_err)?);
        }
        let items = pyo3::types::PyTuple::new(py, values).map_err(py_err)?;
        let view = py
            .get_type::<pyo3::types::PyTuple>()
            .call_method1("__new__", (cls, items))
            .map_err(py_err)?;
        Ok(Arc::new(HostedView(Pinned(ManuallyDrop::new(
            view.unbind(),
        )))))
    }
    fn install_dict(
        &mut self,
        view: &Arc<dyn bela_native::object::instance::HostView>,
        dict: &Value,
    ) -> Result<()> {
        let py = self.0;
        let (Some(view), Some(dict)) = (
            super::convert::foreign(py, &view.object()?),
            super::convert::foreign(py, dict),
        ) else {
            return Err(bela_core::Error::Type("candidate objects expected".into()).into());
        };
        py.import("builtins")
            .and_then(|b| {
                b.getattr("object")?
                    .call_method1("__setattr__", (view, "__dict__", dict))
            })
            .map(drop)
            .map_err(py_err)
    }
    fn builtin_dict(
        &mut self,
        view: &Arc<dyn bela_native::object::instance::HostView>,
    ) -> Result<Arc<dyn dict::HostMap>> {
        let object = super::convert::foreign(self.0, &view.object()?)
            .ok_or_else(|| NativeError::from(bela_core::Error::Type("a candidate view".into())))?;
        Ok(Arc::new(BuiltinPart(
            Pinned(ManuallyDrop::new(object.unbind())),
            false,
        )))
    }
    fn builtin_list(
        &mut self,
        view: &Arc<dyn bela_native::object::instance::HostView>,
    ) -> Result<Arc<dyn list::HostList>> {
        let object = super::convert::foreign(self.0, &view.object()?)
            .ok_or_else(|| NativeError::from(bela_core::Error::Type("a candidate view".into())))?;
        Ok(Arc::new(BuiltinPart(
            Pinned(ManuallyDrop::new(object.unbind())),
            true,
        )))
    }
    fn install_items(
        &mut self,
        view: &Arc<dyn bela_native::object::instance::HostView>,
        items: Value,
    ) -> Result<()> {
        let py = self.0;
        let Some(view) = super::convert::foreign(py, &view.object()?) else {
            return Err(bela_core::Error::Type("candidate objects expected".into()).into());
        };
        let builtins = py.import("builtins").map_err(py_err)?;
        match items {
            Value::Dict(items) => {
                let set = builtins
                    .getattr("dict")
                    .and_then(|d| d.getattr("__setitem__"))
                    .map_err(py_err)?;
                for (k, v) in items {
                    let (k, v) = (py_value(py, k), py_value(py, v));
                    set.call1((&view, k.map_err(py_err)?, v.map_err(py_err)?))
                        .map_err(py_err)?;
                }
            }
            Value::List(items) => {
                let append = builtins
                    .getattr("list")
                    .and_then(|l| l.getattr("append"))
                    .map_err(py_err)?;
                for v in items {
                    append
                        .call1((&view, py_value(py, v).map_err(py_err)?))
                        .map_err(py_err)?;
                }
            }
            _ => return Err(bela_core::Error::Type("items expected".into()).into()),
        }
        Ok(())
    }
    fn install_slots(
        &mut self,
        view: &Arc<dyn bela_native::object::instance::HostView>,
        slots: &[(&'static str, Value)],
    ) -> Result<()> {
        let py = self.0;
        let Some(view) = super::convert::foreign(py, &view.object()?) else {
            return Err(bela_core::Error::Type("candidate objects expected".into()).into());
        };
        // Physical transfer, not attribute assignment: each slot's genuine
        // member descriptor, found in the class namespaces along the type's
        // own MRO (`type`'s getsets, so no metaclass hook runs), written by
        // `member_descriptor.__set__`. A replaced descriptor (a property, any
        // other object) is refused before any value is written, so no user
        // code ever sees the candidate.
        let install = || -> PyResult<()> {
            let type_dict = py.get_type::<pyo3::types::PyType>().getattr("__dict__")?;
            let mro_getter = type_dict.get_item("__mro__")?;
            let dict_getter = type_dict.get_item("__dict__")?;
            let member = type_dict.get_item("__basicsize__")?.get_type();
            let cls = view.get_type();
            let mro = mro_getter.call_method1("__get__", (&cls,))?;
            let mut descriptors = Vec::with_capacity(slots.len());
            for (name, _) in slots {
                let mut found = None;
                for klass in mro.try_iter()? {
                    let namespace = dict_getter.call_method1("__get__", (klass?,))?;
                    let d = namespace.call_method1("get", (*name,))?;
                    if !d.is_none() {
                        found = Some(d);
                        break;
                    }
                }
                match found {
                    Some(d) if d.get_type().is(&member) => descriptors.push(d),
                    _ => {
                        return Err(pyo3::exceptions::PyTypeError::new_err(format!(
                            "cannot install slot '{name}' of a native '{}': its member \
                             descriptor was replaced",
                            cls.name()?
                        )));
                    }
                }
            }
            for ((_, value), d) in slots.iter().zip(descriptors) {
                let value = py_value(py, value.clone())?;
                member.getattr("__set__")?.call1((d, &view, value))?;
            }
            Ok(())
        };
        install().map_err(py_err)
    }
    fn publish(&mut self, node: &bela_native::shared::SharedObject, object: &Value) {
        // Immutable functions/methods use a weak projection cache, not adoption
        // as runtime-authoritative mutable instances. No entry before commit.
        if let Some(weakref) = self.1.remove(&node.identity()) {
            super::function_views::publish(self.0, node, weakref);
            return;
        }
        // Infallible bookkeeping under the commit's node locks (A2.3): the
        // registry lock is taken after node locks, never before.
        if let Some(o) = super::convert::foreign(self.0, object) {
            register_handle(o.as_ptr() as usize, node);
            // Publish the immutable node's view only after the export commits;
            // private candidates must never enter the wrapper cache early.
            crate::wrappers::remember(&o);
        }
    }
}
