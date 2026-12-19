//! Runtime host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn check_runtime_signals(&self) -> Result<(), NativeError> {
            self.py.check_signals().map_err(py_err)
        }

        fn module_names(&self, module: &str) -> Result<Vec<String>, NativeError> {
            let module = crate::naming::sympy_module_path(module);
            self.module(&module)
                .and_then(|m| m.dir()?.extract())
                .map_err(py_err)
        }

        fn module_value(
            &self,
            module: &str,
            name: &str,
            native: Value,
        ) -> Result<Value, NativeError> {
            self.binding(module, name, native)
                .map(super::free_groups::raw)
        }

        fn module_namespace_value(
            &self,
            module: &str,
            name: &str,
            _native: Value,
        ) -> Result<Value, NativeError> {
            let module = crate::naming::sympy_module_path(module);
            let module = self.module(&module).map_err(py_err)?;
            let Some(value) = module.dict().get_item(name).map_err(py_err)? else {
                let error =
                    pyo3::exceptions::PyNameError::new_err(format!("name '{name}' is not defined"));
                error.value(self.py).setattr("name", name).map_err(py_err)?;
                return Err(py_err(error));
            };
            Ok(super::free_groups::raw(value))
        }

        fn store_module_value(
            &self,
            module: &str,
            name: &str,
            value: Value,
        ) -> Result<(), NativeError> {
            let module = crate::naming::sympy_module_path(module);
            // STORE_GLOBAL writes the namespace, bypassing a module subclass's
            // __setattr__, just as the source setter does.
            self.module(&module)
                .map_err(py_err)?
                .dict()
                .set_item(name, self.obj(&value)?)
                .map_err(py_err)
        }

        fn module_truth_source(
            &self,
            module: &str,
            name: &str,
            default: bool,
        ) -> Result<std::sync::Arc<dyn Fn() -> bela_core::Result<bool> + Send + Sync>, NativeError>
        {
            let module = crate::naming::sympy_module_path(module);
            let module = self.module(&module).map_err(py_err)?;
            let weak = pyo3::types::PyWeakrefReference::new(&module)
                .map_err(py_err)?
                .unbind();
            let name = name.to_owned();
            Ok(std::sync::Arc::new(move || {
                crate::host_attach(|py| -> PyResult<bool> {
                    let module = weak.bind(py).call0()?;
                    if module.is_none() {
                        return Ok(default);
                    }
                    let module = module.cast::<pyo3::types::PyModule>()?;
                    let Some(value) = module.dict().get_item(&name)? else {
                        let error = pyo3::exceptions::PyNameError::new_err(format!(
                            "name '{name}' is not defined"
                        ));
                        error.value(py).setattr("name", &name)?;
                        return Err(error);
                    };
                    value.is_truthy()
                })
                .map_err(|error| py_err(error).into_core())
            }))
        }

        fn module_operation(&self, module: &str, name: &'static str) -> Result<Value, NativeError> {
            // Share the ordinary source-module cache and immutable name codec;
            // namespace readiness and the selected attribute stay live.
            let object = module_cache::resolve(self, module, true)
                .and_then(|m| m.getattr(self.name(name)))
                .map_err(py_err)?;
            if super::is_operation_function(&object, name) {
                Ok(Value::Builtin(name))
            } else {
                Ok(super::free_groups::raw(object))
            }
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn cpython_minor(&self) -> u8 {
            self.py.version_info().minor
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {};
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn clear_cache(&self) -> Result<(), NativeError> {
            runtime::clear_cache(self)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn type_name(&self, v: &Value) -> String {
            inspection::type_name(self, v)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn global_assumptions(&self) -> Result<Vec<Expr>, NativeError> {
            runtime::global_assumptions(self)
        }
    };
}

pub(in super::super) use methods_5;
