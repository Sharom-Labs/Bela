//! Expressions host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn is_expression(&self, value: &Value) -> Result<bool, NativeError> {
            inspection::is_expression(self, value)
        }

        fn constructor_postprocessors_active(&self) -> bool {
            crate::core::basic::postprocess_active(self.py)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn readonly_expression_tuple(
            &self,
            value: &Value,
        ) -> Result<Option<Vec<Expr>>, NativeError> {
            let Some(object) = foreign(self.py, value) else {
                return bela_native::NativeHost.readonly_expression_tuple(value);
            };
            let Ok(tuple) = object.cast_exact::<pyo3::types::PyTuple>() else {
                return Ok(None);
            };
            let mut expressions = Vec::with_capacity(tuple.len());
            for item in tuple.iter() {
                let Ok(view) = item.cast::<crate::PyExpr>() else {
                    return Ok(None);
                };
                let Some(expression) = view.get().inner.get() else {
                    // Never force a lazy builder as a speculative proof.
                    return Ok(None);
                };
                if crate::node_state::stateful(expression) {
                    return Ok(None);
                }
                // operand() is exactly this clone for a stateless payload.
                // No class registry access, imports, coercion or user calls.
                expressions.push(expression.clone());
            }
            Ok(Some(expressions))
        }
        fn expression_root_class(&self) -> Option<Value> {
            Some(super::free_groups::raw(
                self.py.get_type::<crate::PyExpr>().into_any(),
            ))
        }

        fn native_expression(&self, value: &Value) -> Result<Option<Expr>, NativeError> {
            if let Value::Expr(expression) = value {
                return Ok(Some(expression.clone()));
            }
            Ok(foreign(self.py, value)
                .and_then(|object| object.cast::<crate::PyExpr>().ok().map(crate::operand)))
        }

        fn operand_expression(
            &self,
            _core: &Context,
            value: &Value,
        ) -> Result<Option<Expr>, NativeError> {
            crate::convert(&self.obj(value)?).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn primitive_value(&self, value: &Value) -> Result<Option<Value>, NativeError> {
            if !matches!(value, Value::Foreign(_)) {
                return Ok(Some(value.clone()));
            }
            let object = self.obj(value)?;
            if object.is_exact_instance_of::<pyo3::types::PyString>() {
                return object
                    .extract::<String>()
                    .map(|text| Some(Value::str(&text)))
                    .map_err(py_err);
            }
            if object.is_none()
                || object.is_exact_instance_of::<pyo3::types::PyBool>()
                || object.is_exact_instance_of::<pyo3::types::PyInt>()
                || object.is_exact_instance_of::<pyo3::types::PyFloat>()
                || object.is_exact_instance_of::<pyo3::types::PyList>()
                || object.is_exact_instance_of::<pyo3::types::PySlice>()
            {
                return super::convert::to_value(&object).map(Some).map_err(py_err);
            }
            // Containers of runtime values (including classes) must not be
            // sympified into a symbolic FiniteSet/Tuple. This is data encoding,
            // shared by kernels that consume primitive collection shapes.
            if object.is_instance_of::<pyo3::types::PySet>()
                || object.is_instance_of::<pyo3::types::PyFrozenSet>()
                || object.is_instance_of::<pyo3::types::PyTuple>()
            {
                let items = object
                    .try_iter()
                    .map_err(py_err)?
                    .map(|v| super::convert::to_value(&v.map_err(py_err)?).map_err(py_err))
                    .collect::<Result<Vec<_>, NativeError>>()?;
                return Ok(Some(if object.is_instance_of::<pyo3::types::PyTuple>() {
                    Value::Tuple(items)
                } else if object.is_instance_of::<pyo3::types::PySet>() {
                    Value::Set(items)
                } else {
                    Value::FrozenSet(items)
                }));
            }
            Ok(None)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn cached_expression(&self, expression: &Expr) -> Result<Option<Value>, NativeError> {
            Ok(crate::wrappers::cached(self.py, expression)
                .map(|value| super::convert::retained_value(&value)))
        }

        fn expression_node_class(
            &self,
            class: &Value,
        ) -> Result<Option<bela_core::opaque::OpaqueClass>, NativeError> {
            let object = self.obj(class)?;
            let class = object
                .cast::<pyo3::types::PyType>()
                .map_err(|e| py_err(e.into()))?;
            let handle = crate::core::basic::opaque_handle(class).map_err(py_err)?;
            let handle = handle
                .cast::<crate::opaque::PyOpaqueClass>()
                .map_err(|e| py_err(e.into()))?;
            Ok(Some(handle.get().class().clone()))
        }

        fn expression_class_value(
            &self,
            class: &bela_core::opaque::OpaqueClass,
            native: Value,
        ) -> Result<Value, NativeError> {
            Ok(match crate::opaque::py_class(self.py, class) {
                Some(class) => super::convert::retained_value(class.as_any()),
                None => native,
            })
        }

        fn basic_expr(&self, v: &Value) -> Result<Option<Expr>, NativeError> {
            conversion::basic_expr(self, v)
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn diff_wrt(&self, _ctx: &Context, v: &Value) -> bool {
            inspection::diff_wrt(self, _ctx, v)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn args_of(&self, v: &Value) -> Result<Option<Vec<Value>>, NativeError> {
            hooks::args_of(self, v)
        }

        fn intpoly_record(
            &self,
            value: &Value,
        ) -> Result<Option<bela_native::owned_transport::Owned>, NativeError> {
            foreign(self.py, value)
                .map(|o| {
                    crate::integrals::intpoly::pv(&o)
                        .map(bela_native::owned_transport::Owned::new)
                        .map_err(py_err)
                })
                .transpose()
        }

        fn function_atoms(&self, l: &Value) -> Result<Option<Vec<Value>>, NativeError> {
            hooks::function_atoms(self, l)
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        fn derivative_hook(
            &self,
            expr: &Value,
            variables: &[Value],
        ) -> Result<Option<Value>, NativeError> {
            hooks::derivative_hook(self, expr, variables)
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        fn rewrite_name(&self, rule: &Value) -> Result<String, NativeError> {
            hooks::rewrite_name(self, rule)
        }

        fn rewrite_method(
            &self,
            node: &Value,
            method: &str,
            rule: &Value,
            args: &[Value],
            hints: &[(String, Value)],
        ) -> Result<Option<Value>, NativeError> {
            hooks::rewrite_method(self, node, method, rule, args, hints)
        }

        fn rebuild(
            &self,
            _ctx: &Context,
            node: &Value,
            args: Vec<Value>,
        ) -> Result<Value, NativeError> {
            hooks::rebuild(self, _ctx, node, args)
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        fn geometry_argument(
            &self,
            value: &Value,
        ) -> Result<Option<bela_native::owned_transport::Owned>, NativeError> {
            crate::geometry::garg(&self.obj(value)?)
                .map(|value| Some(bela_native::owned_transport::Owned::new(value)))
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        fn function_class(&self, v: &Value) -> Option<String> {
            inspection::function_class(self, v)
        }
    };
}

pub(in super::super) use methods_9;

macro_rules! methods_10 {
    () => {
        fn postprocess(&self, v: Value) -> Result<Value, NativeError> {
            hooks::postprocess(self, v)
        }
    };
}

pub(in super::super) use methods_10;

macro_rules! methods_11 {
    () => {
        fn subs_function(&self, e: &Value, old: &Value, new: &Value) -> Result<Value, NativeError> {
            hooks::subs_function(self, e, old, new)
        }

        fn basic(&self, _ctx: &Context, v: &Value) -> Result<Expr, NativeError> {
            conversion::basic(self, _ctx, v)
        }

        fn evalf_hook(&self, v: &Value, args: &[Value]) -> Result<Option<Value>, NativeError> {
            hooks::evalf_hook(self, v, args)
        }
    };
}

pub(in super::super) use methods_11;

macro_rules! methods_12 {
    () => {
        fn simplify_hook(&self, e: &Expr) -> Result<Option<Expr>, NativeError> {
            hooks::simplify_hook(self, e)
        }
    };
}

pub(in super::super) use methods_12;
