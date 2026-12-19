//! Text formatting of dense fraction payloads.
use crate::{Result, Value, ValueExt as _};

pub fn dense_value(
    poly: &bela_polys::densebasic::Dmp,
    domain: &bela_polys::domain::Dom,
) -> Value {
    use bela_polys::densebasic::Dmp;
    Value::List(match poly {
        Dmp::L(cs) => cs
            .iter()
            .map(|c| Value::element(domain, c.clone()))
            .collect(),
        Dmp::N(ps) => ps.iter().map(|p| dense_value(p, domain)).collect(),
    })
}

pub fn dense_plain(value: &Value) -> Result<String> {
    if let Value::List(xs) = value {
        return Ok(format!(
            "[{}]",
            xs.iter()
                .map(dense_plain)
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ));
    }
    value.py_str()
}

pub fn dense_fraction_text(
    num: &bela_polys::densebasic::Dmp,
    den: &bela_polys::densebasic::Dmp,
    domain: &bela_polys::domain::Dom,
) -> Result<String> {
    Ok(format!(
        "DMF({}, {}, {})",
        dense_plain(&dense_value(num, domain))?,
        dense_plain(&dense_value(den, domain))?,
        domain.name()
    ))
}
