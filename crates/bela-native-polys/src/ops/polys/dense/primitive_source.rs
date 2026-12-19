//! Neutral protocols and result/error codecs for source content traversal.
use crate::{Ctx, NativeError, Result, Value};
use bela_polys::domain::Dom;
use bela_polys::euclidtools::source::{EuclidHost, SourceError};

impl EuclidHost for super::reversion::Host<'_, '_> {
    fn repr_source(&self, value: &Value) -> Result<String> {
        self.context.host.repr(value)
    }
    fn equal_source(&self, a: &Value, b: &Value) -> Result<bool> {
        if let Some(result) = self.context.host.runtime_equal(a, b)? {
            return self.context.host.truthy(&result);
        }
        crate::object::compare::equal(self.context, a, b)
    }
    fn intrinsic_integer(&self, value: &Value) -> Result<Option<num_bigint::BigInt>> {
        if self
            .context
            .host
            .instance_of(value, &Value::Builtin("int"))?
        {
            self.context
                .host
                .index_integer(value)
                .map(|n| Some(n.to_big()))
        } else {
            Ok(None)
        }
    }
    fn rational_input(&self, value: &Value) -> Result<bela_polys::pythonrational::Input> {
        crate::ops::polys::pythonrational::input(self.context, value, true)
    }
    fn nominal_type(&self, value: &Value) -> String {
        self.context.host.type_name(value)
    }
    fn ordinary_multiply(&self, a: &Value, b: &Value) -> Result<Value> {
        if let Some(result) = self.context.host.binary_operator("*", a, b)? {
            return Ok(result);
        }
        crate::raw_ops::binary(self.context, crate::Arith::Mul, a, b)
    }
    fn nonnegative(&self, value: &Value) -> Result<bool> {
        self.context.host.compare(">=", value, &Value::int(0))
    }
}
fn error(c: &Ctx<'_>, error: SourceError<NativeError>) -> NativeError {
    use bela_polys::pythonrational::ConstructorHost as _;
    match error {
        SourceError::Protocol(error) => error,
        SourceError::Algebra(error) => super::perr(error),
        SourceError::Rational(error) => crate::ops::polys::pythonrational::Host(c).error(error),
        SourceError::DivisionFailed(message) => {
            super::poly_error("PolynomialDivisionFailed", message)
        }
    }
}
pub fn gcd(c: &Ctx<'_>, f: &Value, g: &Value, level: i64, domain: &Dom) -> Result<Value> {
    let h = super::reversion::Host { context: c, domain };
    bela_polys::euclidtools::source::signed_gcd(&h, f, g, level).map_err(|e| error(c, e))
}
pub fn field_lcm(c: &Ctx<'_>, f: &Value, g: &Value, level: i64, domain: &Dom) -> Result<Value> {
    let h = super::reversion::Host { context: c, domain };
    bela_polys::euclidtools::source::field_lcm(&h, f, g, level).map_err(|e| error(c, e))
}
pub fn content(c: &Ctx<'_>, f: &Value, level: i64, domain: &Dom) -> Result<Value> {
    let h = super::reversion::Host { context: c, domain };
    bela_polys::euclidtools::source::content(&h, f, level).map_err(|e| error(c, e))
}
pub fn primitive(c: &Ctx<'_>, f: &Value, level: i64, domain: &Dom) -> Result<Value> {
    let h = super::reversion::Host { context: c, domain };
    let (content, polynomial) =
        bela_polys::euclidtools::source::primitive(&h, f, level).map_err(|e| error(c, e))?;
    Ok(Value::Tuple(vec![content, polynomial]))
}
