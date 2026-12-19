//! Physics host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {    fn optical_medium_metadata(
        &self,
        value: &Value,
    ) -> Result<Option<std::sync::Arc<bela_native::runtime_object::RuntimeObject>>, NativeError>
    {
        optics::medium_metadata(self, value)
    }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn unit_registry(
            &self,
            field: &str,
            _native: &'static bela_native::object::class::ClassSpec,
        ) -> Result<Value, NativeError> {
            let field = self
                .py
                .import("sympy_bela.physics.units.dimensions")
                .and_then(|m| m.getattr("_QuantityMapper"))
                .and_then(|m| m.getattr(field))
                .map_err(py_err)?;
            if let Ok(view) = field.cast::<super::shared_map::Mapping>() {
                Ok(Value::Shared(view.borrow().state.object()))
            } else {
                Ok(super::free_groups::raw(field))
            }
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn quantum_argument(
            &self,
            value: &Value,
        ) -> Result<Option<bela_native::owned_transport::Owned>, NativeError> {
            crate::physics::quantum::to_qarg(&self.obj(value)?)
                .map(|value| Some(bela_native::owned_transport::Owned::new(value)))
                .map_err(py_err)
        }

        fn quantum_class(
            &self,
            value: &Value,
        ) -> Result<Option<bela_core::opaque::OpaqueClass>, NativeError> {
            let object = self.obj(value)?;
            let Ok(class) = object.cast::<pyo3::types::PyType>() else {
                return Ok(None);
            };
            if !class.hasattr("_q_role").map_err(py_err)? {
                return Ok(None);
            }
            crate::physics::quantum::class_handle(class)
                .map(Some)
                .map_err(py_err)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        fn construct_control_state(
            &self,
            ctx: &bela_native::Ctx<'_>,
            args: &[Value],
            native: fn(&bela_native::Ctx<'_>, &[Value]) -> bela_native::Result<Value>,
        ) -> bela_native::Result<Value> {
            let module = self
                .py
                .import("sympy_bela.physics.control.lti")
                .map_err(py_err)?;
            let class = module.getattr("StateSpace").map_err(py_err)?;
            let baseline = module
                .getattr("_state_space_native_constructor")
                .map_err(py_err)?;
            if !self.native_construction(&class, &baseline)? {
                return dispatch::call_object(self, &super::free_groups::raw(class), args.to_vec());
            }
            let result = native(ctx, args)?;
            let Value::Shared(owner) = &result else {
                return Ok(result);
            };
            let state = owner
                .typed::<bela_native::record::Record>()
                .ok_or_else(|| {
                    NativeError::Core(bela_core::Error::Type(
                        "StateSpace constructor returned invalid state".into(),
                    ))
                })?;
            let node = bela_native::record::get(&state, "_node")?;
            let Value::Expr(node) = node else {
                return Err(NativeError::Core(bela_core::Error::Type(
                    "StateSpace constructor lacks Basic arguments".into(),
                )));
            };
            let object = self.record_node_view(&class, node, state)?;
            self.initialize(&class, &object, &baseline, args)?;
            Ok(super::free_groups::raw(object))
        }

        fn construct_control_expression(
            &self,
            ctx: &bela_native::Ctx<'_>,
            class: &Value,
            owner: &str,
            args: &[Value],
            native: fn(&bela_native::Ctx<'_>, &[Value]) -> bela_native::Result<Value>,
        ) -> bela_native::Result<Value> {
            let module = self
                .py
                .import("sympy_bela.physics.control.lti")
                .map_err(py_err)?;
            let baseline = module
                .getattr("_control_native_constructors")
                .and_then(|table| table.get_item(owner))
                .map_err(py_err)?;
            let class = self.obj(class)?;
            if !self.native_construction(&class, &baseline)? {
                return dispatch::call_object(self, &super::free_groups::raw(class), args.to_vec());
            }
            let Value::Expr(node) = native(ctx, args)? else {
                return Err(
                    bela_core::Error::Type("invalid native control expression".into()).into(),
                );
            };
            class
                .setattr("is_StateSpace_object", false)
                .map_err(py_err)?;
            let object = crate::wrappers::new_instance_raw(
                self.py,
                class
                    .cast::<pyo3::types::PyType>()
                    .map_err(|e| py_err(e.into()))?,
                node,
            )
            .map_err(py_err)?;
            self.initialize(&class, &object, &baseline, args)?;
            Ok(super::free_groups::raw(object))
        }

        fn construct_dimension_system(
            &self,
            ctx: &bela_native::Ctx<'_>,
            class: &Value,
            _owner: &str,
            args: &[Value],
            native: fn(&bela_native::Ctx<'_>, &[Value]) -> bela_native::Result<Value>,
        ) -> bela_native::Result<Value> {
            let baseline = self
                .py
                .import("sympy_bela.physics.units.dimensions")
                .and_then(|m| m.getattr("_dimension_system_native_constructor"))
                .map_err(py_err)?;
            let class = self.obj(class)?;
            if class.cast::<pyo3::types::PyType>().is_err()
                || !self.native_construction(&class, &baseline)?
            {
                return dispatch::call_object(self, &super::free_groups::raw(class), args.to_vec());
            }
            let Value::Shared(owner) = native(ctx, args)? else {
                return Err(
                    bela_core::Error::Type("invalid dimension-system state".into()).into(),
                );
            };
            let state = owner
                .typed::<bela_native::record::Record>()
                .ok_or_else(|| bela_core::Error::Type("invalid dimension-system state".into()))?;
            let Value::Expr(node) = bela_native::record::get(&state, "_node")? else {
                return Err(bela_core::Error::Type("invalid dimension-system node".into()).into());
            };
            let object = self.record_node_view(&class, node, state)?;
            self.initialize(&class, &object, &baseline, args)?;
            Ok(super::free_groups::raw(object))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn has_units(&self) -> bool {
            runtime::has_units(self)
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        fn units_simplify(&self, e: &Expr) -> Result<Expr, NativeError> {
            hooks::units_simplify(self, e)
        }
    };
}

pub(in super::super) use methods_5;
