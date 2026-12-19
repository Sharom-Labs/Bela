//! Arrays host services, expanded at the host declaration.

macro_rules! methods_1 {
    () => {
        fn has_array_constructor(&self, source: &Value) -> bool {
            let Ok(object) = self.obj(source) else {
                return true;
            };
            let Ok(module) = self.py.import("sympy_bela.tensor.array") else {
                return true;
            };
            ![
                "ImmutableDenseNDimArray",
                "ImmutableSparseNDimArray",
                "MutableDenseNDimArray",
                "MutableSparseNDimArray",
            ]
            .iter()
            .any(|name| {
                module
                    .getattr(*name)
                    .is_ok_and(|class| class.is(object.get_type()))
            })
        }

        fn array_member_override(&self, source: &Value, name: &str) -> bool {
            let Ok(object) = self.obj(source) else {
                return true;
            };
            let Ok(module) = self.py.import("sympy_bela.tensor.array") else {
                return true;
            };
            let Ok(mro) = object.get_type().getattr("__mro__") else {
                return true;
            };
            let Ok(classes) = mro.try_iter() else {
                return true;
            };
            for class in classes {
                let Ok(class) = class else {
                    return true;
                };
                let builtin = self.py.import("sympy_bela.core").is_ok_and(|core| {
                    ["Basic", "Expr"]
                        .iter()
                        .any(|n| core.getattr(*n).is_ok_and(|base| base.is(&class)))
                }) || [
                    "NDimArray",
                    "DenseNDimArray",
                    "SparseNDimArray",
                    "ImmutableDenseNDimArray",
                    "ImmutableSparseNDimArray",
                    "MutableDenseNDimArray",
                    "MutableSparseNDimArray",
                ]
                .iter()
                .any(|n| module.getattr(*n).is_ok_and(|base| base.is(&class)));
                let Ok(dict) = class.getattr("__dict__") else {
                    return true;
                };
                if dict.contains(name).unwrap_or(false) {
                    return !builtin;
                }
                if !builtin
                    && (dict.contains("__getattribute__").unwrap_or(false)
                        || dict.contains("__getattr__").unwrap_or(false))
                {
                    return true;
                }
            }
            false
        }

        fn method_caller(&self, name: &str, args: Vec<Value>) -> Result<Value, NativeError> {
            let mut call = vec![pyo3::types::PyString::new(self.py, name).into_any()];
            for arg in args {
                call.push(self.obj(&arg)?);
            }
            let f = self
                .py
                .import("operator")
                .and_then(|m| m.getattr("methodcaller"))
                .and_then(|f| f.call1(pyo3::types::PyTuple::new(self.py, call)?))
                .map_err(py_err)?;
            Ok(Value::Foreign(std::sync::Arc::new(super::convert::PyObj(
                f.unbind(),
            ))))
        }

        fn construct_array(
            &self,
            source: &Value,
            data: Value,
            shape: Value,
        ) -> Result<Value, NativeError> {
            let source = self.obj(source)?;
            let data = self.obj(&data)?;
            let shape = self.obj(&shape)?;
            let result = source.get_type().call1((data, shape)).map_err(py_err)?;
            Ok(Value::Foreign(std::sync::Arc::new(super::convert::PyObj(
                result.unbind(),
            ))))
        }

        fn mapping(&self, function: &Value, iterator: Value) -> Result<Value, NativeError> {
            let function = self.obj(function)?;
            let iterator = self.obj(&iterator)?;
            let result = self
                .py
                .import("builtins")
                .and_then(|b| b.getattr("map"))
                .and_then(|map| map.call1((function, iterator)))
                .map_err(py_err)?;
            Ok(Value::Foreign(std::sync::Arc::new(super::convert::PyObj(
                result.unbind(),
            ))))
        }

        fn array_callback(&self, function: &Value, args: Vec<Value>) -> Result<Value, NativeError> {
            dispatch::call_object(self, function, args)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn is_array_object(&self, v: &Value) -> bool {
            inspection::is_array_object(self, v)
        }
    };
}

pub(in super::super) use methods_2;
