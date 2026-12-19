//! Neutral scalar protocol bridge for the engine's raw reversion traversal.
use crate::ValueExt as _;
use crate::{Ctx, NativeError, Result, Value};
use bela_polys::densetools::reversion::{Precision, RevertError, RevertHost};
use bela_polys::domain::Dom;

pub struct Host<'a, 'ctx> {
    pub context: &'a Ctx<'ctx>,
    pub domain: &'a Dom,
}
impl RevertHost for Host<'_, '_> {
    type Scalar = Value;
    type Error = NativeError;
    fn zero(&self) -> Value {
        Value::element(self.domain, self.domain.zero())
    }
    fn one(&self) -> Value {
        Value::element(self.domain, self.domain.one())
    }
    fn two(&self) -> Value {
        Value::element(self.domain, self.domain.from_int(2))
    }
    fn integer_one(&self) -> Value {
        Value::int(1)
    }
    fn truth(&self, a: &Value) -> Result<bool> {
        self.context.host.truthy(a)
    }
    fn equal(&self, a: &Value, b: &Value) -> Result<bool> {
        crate::raw_ops::equal_objects(self.context, a, b)
    }
    fn neg(&self, a: &Value) -> Result<Value> {
        crate::raw_ops::negate(self.context, a)
    }
    fn add(&self, a: &Value, b: &Value) -> Result<Value> {
        crate::raw_ops::binary(self.context, crate::Arith::Add, a, b)
    }
    fn sub(&self, a: &Value, b: &Value) -> Result<Value> {
        crate::raw_ops::binary(self.context, crate::Arith::Sub, a, b)
    }
    fn mul(&self, a: &Value, b: &Value) -> Result<Value> {
        crate::raw_ops::binary(self.context, crate::Arith::Mul, a, b)
    }
    fn div(&self, a: &Value, b: &Value) -> Result<Value> {
        if let Some(value) = self.context.host.binary_operator("/", a, b)? {
            return Ok(value);
        }
        // The neutral host has no PythonMPQ reflected division slot. Keep the
        // exact coefficient type for int / MPQ and MPQ / MPQ, rather than
        // falling back to symbolic division and returning expression leaves.
        let qq = |value: &Value| {
            crate::models::transport::elem(value)
                .filter(|element| element.dom == Dom::QQ)
                .map(|element| element.coef.clone())
        };
        let left = qq(a);
        let right = qq(b);
        if left.is_some() || right.is_some() {
            let integer = |value: &Value| match value {
                Value::Int(n) => Some(Dom::QQ.from_int(n.to_big())),
                Value::Bool(b) => Some(Dom::QQ.from_int(u8::from(*b))),
                _ => None,
            };
            if let (Some(a), Some(b)) = (left.or_else(|| integer(a)), right.or_else(|| integer(b)))
            {
                let quotient = Dom::QQ.exquo(&a, &b).map_err(|error| match error {
                    bela_polys::domain::PolyError::ZeroDivision => {
                        bela_core::Error::ZeroDivision("division by zero".into())
                    }
                    error => bela_core::Error::Polynomial(error.to_string()),
                })?;
                return Ok(Value::element(&Dom::QQ, quotient));
            }
        }
        if matches!(a, Value::Int(_) | Value::Float(_) | Value::Bool(_))
            && matches!(b, Value::Int(_) | Value::Float(_) | Value::Bool(_))
        {
            crate::context::numeric_routing::quotient(self.context, a, b)
        } else {
            crate::raw_ops::true_divide(self.context, a, b)
        }
    }
    fn floor_div(&self, a: &Value, b: &Value) -> Result<Value> {
        crate::raw_ops::floor_divide(self.context, a, b)
    }
    fn remainder(&self, a: &Value, b: &Value) -> Result<Value> {
        crate::raw_ops::remainder(self.context, a, b)
    }
    fn square(&self, a: &Value) -> Result<Value> {
        crate::raw_ops::natural_power(self.context, a, 2)
    }
}

pub fn error(error: RevertError<NativeError>, domain: &Dom) -> NativeError {
    match error {
        RevertError::Protocol(error) => error,
        RevertError::Algebra(error) => super::tools::revert_err(error, domain),
    }
}

pub fn precision(c: &Ctx<'_>, value: &Value) -> Result<Precision> {
    if c.string_value(value).is_some() {
        return Ok(Precision::NonNumber("str".into()));
    }
    if let Value::Float(value) = value {
        return Ok(Precision::Float(*value));
    }
    if let Ok(value) = c.host.index_integer(value) {
        return Ok(Precision::Integer(value.to_big()));
    }
    Ok(Precision::Float(c.host.float(value)?))
}

pub fn polynomial(c: &Ctx<'_>, f: &Value, n: &Value, k: &Dom) -> Result<Value> {
    use bela_polys::densetools::reversion;
    if !reversion::supported(k) {
        let n = super::usize_arg(c, n, "n")?;
        let f = super::dup_in(c, f, k)?;
        return super::IntoVal::val(
            bela_polys::densetools::dup_revert(&f, n, k)
                .map_err(|e| super::tools::revert_err(e, k))?,
            c,
            Some(k),
        );
    }
    let host = Host {
        context: c,
        domain: k,
    };
    let out = reversion::revert(
        &host,
        || {
            if c.host.truthy(f)? {
                crate::object::slot::get_item(c, f, &Value::int(-1))
            } else {
                Ok(host.zero())
            }
        },
        || {
            let iterator = crate::object::iter::of(c, f)?;
            let mut values = vec![];
            while let Some(value) = c.host.next_object(&iterator)? {
                values.push(value);
            }
            Ok(values)
        },
        k.is_field(),
        || precision(c, n),
    )
    .map_err(|e| error(e, k))?;
    Ok(Value::List(out))
}
