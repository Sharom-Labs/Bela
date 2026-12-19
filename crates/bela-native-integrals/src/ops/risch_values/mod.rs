//! Portable nominal polynomial-matrix records (no interpreter-owned fields).
use crate::runtime_object::RuntimeObject;
use crate::{Ctx, Result, Value};
use std::sync::Arc;
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polytools::polymatrix::PolyMatrix;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

pub const MATRIX_CLASS: &str = "sympy.polys.polymatrix.MutablePolyDenseMatrix";

pub fn matrix_value(_core: &bela_core::Context, m: PolyMatrix) -> Value {
    Value::RuntimeObject(Arc::new(RuntimeObject {
        class: MATRIX_CLASS.into(),
        fields: vec![
            ("rows".into(), Value::int_u64(m.rows as u64)),
            ("cols".into(), Value::int_u64(m.cols as u64)),
            (
                "gens".into(),
                Value::List(m.gens.into_iter().map(Value::Expr).collect()),
            ),
            ("domain".into(), Value::Domain(m.dom)),
            (
                "data".into(),
                Value::List(m.data.into_iter().map(|p| Value::poly(p, false)).collect()),
            ),
        ],
        text: None,
        original: None,
    }))
}

pub fn matrix(ctx: &Ctx<'_>, v: &Value) -> Result<PolyMatrix> {
    let owned;
    let v = if matches!(v,Value::RuntimeObject(o) if o.class==MATRIX_CLASS) {
        v
    } else {
        owned = ctx.host.get_attr(v, "_m")?;
        &owned
    };
    let Value::RuntimeObject(o) = v else {
        return Err(Error::Type("expected a polynomial matrix".into()).into());
    };
    if o.class != MATRIX_CLASS {
        return Err(Error::Type("expected a polynomial matrix".into()).into());
    }
    let mut matrix = decode_matrix(o)?;
    matrix.gens = matrix
        .gens
        .iter()
        .map(|g| ctx.core.import(g))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    for polynomial in &mut matrix.data {
        polynomial.gens = matrix.gens.clone();
    }
    Ok(matrix)
}

/// Decode trusted adapter snapshots or validated C runtime records. No math.
pub fn decode_matrix(o: &RuntimeObject) -> Result<PolyMatrix> {
    let dimension = |name| -> Result<usize> {
        let Value::Int(n) = o.attribute(name)? else {
            return Err(Error::Type("matrix dimension must be an integer".into()).into());
        };
        usize::try_from(n.to_big())
            .map_err(|_| Error::Overflow("matrix dimension out of range".into()).into())
    };
    let (rows, cols) = (dimension("rows")?, dimension("cols")?);
    let Value::List(gens) = o.attribute("gens")? else {
        return Err(Error::Type("matrix generators must be a list".into()).into());
    };
    let gens = gens
        .into_iter()
        .map(|v| match v {
            Value::Expr(e) => Ok(e),
            _ => Err(Error::Type("matrix generator must be an expression".into())),
        })
        .collect::<std::result::Result<Vec<_>, Error>>()?;
    let __n16_source_80 = o.attribute("domain")?;
    let Some(dom) = bela_native_polys::models::transport::domain(&__n16_source_80) else {
        return Err(Error::Type("matrix domain is required".into()).into());
    };
    let Value::List(data) = o.attribute("data")? else {
        return Err(Error::Type("matrix entries must be a list".into()).into());
    };
    let data = data
        .into_iter()
        .map(|v| match v {
            Value::Payload(__n16_payload_0)
                if bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let p = bela_native_polys::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(p.poly.clone())
            }
            _ => Err(Error::Type("matrix entry must be a polynomial".into())),
        })
        .collect::<std::result::Result<Vec<_>, Error>>()?;
    if rows.checked_mul(cols) != Some(data.len())
        || data.iter().any(|p| p.gens != gens || p.dom != *dom)
    {
        return Err(Error::InvalidArgument("invalid polynomial matrix record".into()).into());
    }
    Ok(PolyMatrix {
        rows,
        cols,
        gens,
        dom: dom.clone(),
        data,
    })
}

pub static MATRIX_BUILD: crate::Op = crate::Op::function(
    "_polymatrix_build",
    "sympy_bela._runtime.polymatrix_build",
    &[
        crate::op::pos("rows", crate::op::Ty::Any),
        crate::op::pos("cols", crate::op::Ty::Any),
        crate::op::pos("items", crate::op::Ty::Any),
    ],
    crate::op::Ty::Any,
    |ctx, a| {
        let rows = usize::try_from(a.int(ctx, 0)?)
            .map_err(|_| Error::InvalidArgument("negative matrix dimension".into()))?;
        let cols = usize::try_from(a.int(ctx, 1)?)
            .map_err(|_| Error::InvalidArgument("negative matrix dimension".into()))?;
        let value = a.value(2);
        let items = match value {
            Value::List(xs) | Value::Tuple(xs) => xs,
            _ => ctx
                .host
                .iter_items(&value, false)?
                .ok_or_else(|| Error::Type("matrix entries must be iterable".into()))?,
        };
        let items = items
            .iter()
            .map(|p| super::risch::poly(ctx, p, "rep"))
            .collect::<Result<Vec<_>>>()?;
        Ok(matrix_value(
            ctx.core,
            ctx.detached(|| ctx.core.pm_from_polys(rows, cols, &items))?,
        ))
    },
);
