//! Physics host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Optical-medium class/field metadata. Genuine runtime property overrides
        /// may supply values, but default refractive-index mathematics is native.
        fn optical_medium_metadata(
            &self,
            value: &Value,
        ) -> Result<Option<Arc<crate::runtime_object::RuntimeObject>>> {
            Ok(match value {
                Value::RuntimeObject(o)
                    if matches!(
                        o.class.as_str(),
                        "sympy.physics.optics.medium.MediumN"
                            | "sympy.physics.optics.medium.MediumPP"
                    ) =>
                {
                    Some(o.clone())
                }
                _ => None,
            })
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Runtime registry field lookup, not mathematical dispatch.
        fn unit_registry(
            &self,
            field: &str,
            native: &'static crate::object::class::ClassSpec,
        ) -> Result<Value> {
            crate::object::class::class_attr(&crate::protocols::native_ctx(), native, field)?
                .ok_or_else(|| {
                    Error::Attribute(format!("{} has no attribute '{}'", native.name, field)).into()
                })
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Decode the existing runtime argument wire format, retaining exact
        /// container subclasses and foreign payloads. This is transport only.
        fn quantum_argument(
            &self,
            _value: &Value,
        ) -> Result<Option<crate::owned_transport::Owned>> {
            Ok(None)
        }

        /// Decode a runtime quantum class handle; named native classes do not
        /// require this service. No quantum algorithms run in the adapter.
        fn quantum_class(&self, _value: &Value) -> Result<Option<bela_core::opaque::OpaqueClass>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// Constructor metadata and caller hooks only. The default body is the
        /// supplied common-kernel function, never a frontend constructor.
        fn construct_control_state(
            &self,
            ctx: &crate::Ctx<'_>,
            args: &[Value],
            native: fn(&crate::Ctx<'_>, &[Value]) -> Result<Value>,
        ) -> Result<Value> {
            native(ctx, args)
        }

        /// Allocate a native control expression using actual class metadata. Only
        /// an explicitly supplied constructor may execute in a caller runtime.
        fn construct_control_expression(
            &self,
            ctx: &crate::Ctx<'_>,
            class: &Value,
            owner: &str,
            args: &[Value],
            native: fn(&crate::Ctx<'_>, &[Value]) -> Result<Value>,
        ) -> Result<Value> {
            match class {
                Value::Class(name) if name.as_ref() == owner => native(ctx, args),
                Value::ClassIdentity(class) => {
                    crate::class_identity::Identity::construct(class, ctx, args, &[])
                }
                _ => Err(Error::Type("expected a control class identity".into()).into()),
            }
        }

        /// Allocate a dimension-system view with the actual retained constructor
        /// metadata. Only a caller replacement may execute a runtime constructor.
        fn construct_dimension_system(
            &self,
            ctx: &crate::Ctx<'_>,
            class: &Value,
            owner: &str,
            args: &[Value],
            native: fn(&crate::Ctx<'_>, &[Value]) -> Result<Value>,
        ) -> Result<Value> {
            match class {
                Value::Class(name) if name.as_ref() == owner => native(ctx, args),
                Value::ClassIdentity(class) => {
                    crate::class_identity::Identity::construct(class, ctx, args, &[])
                }
                _ => Err(Error::Type("expected a dimension-system class identity".into()).into()),
            }
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// Whether the host keeps a unit registry, whose quantities
        /// `simplify` unifies through [`Host::units_simplify`].
        fn has_units(&self) -> bool {
            false
        }

        /// SymPy's `quantity_simplify` stage of `simplify` (the host's unit
        /// registry).
        fn units_simplify(&self, e: &Expr) -> Result<Expr> {
            Ok(e.clone())
        }
    };
}

pub(in super::super) use methods_4;
