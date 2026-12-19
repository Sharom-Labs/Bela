//! Neutral container/scalar bridge for source-tree composition.
use crate::{Ctx, Result, Value, ValueExt as _};
use bela_polys::densebasic::Dmp;
use bela_polys::densetools::composition_source::ComposeHost;
use bela_polys::domain::{Coef, Dom};

impl ComposeHost for super::reversion::Host<'_, '_> {
    fn length(&self, value: &Value) -> Result<usize> {
        self.context.host.sequence_len(value)
    }
    fn item(&self, value: &Value, index: usize) -> Result<Value> {
        crate::object::slot::get_item(self.context, value, &Value::int_u64(index as u64))
    }
    fn trailing(&self, value: &Value) -> Result<Value> {
        crate::object::slot::get_item(self.context, value, &Value::int(-1))
    }
    fn slice(&self, value: &Value, start: usize, stop: Option<usize>) -> Result<Value> {
        let slice = crate::slice::Slice {
            start: Value::int_u64(start as u64),
            stop: stop.map_or(Value::None, |n| Value::int_u64(n as u64)),
            step: Value::None,
            original: None,
        };
        crate::object::slot::get_item(
            self.context,
            value,
            &Value::Slice(std::sync::Arc::new(slice)),
        )
    }
    fn items(&self, value: &Value) -> Result<Vec<Value>> {
        crate::object::iter::items(self.context, value)
    }
    fn list(&self, items: Vec<Value>) -> Value {
        Value::List(items)
    }
    fn convert(&self, value: &Value) -> Result<Value> {
        super::coef_in(self.context, value, self.domain)
            .map(|coef| Value::element(self.domain, coef))
    }
    fn canonical(&self, value: &Value, level: usize) -> Option<Dmp> {
        fn project(value: &Value, level: usize, domain: &Dom) -> Option<Dmp> {
            let Value::List(items) = value else {
                return None;
            };
            if level > 0 {
                if items.is_empty() {
                    return None;
                }
                return items
                    .iter()
                    .map(|v| project(v, level - 1, domain))
                    .collect::<Option<Vec<_>>>()
                    .map(Dmp::N);
            }
            items
                .iter()
                .map(|value| match value {
                    Value::Int(n) if *domain == Dom::ZZ => Some(Coef::Int(n.to_big())),
                    _ => crate::models::transport::elem(value)
                        .filter(|e| e.dom == *domain)
                        .map(|e| e.coef.clone()),
                })
                .collect::<Option<Vec<_>>>()
                .map(Dmp::L)
        }
        project(value, level, self.domain)
    }
    fn publish(&self, value: Dmp) -> Value {
        match value {
            Dmp::L(items) => Value::List(
                items
                    .into_iter()
                    .map(|c| Value::element(self.domain, c))
                    .collect(),
            ),
            Dmp::N(items) => Value::List(items.into_iter().map(|p| self.publish(p)).collect()),
        }
    }
    fn domain(&self) -> &Dom {
        self.domain
    }
    fn inplace(&self, operation: &str, a: &Value, b: &Value) -> Result<Option<Value>> {
        self.context.host.inplace_operator(operation, a, b)
    }
    fn type_error_message<'a>(&self, error: &'a crate::NativeError) -> Option<&'a str> {
        match error {
            crate::NativeError::Core(bela_core::Error::Type(message)) => Some(message),
            _ => None,
        }
    }
    fn type_error(&self, message: String) -> crate::NativeError {
        crate::NativeError::Core(bela_core::Error::Type(message))
    }
}

pub fn compose(c: &Ctx<'_>, f: &Value, g: &Value, level: i64, domain: &Dom) -> Result<Value> {
    let host = super::reversion::Host { context: c, domain };
    bela_polys::densetools::composition_source::compose(&host, f, g, level)
}
