//! Arithmetic host services, expanded at the host declaration.

macro_rules! methods_0 {
    () => {
        fn primitive_arithmetic_value(&self, value: &Value) -> Result<Option<Value>, NativeError> {
            if matches!(value, Value::Foreign(_)) {
                let object = self.obj(value)?;
                if (object.is_instance_of::<pyo3::types::PyTuple>()
                    && !object.is_exact_instance_of::<pyo3::types::PyTuple>())
                    || (object.is_instance_of::<pyo3::types::PySet>()
                        && !object.is_exact_instance_of::<pyo3::types::PySet>())
                    || (object.is_instance_of::<pyo3::types::PyFrozenSet>()
                        && !object.is_exact_instance_of::<pyo3::types::PyFrozenSet>())
                {
                    return Ok(None);
                }
            }
            self.primitive_value(value)
        }
    };
}

pub(in super::super) use methods_0;

macro_rules! methods_1 {
    () => {
        fn div(&self, _ctx: &Context, a: &Value, b: &Value) -> Result<Value, NativeError> {
            operators::div(self, _ctx, a, b)
        }

        fn mul(&self, _ctx: &Context, a: &Value, b: &Value) -> Result<Value, NativeError> {
            operators::mul(self, _ctx, a, b)
        }

        fn unary_operator(&self, op: &str, value: &Value) -> Result<Option<Value>, NativeError> {
            if op != "-" {
                return Ok(None);
            }
            let result = self.obj(value)?.neg().map_err(py_err)?;
            self.returned.borrow_mut().push(result.clone().unbind());
            super::convert::to_value(&result).map(Some).map_err(py_err)
        }
    };
}

pub(in super::super) use methods_1;

macro_rules! methods_2 {
    () => {
        fn inplace_operator(
            &self,
            op: &str,
            a: &Value,
            b: &Value,
        ) -> bela_native::Result<Option<Value>> {
            let operation = match op {
                "+" => pyo3::ffi::PyNumber_InPlaceAdd,
                "-" => pyo3::ffi::PyNumber_InPlaceSubtract,
                "*" => pyo3::ffi::PyNumber_InPlaceMultiply,
                "%" => pyo3::ffi::PyNumber_InPlaceRemainder,
                "&" => pyo3::ffi::PyNumber_InPlaceAnd,
                "|" => pyo3::ffi::PyNumber_InPlaceOr,
                _ => return Ok(None),
            };
            let (a, b) = (self.obj(a)?, self.obj(b)?);
            // SAFETY: live operands, checked CPython numeric-slot result.
            let result =
                unsafe { Bound::from_owned_ptr_or_err(self.py, operation(a.as_ptr(), b.as_ptr())) }
                    .map_err(py_err)?;
            Ok(Some(super::free_groups::raw(result)))
        }

        fn binary_operator(
            &self,
            op: &str,
            a: &Value,
            b: &Value,
        ) -> Result<Option<Value>, NativeError> {
            operators::binary_operator(self, op, a, b)
        }

        fn unary_object(&self, op: &str, value: &Value) -> Result<Option<Value>, NativeError> {
            if !matches!(op, "-" | "abs") {
                return Ok(None);
            }
            let value = self.obj(value)?;
            let result = match op {
                "-" => value.neg(),
                "abs" => value.abs(),
                _ => return Ok(None),
            }
            .map_err(py_err)?;
            Ok(Some(super::free_groups::raw(result)))
        }

        fn binary_object(
            &self,
            op: &str,
            a: &Value,
            b: &Value,
        ) -> Result<Option<Value>, NativeError> {
            let (a, b) = (self.obj(a)?, self.obj(b)?);
            let result = match op {
                "+" => a.add(b),
                "-" => a.sub(b),
                "*" => a.mul(b),
                "/" => a.div(b),
                "//" => a.floor_div(b),
                "**" => a.pow(b, self.py.None()),
                "|" => a.bitor(b),
                _ => return Err(Error::Unsupported(format!("runtime object slot {op}")).into()),
            }
            .map_err(py_err)?;
            Ok(Some(super::free_groups::raw(result)))
        }

        fn rem(&self, _ctx: &Context, a: &Value, b: &Value) -> Result<Value, NativeError> {
            operators::rem(self, _ctx, a, b)
        }

        fn rem_verbatim(&self, _ctx: &Context, a: &Value, b: &Value) -> Result<Value, NativeError> {
            operators::rem_verbatim(self, _ctx, a, b)
        }

        fn add(&self, _ctx: &Context, items: Vec<Value>) -> Result<Value, NativeError> {
            operators::add(self, _ctx, items)
        }

        fn as_coeff_mul(
            &self,
            _ctx: &Context,
            e: &Value,
            rational: bool,
        ) -> Result<(Value, Value), NativeError> {
            operators::as_coeff_mul(self, _ctx, e, rational)
        }
    };
}

pub(in super::super) use methods_2;
