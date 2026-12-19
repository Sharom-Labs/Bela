use super::*;

#[derive(Debug)]
pub(super) struct HostedView(pub(super) Pinned);
impl HostedView {
    fn run<T>(&self, f: impl FnOnce(&Bound<'_, PyAny>) -> PyResult<T>) -> Result<T> {
        leased(|py| f(&self.0.bind(py)))
    }
}
impl bela_native::object::instance::HostView for HostedView {
    fn object(&self) -> Result<Value> {
        leased(|py| Ok(raw(self.0.bind(py))))
    }
    fn gc_object(&self) -> Option<&(dyn std::any::Any + Send + Sync)> {
        let object: &Py<PyAny> = &self.0.0;
        Some(object)
    }
    fn class(&self) -> Result<bela_native::class_identity::Class> {
        self.run(|o| super::class_identity::capture(o.get_type().as_any()))
    }
    fn run_bound_operation(
        &self,
        op: &bela_native::Op,
        args: &bela_native::Args,
    ) -> Result<Option<Value>> {
        // Preserve the native error instead of turning it into a PyErr and
        // back into Foreign: the C adapter needs its exact exception class.
        self.run(|o| {
            let host = super::PyHost::new(o.py());
            let c = bela_native::Ctx::new(crate::ctx(), &host);
            let result = op.run(&c, args);
            if result.is_ok() {
                crate::take_callback_error()?;
            }
            Ok(result
                .and_then(|value| {
                    if op.retain_runtime_result {
                        Ok(value)
                    } else {
                        native_result(o.py(), value).map_err(super::py_err)
                    }
                })
                .map(Some))
        })?
    }
    fn invoke(&self, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> Result<Value> {
        self.run(|o| {
            let py = o.py();
            let args = args
                .into_iter()
                .map(|value| py_value(py, value))
                .collect::<PyResult<Vec<_>>>()?;
            let kwargs_object = PyDict::new(py);
            for (name, value) in kwargs {
                kwargs_object.set_item(name, py_value(py, value)?)?;
            }
            out(o.call(pyo3::types::PyTuple::new(py, args)?, Some(&kwargs_object))?)
        })
    }
    fn hash_key(&self) -> Result<i64> {
        self.run(|object| object.hash().map(|hash| hash as i64))
    }
    fn get_attr(&self, name: &str) -> Result<Value> {
        self.run(|o| out(o.getattr(super::super::host::attribute_name(o.py(), name))?))
    }
    fn set_attr(&self, name: &str, value: Value) -> Result<()> {
        self.run(|o| {
            o.setattr(
                super::super::host::attribute_name(o.py(), name),
                py_value(o.py(), value)?,
            )
        })
    }
    fn del_attr(&self, name: &str) -> Result<()> {
        self.run(|o| o.delattr(super::super::host::attribute_name(o.py(), name)))
    }
    fn call_method(&self, name: &str, args: Vec<Value>) -> Result<Value> {
        self.run(|o| {
            let args = args
                .into_iter()
                .map(|a| py_value(o.py(), a))
                .collect::<PyResult<Vec<_>>>()?;
            out(o.call_method1(
                super::super::host::attribute_name(o.py(), name),
                pyo3::types::PyTuple::new(o.py(), args)?,
            )?)
        })
    }
    fn call_method_kw(
        &self,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        self.run(|o| {
            let py = o.py();
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            let kw = pyo3::types::PyDict::new(py);
            for (k, v) in kwargs {
                kw.set_item(k, py_value(py, v)?)?;
            }
            out(o.call_method(
                super::super::host::attribute_name(py, name),
                pyo3::types::PyTuple::new(py, args)?,
                Some(&kw),
            )?)
        })
    }
    fn get_item(&self, key: Value) -> Result<Value> {
        self.run(|o| out(o.get_item(py_value(o.py(), key)?)?))
    }
    fn set_item(&self, key: Value, value: Value) -> Result<()> {
        self.run(|o| o.set_item(py_value(o.py(), key)?, py_value(o.py(), value)?))
    }
    fn del_item(&self, key: Value) -> Result<()> {
        self.run(|o| o.del_item(py_value(o.py(), key)?))
    }
    fn contains(&self, key: Value) -> Result<bool> {
        self.run(|o| o.contains(py_value(o.py(), key)?))
    }
    fn len(&self) -> Result<usize> {
        self.run(|o| o.len())
    }
    fn repr(&self) -> Result<String> {
        self.run(|o| o.repr().map(|s| s.to_string()))
    }
    fn iterator(&self) -> Result<Value> {
        self.run(|o| Ok(runtime_iterator(o.try_iter()?.into_any())))
    }
    fn call_on_class(
        &self,
        module: &str,
        qualname: &str,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        let module = module
            .strip_prefix("sympy.")
            .map(|s| format!("sympy_bela.{s}"))
            .unwrap_or_else(|| module.into());
        self.run(|o| {
            let py = o.py();
            let mut class = py.import(module.as_str())?.into_any();
            for part in qualname.split('.') {
                class = class.getattr(part)?;
            }
            let mut all = vec![o.clone()];
            for a in args {
                all.push(py_value(py, a)?);
            }
            let kw = PyDict::new(py);
            for (k, v) in kwargs {
                kw.set_item(k, py_value(py, v)?)?;
            }
            out(class
                .getattr(name)?
                .call(pyo3::types::PyTuple::new(py, all)?, Some(&kw))?)
        })
    }
    fn call_super(
        &self,
        defined_in: &'static ClassSpec,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        self.run(|o| {
            let py = o.py();
            let class = super::classes::get(py, defined_in.name)?.ok_or_else(|| {
                pyo3::exceptions::PyTypeError::new_err(format!(
                    "no Python class registered for {}",
                    defined_in.key
                ))
            })?;
            let proxy = py.import("builtins")?.getattr("super")?.call1((class, o))?;
            let args = args
                .into_iter()
                .map(|a| py_value(py, a))
                .collect::<PyResult<Vec<_>>>()?;
            let kw = PyDict::new(py);
            for (k, v) in kwargs {
                kw.set_item(k, py_value(py, v)?)?;
            }
            out(proxy
                .getattr(name)?
                .call(pyo3::types::PyTuple::new(py, args)?, Some(&kw))?)
        })
    }
    fn node(&self) -> Result<Option<bela_core::Expr>> {
        self.run(|o| {
            Ok(match super::to_value(o)? {
                Value::Expr(e) => Some(e),
                _ => None,
            })
        })
    }
    fn copy(&self, deep: bool) -> Result<Value> {
        self.run(|o| {
            let copy = o.py().import("copy")?;
            out(copy.call_method1(if deep { "deepcopy" } else { "copy" }, (o,))?)
        })
    }
}

/// A runtime class object as a native class's namespace authority
/// (contract A7.7): class attributes read and written on the class itself
/// under the runtime lease.
#[derive(Debug)]
pub(super) struct HostedClass(pub(super) Pinned);
impl bela_native::object::class::HostClass for HostedClass {
    fn construct_program(
        &self,
        expected: &'static bela_native::Op,
        program: &'static bela_native::Op,
        args: &[Value],
        kwargs: &[(String, Value)],
    ) -> Result<Option<Value>> {
        leased(|py| {
            let host = super::PyHost::new(py);
            let context = bela_native::Ctx::new(crate::ctx(), &host);
            let result = context.host.construct_native_program(
                &context,
                &raw(self.0.bind(py)),
                expected,
                program,
                args,
                kwargs,
            );
            if result.is_ok() {
                crate::take_callback_error()?;
            }
            Ok(result.and_then(|value| {
                value
                    .map(|value| native_result(py, value).map_err(super::py_err))
                    .transpose()
            }))
        })?
    }

    fn string_result(&self, value: &Value, slot: &str) -> Result<Option<String>> {
        // Keep this a codec at the text-consumption boundary, not a change
        // to ordinary runtime results (whose object identity is observable).
        leased(|py| {
            let host = super::PyHost::new(py);
            let context = bela_native::Ctx::new(crate::ctx(), &host);
            Ok(context.string_value(value).map(Some).ok_or_else(|| {
                bela_core::Error::Type(format!(
                    "{slot} returned non-string (type {})",
                    context.host.type_name(value)
                ))
                .into()
            }))
        })?
    }
    fn get(&self, name: &str) -> Result<Option<Value>> {
        leased(|py| {
            let cls = self.0.bind(py);
            let found = py
                .import("inspect")?
                .call_method1("getattr_static", (&cls, name));
            match found {
                // A descriptor (a Python function, property) binds to an
                // instance; native callers resolve their own methods first
                // and do not bind runtime descriptors.
                Ok(raw) if raw.get_type().hasattr("__get__")? => Ok(None),
                Ok(_) => out(cls.getattr(name)?).map(Some),
                Err(e) if e.is_instance_of::<pyo3::exceptions::PyAttributeError>(py) => Ok(None),
                Err(e) => Err(e),
            }
        })
    }
    fn set(&self, name: &str, value: Value) -> Result<()> {
        leased(|py| self.0.bind(py).setattr(name, py_value(py, value)?))
    }
    fn del(&self, name: &str) -> Result<()> {
        leased(|py| self.0.bind(py).delattr(name))
    }
}
