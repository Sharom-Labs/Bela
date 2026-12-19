//! Errors host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn closure_cell_value(&self, cell: &Value) -> Result<Option<Value>, NativeError> {
            let cell = self.obj(cell)?;
            // CellType is immutable and supplied by the lexical adapter. Its
            // descriptor is available through abi3, unlike PyCell_Get/Check.
            match cell.getattr(pyo3::intern!(self.py, "cell_contents")) {
                Ok(value) => Ok(Some(super::free_groups::raw(value))),
                Err(error) if error.is_instance_of::<pyo3::exceptions::PyValueError>(self.py) => {
                    Ok(None)
                }
                Err(error) => Err(py_err(error)),
            }
        }

        fn warning(
            &self,
            module: &str,
            category: &str,
            message: &str,
            stacklevel: usize,
        ) -> Result<(), NativeError> {
            let category = self
                .py
                .import(module)
                .and_then(|m| m.getattr(category))
                .map_err(py_err)?;
            let instance = category.call1((message,)).map_err(py_err)?;
            let kwargs = pyo3::types::PyDict::new(self.py);
            kwargs.set_item("stacklevel", stacklevel).map_err(py_err)?;
            self.py
                .import("warnings")
                .and_then(|m| m.getattr("warn"))
                .and_then(|f| f.call((instance,), Some(&kwargs)))
                .map_err(py_err)?;
            Ok(())
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn is_stop_iteration(&self, error: &NativeError) -> bool {
            super::error(self.py, error.clone())
                .is_instance_of::<pyo3::exceptions::PyStopIteration>(self.py)
        }

        fn runtime_error_with_cause(
            &self,
            message: &str,
            cause: NativeError,
        ) -> Result<NativeError, NativeError> {
            let cause = super::error(self.py, cause);
            let error = pyo3::exceptions::PyRuntimeError::new_err(message.to_owned());
            error.set_cause(self.py, Some(cause.clone_ref(self.py)));
            error
                .value(self.py)
                .setattr("__context__", cause.value(self.py))
                .map_err(py_err)?;
            Ok(py_err(error))
        }

        fn is_unification_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<crate::polys::errors::UnificationFailed>(self.py)
            } else {
                bela_native::NativeHost.is_unification_error(error)
            }
        }

        fn key_error(&self, key: Value) -> bela_native::Result<NativeError> {
            let key = super::convert::to_py(self.py, key, None).map_err(py_err)?;
            Ok(py_err(pyo3::exceptions::PyKeyError::new_err((
                key.unbind(),
            ))))
        }

        fn is_key_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyKeyError>(self.py)
            } else {
                bela_native::NativeHost.is_key_error(error)
            }
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn is_value_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyValueError>(self.py)
            } else {
                bela_native::NativeHost.is_value_error(error)
            }
        }

        fn is_index_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyIndexError>(self.py)
            } else {
                bela_native::NativeHost.is_index_error(error)
            }
        }

        fn is_type_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyTypeError>(self.py)
            } else {
                bela_native::NativeHost.is_type_error(error)
            }
        }

        fn exception_first_string_arg(
            &self,
            error: &NativeError,
        ) -> Result<Option<String>, NativeError> {
            if let NativeError::Core(bela_core::Error::Foreign(error)) = error {
                let error = crate::foreign_errors::restore(error);
                let args = error.value(self.py).getattr("args").map_err(py_err)?;
                let args = args
                    .cast::<pyo3::types::PyTuple>()
                    .map_err(|e| py_err(e.into()))?;
                Ok(match args.get_item(0) {
                    Ok(value) => value
                        .cast::<pyo3::types::PyString>()
                        .ok()
                        .and_then(|s| s.to_str().ok().map(str::to_owned)),
                    Err(_) => None,
                })
            } else {
                bela_native::NativeHost.exception_first_string_arg(error)
            }
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn is_attribute_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyAttributeError>(self.py)
            } else {
                bela_native::NativeHost.is_attribute_error(error)
            }
        }

        fn exception_matches(
            &self,
            error: &NativeError,
            class: &Value,
        ) -> Result<bool, NativeError> {
            let class = self.obj(class)?;
            // CPython checks every item of an except tuple before matching any
            // item; neither tuple subclass iteration nor __instancecheck__ runs.
            let valid = if let Ok(classes) = class.cast::<pyo3::types::PyTuple>() {
                classes
                    .iter()
                    .all(|class| unsafe { pyo3::ffi::PyExceptionClass_Check(class.as_ptr()) != 0 })
            } else {
                unsafe { pyo3::ffi::PyExceptionClass_Check(class.as_ptr()) != 0 }
            };
            if !valid {
                return Err(Error::Type(
                    "catching classes that do not inherit from BaseException is not allowed".into(),
                )
                .into());
            }
            Ok(crate::native::error(self.py, error.clone()).is_instance(self.py, &class))
        }

        fn is_coercion_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e).is_instance_of::<crate::CoercionFailed>(self.py)
            } else {
                bela_native::NativeHost.is_coercion_error(error)
            }
        }

        fn is_notimplemented_error(&self, error: &NativeError) -> bool {
            if let NativeError::Core(bela_core::Error::Foreign(e)) = error {
                crate::foreign_errors::restore(e)
                    .is_instance_of::<pyo3::exceptions::PyNotImplementedError>(self.py)
            } else {
                bela_native::NativeHost.is_notimplemented_error(error)
            }
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn ignoring_deprecations(
            &self,
            body: &mut dyn FnMut() -> Result<Value, NativeError>,
        ) -> Result<Value, NativeError> {
            // PRIVATE_FUNCTIONS: metadata-only warning scope for live protocol
            // callbacks; no default mathematical implementation is called here.
            let warnings = self.py.import("warnings").map_err(py_err)?;
            let scope = warnings.call_method0("catch_warnings").map_err(py_err)?;
            scope.call_method0("__enter__").map_err(py_err)?;
            let result = (|| {
                let category = self
                    .py
                    .import("sympy_bela.utilities.exceptions")
                    .and_then(|m| m.getattr("SymPyDeprecationWarning"))
                    .map_err(py_err)?;
                warnings
                    .call_method1("simplefilter", ("ignore", category))
                    .map_err(py_err)?;
                body()
            })();
            scope
                .call_method1("__exit__", (self.py.None(), self.py.None(), self.py.None()))
                .map_err(py_err)?;
            result
        }

        fn deprecation_warning(
            &self,
            message: &str,
            since: &str,
            target: &str,
            stacklevel: i64,
        ) -> Result<(), NativeError> {
            runtime::deprecation_warning(self, message, since, target, stacklevel)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn error_value(&self, e: NativeError) -> Result<Value, NativeError> {
            runtime::error_value(self, e)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn binary_type_error(
            &self,
            op: &str,
            a: &Value,
            b: &Value,
        ) -> Result<Option<String>, NativeError> {
            operators::binary_type_error(self, op, a, b)
        }
    };
}

pub(in super::super) use methods_6;
