//! Comparison host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        /// Uninterpreted runtime equality result, including reflected user dispatch.
        fn runtime_equal(&self, _a: &Value, _b: &Value) -> Result<Option<Value>> {
            Ok(None)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        /// The runtime's hash, used by object caches rather than math kernels.
        fn hash_value(&self, value: &Value) -> Result<i64> {
            crate::object::key::hash(value)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        /// `bool(v)`.
        fn truthy(&self, v: &Value) -> Result<bool> {
            native_truthy(v)
        }

        /// `v == b` for a bool `b` (Python's equality, `1 == True`).
        fn eq_bool(&self, v: &Value, b: bool) -> Result<bool> {
            Ok(match v {
                Value::Bool(x) => *x == b,
                Value::Int(i) => i.to_i64() == Some(i64::from(b)),
                Value::Float(x) => *x == f64::from(u8::from(b)),
                Value::Expr(e) => match e.as_number() {
                    Some(Number::Integer(i)) => i.to_i64() == Some(i64::from(b)),
                    _ => false,
                },
                _ => false,
            })
        }

        /// `v == None`.
        fn eq_none(&self, v: &Value) -> Result<bool> {
            Ok(v.is_none())
        }

        /// `a is b` (identity of host objects; natively, equal expressions).
        fn same_object(&self, a: &Value, b: &Value) -> bool {
            if let crate::payload::Attempt::Handled(result) =
                crate::context::host::value_service(self.as_host(), a, "same_object", &[b.clone()])
                    .expect("infallible owner identity")
            {
                return matches!(result, Value::Bool(true));
            }
            match (a, b) {
                (Value::None, Value::None) | (Value::NotImplemented, Value::NotImplemented) => true,
                (Value::Bool(a), Value::Bool(b)) => a == b,
                (Value::ClassIdentity(a), Value::ClassIdentity(b)) => {
                    crate::class_identity::Identity::same(a, b)
                }
                // prep-N13: identity remains the authoritative owner allocation.
                (Value::Payload(a), Value::Payload(b)) => {
                    std::ptr::eq(a.descriptor(), b.descriptor())
                        && (a.descriptor().spec().protocols.identity)(a).is_some_and(|id| {
                            (b.descriptor().spec().protocols.identity)(b) == Some(id)
                        })
                }
                (Value::Shared(a), Value::Shared(b)) => a.is(b),
                (Value::Str(a), Value::Str(b)) => Arc::ptr_eq(a, b),
                (Value::Bytes(a), Value::Bytes(b)) => Arc::ptr_eq(a, b),

                (Value::Random(a), Value::Random(b)) => Arc::ptr_eq(a, b),

                (Value::Expr(x), Value::Expr(y)) => x == y,
                (Value::Class(x), Value::Class(y)) => x == y,
                (Value::Builtin(x), Value::Builtin(y)) => x == y,
                (Value::Function(x), Value::Function(y)) => x == y,

                _ => false,
            }
        }

        /// A `bool` argument (PyO3's extraction of `bool`).
        fn strict_bool(&self, v: &Value, _name: &str) -> Result<bool> {
            match v {
                Value::Bool(b) => Ok(*b),
                other => Err(NativeError::Core(Error::Type(format!(
                    "'{}' object is not an instance of 'bool'",
                    self.type_name(other)
                )))),
            }
        }
    };
}

pub(in super::super) use methods_2;

macro_rules! methods_3 {
    () => {
        /// `a == b` (objects without a native value compare by the host's
        /// rules; natively, structural equality of expressions).
        fn eq(&self, a: &Value, b: &Value) -> Result<bool> {
            type Equality = fn(&Value, &Value) -> Result<Option<bool>>;
            static OWNERS: std::sync::OnceLock<Vec<&'static Equality>> = std::sync::OnceLock::new();
            for equal in OWNERS.get_or_init(|| crate::registry::services::<Equality>().collect()) {
                if let Some(equal) = equal(a, b)? {
                    return Ok(equal);
                }
            }
            Ok(native_eq(a, b))
        }
    };
}

pub(in super::super) use methods_3;

macro_rules! methods_4 {
    () => {
        /// `bool(a op b)` (`op` one of `<`, `<=`, `>`, `>=`): Python's rich
        /// comparison and truth. Natively: numbers by value, expressions by
        /// SymPy's relational (undecided is the relational `TypeError`), any
        /// other pair Python's `TypeError`.
        fn compare(&self, op: &str, a: &Value, b: &Value) -> Result<bool> {
            native_compare(op, a, b)
        }

        /// Actual rich-comparison result, without an implicit truth conversion.
        /// Runtimes can preserve arbitrary user results and exception identity.
        fn rich_compare(&self, op: &str, a: &Value, b: &Value) -> Result<Value> {
            match op {
                "==" => self.eq(a, b).map(Value::Bool),
                // A native instance's `__ne__` (G31), else the inverse of `==`.
                "!=" if crate::object::instance::of(a).is_some()
                    || crate::object::instance::of(b).is_some() =>
                {
                    crate::object::compare::rich_not_equal(&crate::protocols::native_ctx(), a, b)
                }
                "!=" => self.eq(a, b).map(|equal| Value::Bool(!equal)),
                _ => self.compare(op, a, b).map(Value::Bool),
            }
        }
    };
}

pub(in super::super) use methods_4;
