//! Boundary conversion shared by coordinate and region operations.
use super::*;
use crate::context::readers::list;
use bela_core::{Compound, Expr, Node};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_vector::implicit_region::RegionParam;

pub fn optional_expr(c: &Ctx<'_>, value: &Value) -> Result<Option<Expr>> {
    if value.is_none() {
        Ok(None)
    } else {
        c.convert(value).map(Some)
    }
}

pub fn names(c: &Ctx<'_>, value: &Value, label: &str) -> Result<Option<[String; 3]>> {
    if value.is_none() {
        return Ok(None);
    }
    let items = list(c, value)?;
    let message = format!("{label} must be an iterable of 3 string-types");
    if items.len() != 3 {
        return Err(Error::InvalidArgument(message).into());
    }
    let mut result: [String; 3] = Default::default();
    for (out, item) in result.iter_mut().zip(items) {
        *out = c
            .string(&item, label)
            .map_err(|_| Error::Type(message.clone()))?;
    }
    Ok(Some(result))
}

pub fn region_params(c: &Ctx<'_>, value: &Value) -> Result<Vec<RegionParam>> {
    if value.is_none() {
        return Ok(vec![
            RegionParam::Name("t".into()),
            RegionParam::Name("s".into()),
        ]);
    }
    let tuple = c.host.is_tuple(value)?
        || matches!(value, Value::Expr(e) if matches!(e.node(), Node::Compound(Compound::Tuple, _)));
    let values = if tuple {
        list(c, value)?
    } else {
        vec![value.clone()]
    };
    values
        .iter()
        .map(|item| match c.string_value(item) {
            Some(name) => Ok(RegionParam::Name(name)),
            None => Ok(RegionParam::Symbol(c.convert(item)?)),
        })
        .collect()
}

type Transformation = (
    Option<Expr>,
    Option<bela_core::matrix_data::Matrix>,
    Option<Expr>,
);
pub fn transformation(c: &Ctx<'_>, value: &Value) -> Result<Transformation> {
    if value.is_none() {
        return Ok((None, None, None));
    }
    if let Some(name) = c.string_value(value) {
        return Ok((Some(c.core.str_atom(&name)), None, None));
    }
    if let Ok(e) = c.convert(value) {
        if bela_vector::coordsys::is_lambda(&e) || matches!(e.node(), Node::Str(_)) {
            return Ok((Some(e), None, None));
        }
    }
    if c.host.is_callable(value) {
        let vars = ["x1", "x2", "x3"]
            .iter()
            .map(|name| c.core.dummy(Some(name), &[], None))
            .collect::<bela_core::Result<Vec<_>>>()?;
        let body = c
            .host
            .call_object(value, vars.iter().cloned().map(Value::Expr).collect())?;
        let lambda = c
            .core
            .lambda_new(&c.core.tuple(&vars)?, &c.sympify_expr(&body)?)?;
        return Ok((Some(lambda), None, None));
    }
    let items = list(c, value)?;
    let first = items
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    let second = items
        .get(1)
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    if c.host.is_explicit_matrix(first) {
        return Ok((None, Some(c.host.matrix(first)?), Some(c.convert(second)?)));
    }
    Ok((
        Some(
            c.core
                .lambda_new(&c.sympify_expr(first)?, &c.sympify_expr(second)?)?,
        ),
        None,
        None,
    ))
}
