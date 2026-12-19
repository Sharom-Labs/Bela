//! Scalar protocol bridge for the owner's Hensel precision branches.
use crate::{NativeError, Result, Value, ValueExt as _};
use bela_polys::densetools::integer_source::HenselHost;
use bela_polys::densetools::reversion::Precision;
use bela_polys::domain::Coef;

impl HenselHost for super::reversion::Host<'_, '_> {
    fn coefficient(&self, value: &Coef) -> Value {
        Value::element(self.domain, value.clone())
    }
    fn prime(&self, value: u64) -> Value {
        Value::int_u64(value)
    }
    fn integer(&self, value: &Value) -> Result<Value> {
        self.context.host.int(value).map(Value::Int)
    }
    fn float_repr(&self, value: f64) -> Result<String> {
        crate::object::repr::of(self.context, &Value::Float(value))
    }
    fn precision(&self, value: &Value) -> Result<Precision> {
        if matches!(value, Value::None | Value::List(_) | Value::Tuple(_)) {
            return Ok(Precision::NonNumber(self.context.host.type_name(value)));
        }
        super::reversion::precision(self.context, value)
    }
    fn power(&self, a: &Value, b: &Value) -> Result<Value> {
        if let Some(value) = self.context.host.binary_operator("**", a, b)? {
            return Ok(value);
        }
        if let Value::Int(base) = a {
            let exponent = match b {
                Value::Int(n) => Some(n.to_big()),
                Value::Bool(n) => Some(num_bigint::BigInt::from(u8::from(*n))),
                _ => None,
            };
            if let Some(exponent) = exponent {
                return Ok(
                    match bela_core::number::python_int_power::power(
                        &base.to_big(),
                        &exponent,
                        None,
                    )? {
                        bela_core::number::python_int_power::Output::Integer(n) => {
                            Value::Int(n.into())
                        }
                        bela_core::number::python_int_power::Output::Float(n) => Value::Float(n),
                    },
                );
            }
            if let Value::Float(exponent) = b {
                let base = bela_core::number::python_float::from_integer(&base.to_big())?;
                let output = bela_core::number::python_float_power::power(base, *exponent)?;
                let bela_core::number::python_float_power::Output::Float(value) = output else {
                    unreachable!("the projected prime is nonnegative")
                };
                return Ok(Value::Float(value));
            }
        }
        Err(NativeError::Core(bela_core::Error::Type(format!(
            "unsupported operand type(s) for ** or pow(): '{}' and '{}'",
            self.context.host.type_name(a),
            self.context.host.type_name(b)
        ))))
    }
    fn less(&self, a: &Value, b: &Value) -> Result<bool> {
        self.context.host.compare("<", a, b)
    }
}
