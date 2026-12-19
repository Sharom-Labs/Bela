//! Neutral scalar projection for integer factoring.
use crate::{Result, Value};
use num_bigint::BigInt;
use bela_polys::densetools::integer_source::FactorHost;
use bela_polys::domain::Coef;

impl FactorHost for super::reversion::Host<'_, '_> {
    fn decode(&self, value: &Value) -> Result<Coef> {
        super::coef_in(self.context, value, self.domain)
    }
    fn index_value(&self, value: &Value) -> Result<BigInt> {
        self.context.host.index_integer(value).map(|n| n.to_big())
    }
    fn attribute(&self, value: &Value, name: &str) -> Result<Value> {
        crate::object::attr::get(self.context, value, name)
    }
    fn integer_scalar(&self, value: &BigInt) -> Value {
        Value::Int(value.clone().into())
    }
}
