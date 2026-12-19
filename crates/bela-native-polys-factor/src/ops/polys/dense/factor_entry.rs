//! Result and error codecs for integer factoring.
use crate::{Ctx, NativeError, Result, Value};
use bela_polys::domain::Dom;
use bela_polys_factor::factortools::factor_source::FactorError;

pub fn factor(c: &Ctx<'_>, f: &Value, domain: &Dom) -> Result<Value> {
    let host = super::reversion::Host { context: c, domain };
    let (content, factors) = bela_polys_factor::factortools::factor_source::factor(&host, f)
        .map_err(|error| match error {
            FactorError::Protocol(error) => error,
            FactorError::Algebra(error) => super::perr(error),
            FactorError::DegreeCheck => {
                NativeError::Core(bela_core::Error::Assertion(String::new()))
            }
            FactorError::Index => {
                NativeError::Core(bela_core::Error::Index("list index out of range".into()))
            }
        })?;
    Ok(Value::Tuple(vec![
        content,
        Value::List(
            factors
                .into_iter()
                .map(|(factor, multiplicity)| {
                    Value::Tuple(vec![factor, Value::int_u64(multiplicity as u64)])
                })
                .collect(),
        ),
    ]))
}
