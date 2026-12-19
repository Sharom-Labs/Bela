//! Expressions host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Mechanical geometry codec for runtime objects (container subclasses,
        /// matrices and the runtime's sympification protocol). Native values are
        /// decoded in the shared kernel without this service.
        fn geometry_argument(
            &self,
            value: &Value,
        ) -> Result<Option<crate::owned_transport::Owned>> {
            {
                let _ = value;
                Ok(None)
            }
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
    /// Whether the runtime has registered symbolic constructor postprocessors.
    fn constructor_postprocessors_active(&self) -> bool {
        false
    }

    /// Whether a runtime object is an `Expr` (not merely a `Basic`).
    fn is_expression(&self, value: &Value) -> Result<bool> {
        Ok(matches!(value, Value::Expr(e)
            if (crate::runtime_services::class_metadata().mro)(e).contains(&"Expr")))
    }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// A host class's own simplification of an engine node it defines
        /// (a user `_eval_simplify`), or None for the native one.
        fn simplify_hook(&self, _e: &Expr) -> Result<Option<Expr>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// The runtime's physical native-expression base type, when present.
        fn expression_root_class(&self) -> Option<Value> {
            None
        }

        /// Borrow an existing native expression without coercion, Python
        /// instance protocols, or arbitrary attribute access.
        fn native_expression(&self, value: &Value) -> Result<Option<Expr>> {
            Ok(match value {
                Value::Expr(expression) => Some(expression.clone()),
                _ => None,
            })
        }
        /// Exact tuple transport of existing immutable expression payloads.
        /// Must neither coerce items nor run hooks (including deferred imports).
        /// Stateful views decline rather than skipping their crossing protocol.
        fn readonly_expression_tuple(&self, value: &Value) -> Result<Option<Vec<Expr>>> {
            let Value::Tuple(items) = value else {
                return Ok(None);
            };
            Ok(items
                .iter()
                .map(|item| match item {
                    Value::Expr(expression) => Some(expression.clone()),
                    _ => None,
                })
                .collect())
        }

        /// Optional strict operand conversion: existing Basic or language
        /// numbers, without sympification hooks or string parsing. Unlike
        /// `native_expression`, this includes numeric language primitives.
        fn operand_expression(&self, core: &Context, value: &Value) -> Result<Option<Expr>> {
            Ok(crate::context::native_convert(core, value))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        fn primitive_value(&self, value: &Value) -> Result<Option<Value>> {
            Ok((!matches!(value, Value::Foreign(_))).then(|| value.clone()))
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// Existing runtime view of a symbolic node, without allocating or
        /// evaluating it. Used only by constructors with source cache semantics.
        fn cached_expression(&self, _expression: &Expr) -> Result<Option<Value>> {
            Ok(None)
        }

        /// Opaque identity of an actual runtime expression class. Metadata
        /// only: implementations must not invoke its mathematical constructor.
        fn expression_node_class(
            &self,
            _class: &Value,
        ) -> Result<Option<bela_core::opaque::OpaqueClass>> {
            Ok(None)
        }

        /// Inverse class metadata: retain an opaque class's actual runtime
        /// type, rather than resolving a subclass again by its printed name.
        fn expression_class_value(
            &self,
            _class: &bela_core::opaque::OpaqueClass,
            native: Value,
        ) -> Result<Value> {
            Ok(native)
        }

        /// An existing Basic expression, without sympifying ordinary objects.
        /// Used by operations such as dotprodsimp that pass non-Basic values through.
        fn basic_expr(&self, v: &Value) -> Result<Option<Expr>> {
            Ok(match v {
                Value::Expr(e) => Some(e.clone()),
                Value::Shared(object) if crate::record::has_node(object.kind()) => v.to_expr(),
                _ => None,
            })
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
        /// The name of a function class `v` (`tan` for SymPy's `tan`), or
        /// None when `v` is not one (natively no value is a class).
        fn function_class(&self, _v: &Value) -> Option<String> {
            None
        }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        /// The host's own evaluated derivative of `expr` with respect to
        /// `variables`, for objects it stores outside the engine (an
        /// `Indexed` of a sparse N-dim array); None for the engine's.
        fn derivative_hook(&self, _expr: &Value, _variables: &[Value]) -> Result<Option<Value>> {
            Ok(None)
        }

        /// `_diff_wrt` of an expression or host object: whether one can
        /// differentiate with respect to it. Natively: symbols, applied
        /// undefined functions, `Idx`, `Indexed` and derivatives whose `doit` stays one.
        fn diff_wrt(&self, ctx: &Context, v: &Value) -> bool {
            let Value::Expr(e) = v else { return false };
            use bela_core::indexed::{Kind, kind};
            match e.node() {
                Node::Symbol(_) | Node::Apply(..) => true,
                Node::Compound(bela_core::Compound::Derivative, _) => {
                    ctx.diff_wrt(e).unwrap_or(false)
                }
                _ => matches!(kind(e), Some(Kind::Idx | Kind::Indexed)),
            }
        }
    };
}

pub(in super::super) use methods_7;

macro_rules! methods_8 {
    () => {
        /// SymPy's constructor postprocessors applied to a new `Add`, `Mul` or
        /// `Pow` (`Basic._constructor_postprocessor_mapping`): natively none.
        fn postprocess(&self, v: Value) -> Result<Value> {
            Ok(v)
        }
    };
}

pub(in super::super) use methods_8;

macro_rules! methods_9 {
    () => {
        /// Engine-owned undefined heads have no frontend constructor/evaluation body.
        /// Preserve nominal head identity and rebuild only changed parents. Hosted
        /// classes and opaque nodes retain their explicit runtime substitution policy.
        fn engine_function_substitution(
            &self,
            value: &Value,
            old: &Value,
            new: &Value,
        ) -> Result<Option<Value>> {
            use bela_core::{Expr, Node};
            use bela_core::raw::FunctionRef;
            let (Some(FunctionRef::Head(old)), Some(FunctionRef::Head(new))) = (
                self.function_reference(old)?,
                self.function_reference(new)?,
            ) else {
                return Ok(None);
            };
            if !old.is_undefined() || !new.is_undefined() {
                return Ok(None);
            }
            let Value::Expr(root) = value else { return Ok(None); };
            let core = root.context();
            if root.has_opaque() {
                return Ok(None);
            }
            let mut memo = std::collections::HashMap::<Expr, Expr>::new();
            for node in bela_core::traverse::post_order(std::slice::from_ref(root)) {
                let original = bela_core::order::sympy_args(&node);
                let args = original
                    .iter()
                    .map(|arg| memo.get(arg).cloned().unwrap_or_else(|| arg.clone()))
                    .collect::<Vec<_>>();
                let result = if matches!(node.node(), Node::Apply(head, _) if head == &old)
                    && FunctionRef::Head(new.clone()).accepts(args.len())
                {
                    FunctionRef::Head(new.clone()).apply(&core, &args)?
                } else if original != args {
                    core.rebuild(node.node(), args)?
                } else {
                    node.clone()
                };
                memo.insert(node, result);
            }
            Ok(memo.remove(root).map(Value::Expr))
        }

        /// Function-class substitution: shared engine heads first; runtime
        /// classes may provide their own constructor/evaluation policy.
        fn subs_function(&self, e: &Value, old: &Value, new: &Value) -> Result<Value> {
            if let Some(value) = self.engine_function_substitution(e, old, new)? { return Ok(value); }
            Err(NativeError::Core(Error::Unsupported(
                "substituting a function class".into(),
            )))
        }

        /// `evalf` of an object SymPy evaluates through its own `_eval_evalf`
        /// (a host object that is not a `Basic`, a control-system object):
        /// `args` are `evalf`'s `n, subs, maxn, chop, strict, quad, verbose`.
        /// None: the engine's evaluation.
        fn evalf_hook(&self, _v: &Value, _args: &[Value]) -> Result<Option<Value>> {
            Ok(None)
        }

        /// An argument SymPy's code uses as a `Basic` (`_sympify`; a mutable
        /// matrix as its immutable form), as `xreplace`'s replacements are.
        fn basic(&self, ctx: &Context, v: &Value) -> Result<Expr> {
            self.convert(ctx, v)
        }

        /// `v.args` as the host's object has them; None for the engine's.
        fn args_of(&self, _v: &Value) -> Result<Option<Vec<Value>>> {
            Ok(None)
        }

        /// Project an existing host container to primitive polytope records.
        /// This is storage decoding only; all integration stays in the engine.
        fn intpoly_record(
            &self,
            _value: &Value,
        ) -> Result<Option<crate::owned_transport::Owned>> {
            Ok(None)
        }

        /// `tuple(l.atoms(Function))` in the host's set order; None for the
        /// native order (the applied functions of `l`, children first).
        fn function_atoms(&self, _l: &Value) -> Result<Option<Vec<Value>>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_9;

macro_rules! methods_10 {
    () => {
        /// The `<name>` of `_eval_rewrite_as_<name>` for `rewrite(rule)`: a
        /// string itself, else `rule.__name__` (a class or function), else
        /// `type(rule).__name__`.
        fn rewrite_name(&self, rule: &Value) -> Result<String> {
            Ok(match rule {
                Value::Str(s) => s.to_string(),
                Value::Class(n) => n.to_string(),
                Value::Builtin(n) => (*n).to_string(),
                v => self.type_name(v),
            })
        }

        /// One node's rewrite by its own class: `node.<method>(*args,
        /// **hints)` when its class defines that method, or its class's own
        /// `_eval_rewrite(rule, args, **hints)` when it overrides SymPy's.
        /// `Some(Value::None)`: the class has no rewrite for it; None: the
        /// engine's rule applies (natively always).
        fn rewrite_method(
            &self,
            _node: &Value,
            _method: &str,
            _rule: &Value,
            _args: &[Value],
            _hints: &[(String, Value)],
        ) -> Result<Option<Value>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_10;

macro_rules! methods_11 {
    () => {
        /// `node.func(*args)`: the node rebuilt (and evaluated) with new
        /// arguments.
        fn rebuild(&self, ctx: &Context, node: &Value, args: Vec<Value>) -> Result<Value> {
            let Value::Expr(e) = node else {
                return Err(NativeError::Core(Error::Unsupported(
                    "rebuilding a foreign object".into(),
                )));
            };
            let xs = args
                .into_iter()
                .map(|a| match a {
                    Value::Expr(x) => ctx.import(&x).map_err(Into::into),
                    other => self
                        .convert(ctx, &other)
                        .and_then(|x| ctx.import(&x).map_err(Into::into)),
                })
                .collect::<Result<Vec<_>>>()?;
            let e = ctx.import(e)?;
            Ok(Value::Expr(ctx.rebuild(e.node(), xs)?))
        }
    };
}

pub(in super::super) use methods_11;
