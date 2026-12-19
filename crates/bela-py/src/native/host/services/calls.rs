//! Calls host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn execute_object_program(
            &self,
            c: &bela_native::Ctx<'_>,
            program: &'static bela_native::object::program::Program,
            args: &[Value],
        ) -> Result<Option<Value>, NativeError> {
            self::object_program::run(self, c, program, args).map(Some)
        }

        fn construct_native_program(
            &self,
            c: &bela_native::Ctx<'_>,
            class: &Value,
            expected: &'static bela_native::Op,
            program: &'static bela_native::Op,
            args: &[Value],
            kwargs: &[(String, Value)],
        ) -> Result<Option<Value>, NativeError> {
            construction::run(self, c, class, expected, program, args, kwargs)
        }

        fn call_object(&self, function: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
            dispatch::call_object(self, function, args)
        }

        fn call_expanded(
            &self,
            function: &Value,
            prefix: Vec<Value>,
            args: &Value,
            kwargs: &Value,
        ) -> Result<Option<Value>, NativeError> {
            let call = self
                .py
                .import("sympy_bela._runtime")
                .and_then(|module| module.getattr("_call_expanded"))
                .map_err(py_err)?;
            let result = call
                .call1((
                    self.obj(function)?,
                    self.obj(&Value::Tuple(prefix))?,
                    self.obj(args)?,
                    self.obj(kwargs)?,
                ))
                .map_err(py_err)?;
            Ok(Some(super::free_groups::raw(result)))
        }

        fn call_object_kw(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_object_kw(self, function, args, kwargs)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn builtin_function(&self, v: &Value) -> Option<bela_core::Func> {
            inspection::builtin_function(self, v)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn func_name(&self, v: &Value) -> String {
            inspection::func_name(self, v)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn get_method(&self, v: &Value, name: &str) -> Result<Value, NativeError> {
            dispatch::get_method(self, v, name)
        }

        fn call_kw(
            &self,
            f: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_kw(self, f, args, kwargs)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn call_kw_preserving(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_kw_preserving(self, function, args, kwargs)
        }

        fn call_kw_source_frame(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_kw_source_frame(self, function, args, kwargs)
        }

        fn call_with_frame_local(
            &self,
            function: &Value,
            arg: Value,
            local: &Value,
        ) -> Result<Value, NativeError> {
            static FRAME: pyo3::sync::PyOnceLock<Py<PyAny>> = pyo3::sync::PyOnceLock::new();
            let invoke = FRAME
                .get_or_try_init(self.py, || -> PyResult<Py<PyAny>> {
                    let module = pyo3::types::PyModule::from_code(
                        self.py,
                        c"def invoke(function, local, arg):\n    return function(arg)\n",
                        c"<native source call>",
                        c"_native_source_frame_local",
                    )?;
                    Ok(module.getattr("invoke")?.unbind())
                })
                .map_err(py_err)?;
            invoke
                .bind(self.py)
                .call1((self.obj(function)?, self.obj(local)?, self.obj(&arg)?))
                .map(super::free_groups::raw)
                .map_err(py_err)
        }

        fn call_method_preserving(
            &self,
            v: &Value,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_method_preserving(self, v, name, args, kwargs)
        }

        fn call_method(
            &self,
            v: &Value,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_method(self, v, name, args, kwargs)
        }

        fn call_method_verbatim(&self, v: &Value, name: &str) -> Result<Value, NativeError> {
            dispatch::call_method_verbatim(self, v, name)
        }

        fn is_callable(&self, v: &Value) -> bool {
            inspection::is_callable(self, v)
        }

        fn is_function(&self, f: &Value) -> bool {
            inspection::is_function(self, f)
        }

        fn callable_parameters(
            &self,
            f: &Value,
        ) -> Result<Option<bela_native::ParamSpec>, NativeError> {
            dispatch::callable_parameters(self, f)
        }

        fn call(&self, f: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
            dispatch::call(self, f, args)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn function_reference(
            &self,
            v: &Value,
        ) -> Result<Option<bela_core::raw::FunctionRef>, NativeError> {
            if !matches!(v, Value::Foreign(_)) {
                return bela_native::NativeHost.function_reference(v);
            }
            crate::core::sympify::function_class::function_ref(&self.obj(v)?).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn call_operation(
            &self,
            c: &bela_native::Ctx<'_>,
            op: &'static bela_native::Op,
            args: Vec<Value>,
        ) -> Result<Value, NativeError> {
            let args = args
                .into_iter()
                .map(|value| {
                    let object = super::value_to_py(self.py, value, None)?;
                    super::convert::argument(op, &object)
                })
                .collect::<PyResult<Vec<_>>>()
                .map_err(py_err)?;
            let args = bela_native::bind(op, args, std::iter::empty::<(&str, Value)>())?;
            op.run(c, &args)
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        fn native_bound_operation(
            &self,
            function: &Value,
        ) -> Result<Option<(&'static str, Value)>, NativeError> {
            Ok(super::bound_operation(&self.obj(function)?)
                .map(|(name, receiver)| (name, super::free_groups::raw(receiver))))
        }

        fn native_function(&self, function: &Value) -> Option<&'static bela_native::Op> {
            super::native_function(&self.obj(function).ok()?)
        }

        fn call_native_callback(
            &self,
            f: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_native_callback(self, f, args, kwargs)
        }

        fn call_native_view(&self, f: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
            dispatch::call_native_view(self, f, args)
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        fn call_function(
            &self,
            module: &str,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value, NativeError> {
            dispatch::call_function(self, module, name, args, kwargs)
        }
    };
}

pub(in super::super) use methods_8;
