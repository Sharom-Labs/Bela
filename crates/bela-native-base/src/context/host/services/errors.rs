//! Errors host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Read a retained runtime cell without constructing a missing-cell error.
        /// The engine owns the lexical name and load/error timing.
        fn closure_cell_value(&self, _cell: &Value) -> Result<Option<Value>> {
            Err(Error::Unsupported("runtime closure cell".into()).into())
        }

        /// Emit a runtime warning; value-only C hosts have no warning channel.
        fn warning(
            &self,
            _module: &str,
            _category: &str,
            _message: &str,
            _stacklevel: usize,
        ) -> Result<()> {
            Ok(())
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Match the language's StopIteration type without mutable name lookup.
        fn is_stop_iteration(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("StopIteration")
        }

        /// Transport a RuntimeError with an explicit cause. Language policy and
        /// message selection remain in the native caller; C exposes the message.
        fn runtime_error_with_cause(
            &self,
            message: &str,
            _cause: NativeError,
        ) -> Result<NativeError> {
            Ok(Error::Runtime(message.into()).into())
        }

        /// Runtime subclass-aware catch test; catching policy stays in kernels.
        /// A source `except class` test, not `isinstance`: runtimes validate the
        /// exception class and use exception inheritance without metaclass hooks.
        /// Native named classes compare the existing classified engine error.
        fn exception_matches(&self, error: &NativeError, class: &Value) -> Result<bool> {
            match class {
                Value::Class(name) => Ok(crate::exception_class(error) == Some(name.as_ref())
                    || matches!(name.as_ref(), "Exception" | "BaseException")),
                _ => Err(Error::Unsupported("runtime exception-class matching".into()).into()),
            }
        }

        fn is_coercion_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("CoercionFailed")
        }

        /// Runtime subclass-aware UnificationFailed catch; policy stays in kernels.
        fn is_unification_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("UnificationFailed")
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Runtime subclass-aware AttributeError catch; policy stays in kernels.
        fn is_attribute_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("AttributeError")
        }

        /// Construct KeyError with its retained operand. A runtime may keep the
        /// original exception so key repr is deferred until an error formatter.
        fn key_error(&self, key: Value) -> Result<NativeError> {
            Ok(NativeError::Key {
                message: self.repr(&key)?,
                key,
            })
        }

        /// Preserve the outer dictionary key's type in CPython's diagnostic.
        fn dictionary_key_error(&self, key: &Value, error: NativeError) -> NativeError {
            if bela_core::cpython::minor() >= 14
                && let NativeError::Core(Error::Type(message)) = &error
                && message.starts_with("unhashable type: '")
            {
                return Error::Type(format!(
                    "cannot use '{}' as a dict key ({message})",
                    self.type_name(key)
                ))
                .into();
            }
            error
        }

        /// Runtime subclass-aware KeyError catch; policy stays in kernels.
        fn is_key_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("KeyError")
        }

        /// Runtime subclass-aware TypeError catch; policy stays in kernels.
        fn is_value_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("ValueError")
        }

        fn is_index_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("IndexError")
        }

        fn is_type_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("TypeError")
        }

        /// The first string argument of an exception, without formatting the
        /// exception itself. Runtime hosts inspect the actual args tuple.
        fn exception_first_string_arg(&self, error: &NativeError) -> Result<Option<String>> {
            match error {
                NativeError::Core(Error::Type(message)) => Ok(Some(message.clone())),
                NativeError::Raised { args, .. } => Ok(match args.first() {
                    Some(Value::Str(text)) => Some(text.to_string()),
                    _ => None,
                }),
                _ => Ok(None),
            }
        }

        /// Runtime subclass-aware NotImplementedError catch.
        fn is_notimplemented_error(&self, error: &NativeError) -> bool {
            crate::exception_class(error) == Some("NotImplementedError")
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// The `TypeError` message of the binary operation `a op b` (`op` is
        /// `"*"` or `">"`), if it raises one; the operation itself is not
        /// performed for its value.
        fn binary_type_error(&self, op: &str, a: &Value, b: &Value) -> Result<Option<String>> {
            let numeric = |v: &Value| {
                matches!(
                    v,
                    Value::Int(_) | Value::Bool(_) | Value::Float(_) | Value::Expr(_)
                )
            };
            let repeat = op == "*"
                && matches!(
                    (a, b),
                    (
                        Value::Str(_) | Value::List(_) | Value::Tuple(_),
                        Value::Int(_) | Value::Bool(_)
                    )
                );
            if (numeric(a) && numeric(b)) || repeat {
                return Ok(None);
            }
            let (ta, tb) = (self.type_name(a), self.type_name(b));
            Ok(Some(match op {
                "*" => format!("unsupported operand type(s) for *: '{ta}' and '{tb}'"),
                _ => format!("'{op}' not supported between instances of '{ta}' and '{tb}'"),
            }))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// Run a live protocol callback under a temporary deprecation filter.
        /// This changes warning metadata only, never mathematical dispatch.
        fn ignoring_deprecations(&self, body: &mut dyn FnMut() -> Result<Value>) -> Result<Value> {
            body()
        }

        /// SymPy's `sympy_deprecation_warning(message,
        /// deprecated_since_version=since, active_deprecations_target=target,
        /// stacklevel=stacklevel)`; natively nothing is reported.
        fn deprecation_warning(
            &self,
            _message: &str,
            _since: &str,
            _target: &str,
            _stacklevel: i64,
        ) -> Result<()> {
            Ok(())
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// An error as the host's exception object (`dsolve(hint='all')`
        /// keeps a failed hint's exception as a value); natively unsupported.
        fn error_value(&self, e: NativeError) -> Result<Value> {
            Err(NativeError::Core(Error::Unsupported(format!(
                "an exception as a value ({e:?})"
            ))))
        }
    };
}

pub(in super::super) use methods_5;

#[cfg(test)]
#[path = "errors/generator_error_transport_tests.rs"]
mod generator_error_transport_tests;
