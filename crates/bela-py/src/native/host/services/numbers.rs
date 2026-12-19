//! Numbers host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn allocate_expression_class(
            &self,
            class: &Value,
            expression: &bela_core::Expr,
        ) -> Result<Value, NativeError> {
            let class = self.obj(class)?;
            let class = class
                .cast::<pyo3::types::PyType>()
                .map_err(|e| py_err(e.into()))?;
            // new_instance writes the Base payload directly: prove the
            // receiver layout before entering that allocation primitive.
            if !class
                .is_subclass(&self.py.get_type::<crate::PyExpr>())
                .map_err(py_err)?
            {
                return Err(NativeError::Core(bela_core::Error::Type(
                    "expression class must derive from Basic".into(),
                )));
            }
            let value = crate::wrappers::new_instance(self.py, class, expression.clone())
                .map_err(py_err)?;
            Ok(Value::Foreign(std::sync::Arc::new(super::convert::PyObj(
                value.unbind(),
            ))))
        }

        fn exact_integer(&self, value: &Value) -> Result<Option<bela_core::Integer>, NativeError> {
            match value {
                Value::Int(n) => Ok(Some(n.clone())),
                _ => crate::core::exact_integer(&self.obj(value)?).map_err(py_err),
            }
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn int_optional(&self, v: &Value) -> Result<Option<Integer>, NativeError> {
            conversion::int_optional(self, v)
        }

        fn int(&self, v: &Value) -> Result<Integer, NativeError> {
            conversion::int(self, v)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn primitive_scalar(&self, value: &Value) -> Result<Option<Value>, NativeError> {
            if !matches!(value, Value::Foreign(_)) {
                return bela_native::Host::primitive_scalar(&bela_native::NativeHost, value);
            }
            let object = self.obj(value)?;
            if object.is_exact_instance_of::<pyo3::types::PyInt>()
                || object.is_exact_instance_of::<pyo3::types::PyBool>()
                || object.is_exact_instance_of::<pyo3::types::PyFloat>()
            {
                return super::convert::to_value(&object).map(Some).map_err(py_err);
            }
            Ok(None)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn numeric_payload(&self, value: &Value) -> Result<Option<Value>, NativeError> {
            let object = self.obj(value)?;
            if let Ok(number) = object.cast::<pyo3::types::PyFloat>() {
                return Ok(Some(Value::Float(number.value())));
            }
            if object.is_instance_of::<pyo3::types::PyInt>() {
                return object
                    .extract::<num_bigint::BigInt>()
                    .map(|n| Some(Value::Int(n.into())))
                    .map_err(py_err);
            }
            Ok(None)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn supports_index(&self, value: &Value) -> Result<bool, NativeError> {
            let object = self.obj(value)?;
            // SAFETY: a live Python object; this only examines its number slot.
            Ok(unsafe { pyo3::ffi::PyIndex_Check(object.as_ptr()) } != 0)
        }

        fn index_integer(&self, value: &Value) -> Result<bela_core::Integer, NativeError> {
            conversion::index_integer(self, value)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn is_builtin(&self, v: &Value, name: &str) -> bool {
            inspection::is_builtin(self, v, name)
        }

        fn float_value(&self, value: f64) -> Result<Value, NativeError> {
            Ok(super::free_groups::raw(
                pyo3::types::PyFloat::new(self.py, value).into_any(),
            ))
        }

        fn float(&self, v: &Value) -> Result<f64, NativeError> {
            conversion::float(self, v)
        }

        fn lt(&self, a: &Expr, b: &Expr) -> Result<bool, NativeError> {
            operators::lt(self, a, b)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn primitive_complex(&self, value: &Value) -> bela_native::Result<Option<(f64, f64)>> {
            let object = self.obj(value)?;
            Ok(object
                .cast_exact::<pyo3::types::PyComplex>()
                .ok()
                .map(|number| (number.real(), number.imag())))
        }
    };
}

pub(in super::super) use methods_6;
