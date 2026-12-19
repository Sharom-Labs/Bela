//! Numbers host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Materialize a plain runtime floating scalar, preserving its nominal
        /// type even when a legacy symbolic codec gives infinity special treatment.
        fn float_value(&self, value: f64) -> Result<Value> {
            Ok(Value::Float(value))
        }

        /// Allocate a real class wrapper around an already-constructed engine
        /// expression. This is data allocation, never a mathematical constructor.
        fn allocate_expression_class(&self, class: &Value, expression: &Expr) -> Result<Value> {
            let value = Value::Expr(expression.clone());
            if matches!(class, Value::Class(name) if name.as_ref() == self.type_name(&value)) {
                return Ok(value);
            }
            Err(Error::Unsupported("runtime expression subclass allocation".into()).into())
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// Decode an exact builtin integer, without __int__/__index__ callbacks.
        fn exact_integer(&self, value: &Value) -> Result<Option<Integer>> {
            Ok(match value {
                Value::Int(n) => Some(n.clone()),
                _ => None,
            })
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// Stored builtin numeric layout, including subclasses. No conversion
        /// protocol or arithmetic slot is invoked; the consumer checks slot metadata.
        fn numeric_payload(&self, value: &Value) -> Result<Option<Value>> {
            Ok(
                matches!(value, Value::Int(_) | Value::Bool(_) | Value::Float(_))
                    .then(|| value.clone()),
            )
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
    /// Python's integer-index protocol, retaining arbitrary precision.
    /// Number-slot metadata; unlike hasattr, a per-instance __index__
    /// attribute does not give an object Python's indexing protocol.
    fn supports_index(&self, value: &Value) -> Result<bool> {
        Ok(matches!(value, Value::Int(_) | Value::Bool(_))
            || matches!(value,Value::Expr(e) if matches!(e.as_number(),Some(Number::Integer(_)))))
    }

    fn index_integer(&self, value: &Value) -> Result<Integer> {
        match value {
            Value::Int(n) => return Ok(n.clone()),
            Value::Bool(b) => return Ok(Integer::from(i64::from(*b))),
            Value::Expr(e) => {
                if let Some(Number::Integer(n)) = e.as_number() {
                    return Ok(n.clone());
                }
            }
            _ => {}
        }
        Err(Error::Type(format!(
            "'{}' object cannot be interpreted as an integer",
            self.type_name(value)
        ))
        .into())
    }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// Exact builtin numeric data only; never iterates a container or calls
        /// conversion/user arithmetic slots.
        fn primitive_scalar(&self, value: &Value) -> Result<Option<Value>> {
            Ok(
                matches!(value, Value::Int(_) | Value::Bool(_) | Value::Float(_))
                    .then(|| value.clone()),
            )
        }
    };
}

pub(in super::super) use methods_4;

macro_rules! methods_5 {
    () => {
        /// Python's `int(v)`.
        fn int(&self, v: &Value) -> Result<Integer> {
            match v {
                Value::Int(i) => Ok(i.clone()),
                Value::Bool(b) => Ok(Integer::from(i64::from(*b))),
                // A float or a SymPy number truncates towards zero.
                Value::Float(x) => float_int(*x),
                Value::Expr(e) => match e.as_number() {
                    Some(Number::Integer(i)) => Ok(i.clone()),
                    // `Expr.__int__` (a number truncated, a real numeric
                    // expression rounded as SymPy does).
                    _ if !bela_core::assume::is_number(e) => Err(NativeError::Core(Error::Type(
                        "Cannot convert symbols to int".into(),
                    ))),
                    _ => Context::global()
                        .expr_int(e)
                        .ok_or_else(|| int_type_error(&self.type_name(v))),
                },
                // `int(str)`: a base-10 literal (whitespace, a sign and
                // single underscores between digits allowed).
                Value::Str(s) => int_literal(s).ok_or_else(|| {
                    NativeError::Core(Error::InvalidArgument(format!(
                        "invalid literal for int() with base 10: {}",
                        (crate::runtime_services::class_metadata().string_repr)(s)
                    )))
                }),
                other => Err(int_type_error(&self.type_name(other))),
            }
        }

        /// `int(v)`, intercepting TypeError without retaining a pending runtime
        /// exception. Kernels choose the mathematical error for failed coercion.
        fn int_optional(&self, v: &Value) -> Result<Option<Integer>> {
            match self.int(v) {
                Ok(n) => Ok(Some(n)),
                Err(NativeError::Core(Error::Type(_))) => Ok(None),
                Err(e) => Err(e),
            }
        }
    };
}

pub(in super::super) use methods_5;

macro_rules! methods_6 {
    () => {
    /// Whether `v` is the object of the named native default `name` (a
    /// `Value::Builtin`, or the host's own object for it, such as SymPy's
    /// `count_ops` function).
    fn is_builtin(&self, v: &Value, name: &str) -> bool {
        matches!(v, Value::Builtin(n) if *n == name)
    }

    /// Python's `float(v)`.
    fn float(&self, v: &Value) -> Result<f64> {
        if let Value::Str(s) = v {
            return s.trim().parse::<f64>().map_err(|_| {
                Error::InvalidArgument(format!(
                    "could not convert string to float: {}",
                    v.py_repr().unwrap_or_else(|_| "''".into())
                ))
                .into()
            });
        }
        native_float(v)
            .or_else(|| {
                if let Value::Expr(e) = v {
                    bela_core::numeric::complex_value(e)
                        .filter(|n| n.im == 0.0)
                        .map(|n| n.re)
                } else {
                    None
                }
            })
            .ok_or_else(|| {
                NativeError::Core(Error::Type(format!(
                    "float() argument must be a string or a real number, not '{}'",
                    self.type_name(v)
                )))
            })
    }

    /// `bool(a < b)`, as `min(..., key=None)` compares two expressions.
    fn lt(&self, a: &Expr, b: &Expr) -> Result<bool> {
        match (
            native_float(&Value::Expr(a.clone())),
            native_float(&Value::Expr(b.clone())),
        ) {
            (Some(x), Some(y)) => Ok(x < y),
            // `bool(a < b)`: SymPy's relational, whose truth is undecided
            // unless it evaluated.
            _ => native_truthy(&Value::Expr(Context::global().relational(
                bela_core::Compound::StrictLessThan,
                a,
                b,
            )?)),
        }
    }
    };
}

pub(in super::super) use methods_6;

macro_rules! methods_7 {
    () => {
        /// Exact builtin complex components, read without conversion protocols.
        fn primitive_complex(&self, _value: &Value) -> Result<Option<(f64, f64)>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_7;
