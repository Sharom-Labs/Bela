//! Free_groups host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Whether a runtime object is a free-group element.
        fn is_free_group_word(
            &self,
            value: &Value,
            native: &'static crate::payload::CapabilitySpec,
        ) -> Result<bool> {
            Ok(matches!(
                (native.native)(&crate::protocols::native_ctx(), value, &[])?,
                crate::payload::Attempt::Handled(Value::Bool(true))
            ))
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// `cls.__name__`, after the constructor has parsed its symbols.
        fn free_group_class_name(&self, cls: &Value) -> Result<Value> {
            match cls {
                Value::Class(name) => Ok(Value::Str(name.clone())),
                _ => Err(NativeError::Core(Error::Attribute(format!(
                    "'{}' object has no attribute '__name__'",
                    self.type_name(cls)
                )))),
            }
        }

        /// Resolve and call the runtime's `FreeGroup` constructor. Python
        /// retains its dynamic class and can replace the module's class name.
        fn construct_free_group(&self, ctx: &Ctx<'_>, symbols: Value) -> Result<Value> {
            // prep-N6: resolve immutable metadata once, not on each constructor.
            static CONSTRUCTOR: std::sync::OnceLock<&'static crate::Op> =
                std::sync::OnceLock::new();
            let op = *CONSTRUCTOR.get_or_init(|| {
                crate::ops::find("FreeGroup.__new__").expect("linked native free-group constructor")
            });
            let arguments = crate::bind(
                op,
                vec![Value::Class(Arc::from("FreeGroup")), symbols],
                Vec::<(String, Value)>::new(),
            )?;
            op.run(ctx, &arguments)
        }

        /// Intern the engine's group data in the runtime's own object cache.
        /// A Python host also creates its dynamic word subclass here.
        fn make_free_group(
            &self,
            cls: &Value,
            group: Value,
            native: &'static crate::payload::CapabilitySpec,
        ) -> Result<Value> {
            match (native.native)(
                &crate::protocols::native_ctx(),
                &group,
                std::slice::from_ref(cls),
            )? {
                crate::payload::Attempt::Handled(value) => Ok(value),
                crate::payload::Attempt::Declined => {
                    Err(Error::Type("invalid native factory request".into()).into())
                }
            }
        }

        /// A group's current symbols (host references may retain identity).
        fn free_group_symbols(&self, group: &Value) -> Result<Value> {
            self.get_attr(group, "symbols")
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// The runtime's current `group.generators`, without replacing its
        /// tuple (or another value a Python caller assigned to that field).
        fn free_group_generators(&self, group: &Value) -> Result<Value> {
            self.get_attr(group, "generators")
        }
    };
}

pub(in super::super) use methods_2;
