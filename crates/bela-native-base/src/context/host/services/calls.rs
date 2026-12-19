//! Calls host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Interpret an owner-supplied ordinary object program on runtime
        /// objects without repeatedly crossing the Value transport boundary.
        /// None requests the same program's shared native interpreter.
        fn execute_object_program(
            &self,
            _c: &super::Ctx<'_>,
            _program: &'static crate::object::program::Program,
            _args: &[Value],
        ) -> Result<Option<Value>> {
            Ok(None)
        }

        /// Execute an owner-supplied constructor program only when the class
        /// has the expected unchanged native __new__ and ordinary type-call
        /// semantics. None requests its ordinary call slot. The replacement
        /// program, not the adapter, owns every constructor policy decision.
        fn construct_native_program(
            &self,
            c: &super::Ctx<'_>,
            class: &Value,
            expected: &'static crate::Op,
            program: &'static crate::Op,
            args: &[Value],
            kwargs: &[(String, Value)],
        ) -> Result<Option<Value>> {
            crate::object::class::construct_program(c, class, expected, program, args, kwargs)
        }

        /// Table-operation identity and bound receiver, proven by runtime
        /// metadata (not callable names). None means a genuine runtime callback.
        fn native_bound_operation(
            &self,
            _function: &Value,
        ) -> Result<Option<(&'static str, Value)>> {
            Ok(None)
        }

        /// The table function `function` is, when it is one (not a bound
        /// method, not a callback): `M.applyfunc(simplify)` may then run the
        /// operation on the pool (`crate::par`).
        fn native_function(&self, _function: &Value) -> Option<&'static crate::Op> {
            None
        }

        /// `f(*args)` for a callback of the native API: a runtime passes
        /// expressions as its native views, not its compatibility objects.
        fn call_native_view(&self, f: &Value, args: Vec<Value>) -> Result<Value> {
            self.call(f, args)
        }

        /// Invoke another shared operation through its ordinary argument codecs.
        /// The native host already has native values; adapters mechanically adapt
        /// retained runtime objects, never supply a default mathematical body.
        fn call_operation(
            &self,
            c: &super::Ctx<'_>,
            op: &'static crate::Op,
            args: Vec<Value>,
        ) -> Result<Value> {
            let args = if op.borrow_objects {
                args
            } else {
                args.into_iter()
                    .map(|v| crate::object::argument::adapt(c, v))
                    .collect::<Result<Vec<_>>>()?
            };
            let args = crate::bind(op, args, std::iter::empty::<(&str, Value)>())?;
            let result = op.run(c, &args)?;
            crate::object::copy::adopt_snapshot(c, result)
        }

        /// A runtime call whose returned object's identity is retained.
        fn call_object(&self, function: &Value, args: Vec<Value>) -> Result<Value> {
            self.call_kw_preserving(function, args, vec![])
        }

        /// The interpreter's expanded call operator, or None without a runtime.
        /// It runs caller iterator/mapping protocols and retains the actual result.
        fn call_expanded(
            &self,
            _function: &Value,
            _prefix: Vec<Value>,
            _args: &Value,
            _kwargs: &Value,
        ) -> Result<Option<Value>> {
            Ok(None)
        }

        /// Identity-preserving runtime call with already expanded keywords.
        /// Packing and duplicate-key diagnostics belong to the shared caller kernel.
        fn call_object_kw(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            if kwargs.is_empty() {
                self.call_object(function, args)
            } else {
                self.call_kw(function, args, kwargs)
            }
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// The built-in function a host object is the class of (Python's `cos`
        /// class), when calling it is the engine's function: a kernel may then
        /// apply and inspect it natively instead of through the host. None for
        /// anything else (a subclass, a user function).
        fn builtin_function(&self, _v: &Value) -> Option<bela_core::Func> {
            None
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
    /// `getattr(v, name)`, read once (SymPy's duck typing, as
    /// `sympify(e).expand`): the bound method, or the host's
    /// `AttributeError`. Natively, expressions have the expression methods
    /// and the result is only a marker (`None`).
    fn get_method(&self, v: &Value, name: &str) -> Result<Value> {
        if name == "_expr_mat"
            && matches!(v, Value::Shared(owner) if owner.kind() == "TransferFunctionMatrix")
        {
            return self.get_attr(v, name);
        }
        if matches!(v, Value::Class(c) if &**c == "GrayCode") && name == "_at_rank" {
            return Ok(Value::Builtin("GrayCode._at_rank"));
        }
        Ok(Value::None)
    }

    /// `f(*args, **kwargs)` for a callback of the native pattern API: a
    /// runtime passes expressions as its native views, not its
    /// compatibility objects, and one without keyword arguments passes the
    /// values positionally, in the pattern's variable order.
    fn call_native_callback(
        &self,
        f: &Value,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> Result<Value> {
        self.call_kw(f, args, kwargs)
    }

    /// `f(*args, **kwargs)` for a method `get_method` returned.
    fn call_kw(&self, f: &Value, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> Result<Value> {
        let ctx = super::Ctx::new(Context::global(), self.as_host());
        if let Value::ClassIdentity(class) = f {
            return crate::class_identity::Identity::construct(class, &ctx, &args, &kwargs);
        }
        if let Some(result) = crate::object::callable::call(&ctx, f, &args, &kwargs) {
            return result;
        }
        if let Some(result) = super::call_predicate(&ctx, f, &args, &kwargs) {
            return result;
        }
        if kwargs.is_empty() {
            return self.call(f, args);
        }
        // `cls(*args, evaluate=False)` of a function class (G20):
        // `Function.__new__`'s `evaluate` option, else the global parameter.
        if let Value::Function(function) = f
            && kwargs.iter().all(|(k, _)| k == "evaluate")
        {
            let evaluate = match kwargs.last() {
                Some((_, v)) => ctx.truthy(v)?,
                None => bela_core::parameters::evaluate(),
            };
            let core = Context::global();
            let args = args
                .iter()
                .map(|v| {
                    let expression = super::native_sympify(core, v)?;
                    // Callable values can retain expressions from a C caller's
                    // context; the function builder uses this global context.
                    Ok(core.import(&expression)?)
                })
                .collect::<Result<Vec<_>>>()?;
            if evaluate {
                return Ok(Value::Expr(function.apply(core, &args)?));
            }
            return Ok(Value::Expr(match function {
                bela_core::raw::FunctionRef::Builtin(b) => core.func_unevaluated(*b, &args)?,
                bela_core::raw::FunctionRef::Head(h) => core.apply_unevaluated(h, &args)?,
            }));
        }
        Err(NativeError::Core(Error::Unsupported(
            "calling a host method".into(),
        )))
    }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// Call an arbitrary callable with keywords, retaining its exact result.
        /// Unlike a `__call__` attribute lookup this uses the runtime call slot.
        fn call_kw_preserving(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            self.call_kw(function, args, kwargs)
        }

        /// Supply the logical source caller frame for frame-sensitive helpers.
        /// Native calls have no interpreter frame; runtimes may insert one
        /// without changing argument conversion or interpreting the result.
        fn call_kw_source_frame(
            &self,
            function: &Value,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            self.call_kw_preserving(function, args, kwargs)
        }

        /// Call with a source local retained in the runtime traceback frame.
        fn call_with_frame_local(
            &self,
            function: &Value,
            arg: Value,
            _local: &Value,
        ) -> Result<Value> {
            self.call_kw_preserving(function, vec![arg], vec![])
        }

        /// User override dispatch whose result is uninterpreted runtime data.
        /// Adapters may retain the exact returned object rather than re-encoding it.
        fn call_method_preserving(
            &self,
            v: &Value,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            self.call_method(v, name, args, kwargs)
        }

        /// `v.name(*args, **kwargs)`, for an object that overrides a method.
        fn call_method(
            &self,
            v: &Value,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            // A table method of the value's SymPy class (contract A6.4).
            let c = crate::protocols::native_ctx();
            if let Some(r) = crate::object::value::call(&c, v, name, args, kwargs)? {
                return Ok(r);
            }
            Err(NativeError::Core(Error::Unsupported(format!(
                "method {name} of a foreign object"
            ))))
        }

        /// `return v.name()`: forward an uninterpreted callback result.
        /// Object runtimes retain the result itself (including mutable containers
        /// and numeric objects); value-only hosts use their ordinary method call.
        fn call_method_verbatim(&self, v: &Value, name: &str) -> Result<Value> {
            self.call_method(v, name, vec![], vec![])
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// A runtime function class's real engine head (metadata only).
        fn function_reference(
            &self,
            value: &Value,
        ) -> Result<Option<bela_core::raw::FunctionRef>> {
            Ok(match value {
                Value::Function(f) => Some(f.clone()),
                // A built-in `Function` value (an operation with fixed options).
                v @ Value::Payload(_) if crate::function_value::is_function(v) => {
                    crate::function_value::reference(&crate::protocols::native_ctx(), v)?
                }
                Value::Expr(e) => bela_core::raw::as_function_class(e).cloned(),
                Value::Class(n) => crate::function_classes::known(n),
                _ => None,
            })
        }

        /// Whether `f` is a plain function (`isinstance(f, FunctionType)`).
        fn is_function(&self, f: &Value) -> bool {
            matches!(f, Value::Foreign(_))
        }

        /// `callable(v)`. Natively: a host callable, a class, a named native
        /// default, and the callable SymPy objects (`Lambda`, `Poly`).
        fn is_callable(&self, v: &Value) -> bool {
            if crate::object::callable::function_of(v).is_some()
                || crate::object::callable::of(v).is_some()
                || crate::object::property::is_accessor(v)
            {
                return true;
            }
            if crate::context::host::native_node_class(v)
                .and_then(|spec| crate::object::class::find_method(spec, "__call__"))
                .is_some()
            {
                return true;
            }
            if crate::object::value::mro(v).iter().any(|class| {
                crate::method_dispatch::operation(&format!("{class}.__call__")).is_some()
            }) {
                return true;
            }
            match v {
                Value::Foreign(_)
                | Value::Class(_)
                | Value::ClassIdentity(_)
                | Value::Function(_)
                | Value::Builtin(_) => true,
                Value::Expr(e) => {
                    bela_core::lambda::is_lambda(e)
                        || matches!(
                            bela_core::predicate::as_predicate(e),
                            Some(
                                bela_core::predicate::PredRef::Builtin(_)
                                    | bela_core::predicate::PredRef::Undefined(_)
                            )
                        )
                        || matches!(
                            e.node(),
                            Node::Compound(
                                bela_core::Compound::Poly | bela_core::Compound::PurePoly,
                                _
                            )
                        )
                }
                _ => false,
            }
        }

        /// SymPy's `func_name(v)` (`sympy.utilities.misc`): the `__name__` of
        /// `v.func` (or of `v`), else its type's name, after the last dot.
        /// Natively the type's name.
        fn func_name(&self, v: &Value) -> String {
            self.type_name(v)
        }

        /// How `imageset` names the parameters of a callable `f` that is not a
        /// `Lambda` (SymPy's `getattr(f, 'nargs', {})`, else
        /// `inspect.signature(f).parameters`), with SymPy's errors for an
        /// `nargs` of more than one count; None when `f` is not callable.
        /// Natively a class value of a built-in function (its fixed arity).
        fn callable_parameters(&self, f: &Value) -> Result<Option<ParamSpec>> {
            let Value::Class(name) = f else {
                return Ok(None);
            };
            let Some(func) = bela_core::Func::from_name(name) else {
                return Ok(None);
            };
            if func.arity() != func.max_arity() {
                return Err(NativeError::Core(Error::NotImplemented(
                    IMAGESET_NARGS_MESSAGE.into(),
                )));
            }
            Ok(Some(ParamSpec::Nargs(func.arity())))
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// `f(*args)`: engine intrinsics, retained constructors, or an adapter's
        /// explicit caller callback. Never substitute a default frontend body.
        fn call(&self, f: &Value, args: Vec<Value>) -> Result<Value> {
            let core = Context::global();
            let ctx = super::Ctx::new(core, &NativeHost);
            if let Value::ClassIdentity(class) = f {
                return crate::class_identity::Identity::construct(class, &ctx, &args, &[]);
            }
            if let Some(result) = crate::object::callable::call(&ctx, f, &args, &[]) {
                return result;
            }
            if let Value::Expr(_) = f
                && let Some(op) = crate::context::host::native_node_class(f)
                    .and_then(|spec| crate::object::class::find_method(spec, "__call__"))
            {
                let receiver =
                    crate::context::host::native_node_owner(&ctx, f)?.unwrap_or_else(|| f.clone());
                let positional = std::iter::once(receiver).chain(args).collect();
                return self.call_operation(&ctx, op, positional);
            }
            if let Some(result) = super::call_predicate(&ctx, f, &args, &[]) {
                return result;
            }
            if matches!(f, Value::Class(_) | Value::Builtin(_))
                && let Some(factory) = crate::registry::extensions()
                    .iter()
                    .flat_map(|bundle| bundle.native_constructors)
                    .find(|factory| (factory.accepts)(f))
            {
                return (factory.construct)(&ctx, f, args);
            }
            if let Value::Function(function) = f {
                let args = args
                    .iter()
                    .map(|v| {
                        let expression = super::native_sympify(core, v)?;
                        Ok(core.import(&expression)?)
                    })
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Value::Expr(function.apply(core, &args)?));
            }
            if let Value::Expr(e) = f
                && bela_core::lambda::is_lambda(e)
            {
                if matches!(
                    e.node(),
                    Node::Compound(bela_core::Compound::IdentityFunction, _)
                ) && args.len() == 1
                {
                    return Ok(args[0].clone());
                }
                let core = e.context();
                let args = args
                    .iter()
                    .map(|v| super::native_sympify(&core, v))
                    .collect::<Result<Vec<_>>>()?;
                return Ok(Value::Expr(core.lambda_call(e, &args)?));
            }
            // Canonical native values inherit callable descriptors from the
            // same operation/MRO metadata used by ordinary attribute access.
            // In particular a domain's call delegates to its actual new method.
            if let Some(method) = crate::object::value::attribute(&ctx, f, "__call__")?
                && let Some((receiver, operation)) = crate::object::callable::of(&method)
            {
                return crate::method_dispatch::invoke(&ctx, operation, receiver, args);
            }
            if !self.is_callable(f) {
                return Err(
                    Error::Type(format!("'{}' object is not callable", self.type_name(f))).into(),
                );
            }
            Err(NativeError::Core(Error::Unsupported(
                "calling a value that is not callable".into(),
            )))
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        /// Live module binding in a runtime; native class construction in C.
        /// No default mathematical function falls back to a frontend body.
        fn call_function(
            &self,
            module: &str,
            name: &str,
            args: Vec<Value>,
            kwargs: Vec<(String, Value)>,
        ) -> Result<Value> {
            let relative = module
                .strip_prefix("sympy_bela.")
                .or_else(|| module.strip_prefix("sympy."))
                .unwrap_or(module);
            if let Some(operation) = crate::method_dispatch::operation(&format!("{module}.{name}"))
            {
                let ctx = super::Ctx::new(Context::global(), &NativeHost);
                let bound = crate::bind(
                    operation,
                    args,
                    kwargs.iter().map(|(k, v)| (k.as_str(), v.clone())),
                )?;
                return operation.run(&ctx, &bound);
            }
            if let Some(spec) = crate::object::class::spec(&format!("sympy.{relative}.{name}")) {
                let ctx = super::Ctx::new(Context::global(), &NativeHost);
                return crate::class_identity::Identity::construct(
                    &spec.identity(),
                    &ctx,
                    &args,
                    &kwargs,
                );
            }
            Err(NativeError::Core(Error::Unsupported(format!(
                "{module}.{name} through the native API"
            ))))
        }
    };
}

pub(in super::super) use methods_6;
