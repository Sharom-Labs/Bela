use super::*;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

// --- coefficient conversion ---

fn map_coeffs(
    ctx: &Ctx<'_>,
    f: &Value,
    u: i64,
    conv: &dyn Fn(&Value) -> Result<Value>,
) -> Result<Value> {
    let it = crate::object::iter::items(ctx, f)?;
    if u == 0 {
        let v = it.iter().map(conv).collect::<Result<Vec<_>>>()?;
        return strip0(ctx, &Value::List(v));
    }
    let v = it
        .iter()
        .map(|c| map_coeffs(ctx, c, u - 1, conv))
        .collect::<Result<Vec<_>>>()?;
    strip_u(ctx, &Value::List(v), u)
}

pub fn normal(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let kd = super::super::super::domains::dom(ctx, k)?;
    map_coeffs(ctx, f, u, &|c| {
        Ok(Value::element(
            &kd,
            crate::elements::new_element(ctx, &kd, std::slice::from_ref(c))?,
        ))
    })
}

pub fn convert(ctx: &Ctx<'_>, f: &Value, u: i64, k0: &Value, k1: &Value) -> Result<Value> {
    let to = super::super::super::domains::dom(ctx, k1)?;
    if k0.is_none() {
        return map_coeffs(ctx, f, u, &|c| {
            Ok(Value::element(&to, crate::elements::convert(ctx, c, &to)?))
        });
    }
    let from = super::super::super::domains::dom(ctx, k0)?;
    if from == to {
        return Ok(f.clone());
    }
    map_coeffs(ctx, f, u, &|c| {
        let a = coef_in(ctx, c, &from)?;
        Ok(Value::element(
            &to,
            to.convert_from(&a, &from)
                .map_err(super::super::super::domains::perr)?,
        ))
    })
}

pub fn from_sympy(ctx: &Ctx<'_>, f: &Value, u: i64, k: &Value) -> Result<Value> {
    let kd = super::super::super::domains::dom(ctx, k)?;
    map_coeffs(ctx, f, u, &|c| {
        Ok(Value::element(
            &kd,
            crate::elements::from_sympy_value(ctx, c, &kd)?,
        ))
    })
}
