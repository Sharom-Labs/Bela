//! Shared PolyMatrix operations over the existing portable Risch record.
//! The Python carrier remains a view codec; there is no second matrix model.
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
#[allow(unused_imports)]
use bela_native_poly_values::ValueExt as _;
use bela_polytools::polymatrix::PolyMatrix;
use bela_polytools::prelude::PolymatrixContext as _;

use bela_native_integrals::ops::risch_values::{matrix, matrix_value};

fn items(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match v {
        Value::List(v) | Value::Tuple(v) => Ok(v.clone()),
        _ => c
            .host
            .iter_items(v, false)?
            .ok_or_else(|| Error::Type("expected an iterable".into()).into()),
    }
}
fn exprs(c: &Ctx<'_>, v: &Value) -> Result<Vec<bela_core::Expr>> {
    items(c, v)?.iter().map(|v| c.convert(v)).collect()
}
fn dim(c: &Ctx<'_>, a: &Args, index: usize) -> Result<usize> {
    usize::try_from(c.index_big(&a.value(index), "matrix dimension")?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into())
}
fn out(c: &Ctx<'_>, m: PolyMatrix) -> Value {
    matrix_value(c.core, m)
}
fn string(c: &Ctx<'_>, a: &Args, index: usize) -> Result<String> {
    match a.value(index) {
        Value::Str(name) => Ok(name.to_string()),
        other => c
            .host
            .str_arg(&other)
            .ok_or_else(|| Error::Type("expected a string".into()).into()),
    }
}
macro_rules! op {
    ($id:ident, $name:literal, [$($arg:literal),*], $body:expr) => {
        pub static $id: Op = Op::function(
            concat!("_slim_ma1_pm_", $name),
            concat!("sympy_bela._runtime._slim_ma1_pm_", $name),
            &[$(pos($arg, Ty::Any)),*], Ty::Any, $body,
        );
    }
}
op!(
    FROM_EXPRS,
    "from_exprs",
    ["rows", "cols", "items", "gens"],
    |c, a| {
        let values = exprs(c, &a.value(2))?;
        let gens = exprs(c, &a.value(3))?;
        Ok(out(
            c,
            c.core
                .pm_from_exprs(dim(c, a, 0)?, dim(c, a, 1)?, &values, &gens)?,
        ))
    }
);
op!(
    FROM_POLYS,
    "from_polys",
    ["rows", "cols", "items"],
    |c, a| {
        let values = items(c, &a.value(2))?
            .iter()
            .map(|v| bela_native_integrals::ops::risch::poly(c, v, "rep"))
            .collect::<Result<Vec<_>>>()?;
        Ok(out(
            c,
            c.core
                .pm_from_polys(dim(c, a, 0)?, dim(c, a, 1)?, &values)?,
        ))
    }
);
op!(
    WITH_RING,
    "with_ring",
    ["rows", "cols", "items", "gens", "domain"],
    |c, a| {
        let Some(domain) = bela_native_poly_values::models::transport::domain(&a.value(4)).cloned()
        else {
            return Err(Error::Type("expected a polynomial domain".into()).into());
        };
        Ok(out(
            c,
            with_ring_data(
                c,
                dim(c, a, 0)?,
                dim(c, a, 1)?,
                &a.value(2),
                &a.value(3),
                &domain,
            )?,
        ))
    }
);
op!(ZEROS, "zeros", ["rows", "cols", "gens"], |c, a| {
    Ok(out(
        c,
        c.core
            .pm_zeros(dim(c, a, 0)?, dim(c, a, 1)?, &exprs(c, &a.value(2))?),
    ))
});
op!(EYE, "eye", ["size", "gens"], |c, a| {
    Ok(out(
        c,
        c.core.pm_eye(dim(c, a, 0)?, &exprs(c, &a.value(1))?),
    ))
});
op!(UNARY, "unary", ["matrix", "name"], |c, a| {
    let m = matrix(c, &a.value(0))?;
    let result = match string(c, a, 1)?.as_str() {
        "neg" => c.core.pm_neg(&m),
        "transpose" => c.core.pm_transpose(&m),
        name => {
            return Err(Error::InvalidArgument(format!(
                "unknown polynomial matrix operation {name}"
            ))
            .into());
        }
    };
    Ok(out(c, result))
});
op!(BINARY, "binary", ["left", "right", "name"], |c, a| {
    let left = matrix(c, &a.value(0))?;
    let right = matrix(c, &a.value(1))?;
    let result = match string(c, a, 2)?.as_str() {
        "add" => c.core.pm_add(&left, &right)?,
        "sub" => c.core.pm_sub(&left, &right)?,
        "mul" => c.core.pm_mul(&left, &right)?,
        "row_join" => c.core.pm_row_join(&left, &right)?,
        "col_join" => c.core.pm_col_join(&left, &right)?,
        name => {
            return Err(Error::InvalidArgument(format!(
                "unknown polynomial matrix operation {name}"
            ))
            .into());
        }
    };
    Ok(out(c, result))
});
op!(SCALAR, "scalar", ["matrix", "scalar", "divide"], |c, a| {
    let m = matrix(c, &a.value(0))?;
    let scalar = c.convert(&a.value(1))?;
    Ok(out(
        c,
        if c.truthy(&a.value(2))? {
            c.core.pm_div(&m, &scalar)?
        } else {
            c.core.pm_scale(&m, &scalar)?
        },
    ))
});
op!(SLICE, "slice", ["matrix", "rows", "cols"], |c, a| {
    let m = matrix(c, &a.value(0))?;
    let indices = |index| {
        items(c, &a.value(index))?
            .iter()
            .map(|v| {
                usize::try_from(c.index_big(v, "matrix index")?).map_err(|_| {
                    Error::Overflow("can't convert negative int to unsigned".into()).into()
                })
            })
            .collect::<Result<Vec<_>>>()
    };
    Ok(out(c, c.core.pm_slice(&m, &indices(1)?, &indices(2)?)))
});
op!(RREF, "rref", ["matrix"], |c, a| {
    let (m, pivots) = c.core.pm_rref(&matrix(c, &a.value(0))?)?;
    Ok(Value::Tuple(vec![
        out(c, m),
        Value::List(pivots.into_iter().map(|i| Value::int(i as i64)).collect()),
    ]))
});
op!(NULLSPACE, "nullspace", ["matrix"], |c, a| {
    Ok(Value::List(
        c.core
            .pm_nullspace(&matrix(c, &a.value(0))?)?
            .into_iter()
            .map(|m| out(c, m))
            .collect(),
    ))
});
op!(RANK, "rank", ["matrix"], |c, a| {
    Ok(Value::int(c.core.pm_rank(&matrix(c, &a.value(0))?)? as i64))
});
op!(EXPRS, "exprs", ["matrix"], |c, a| {
    Ok(Value::List(
        c.core
            .pm_exprs(&matrix(c, &a.value(0))?)
            .into_iter()
            .map(Value::Expr)
            .collect(),
    ))
});
op!(REPR, "repr", ["matrix"], |c, a| {
    Ok(Value::Str(c.core.pm_repr(&matrix(c, &a.value(0))?).into()))
});
/// Constructor normalization shared by the private Python carrier and C op.
/// Values are carrier codecs here; the existing engine owns the matrix/ring.
pub fn with_ring_data(
    c: &Ctx<'_>,
    rows: usize,
    cols: usize,
    values: &Value,
    gens: &Value,
    domain: &bela_polys::domain::Dom,
) -> Result<PolyMatrix> {
    let values = items(c, values)?
        .iter()
        .map(|v| match v {
            Value::Payload(__n16_payload_0)
                if bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .is_some() =>
            {
                let poly = bela_native_poly_values::models::transport::POLY
                    .borrow(&__n16_payload_0)
                    .expect("checked descriptor");
                Ok(Ok(poly.poly.clone()))
            }
            other => c.convert(other).map(Err),
        })
        .collect::<Result<Vec<_>>>()?;
    let gens = exprs(c, gens)?;
    Ok(c.core.pm_with_ring(rows, cols, &values, &gens, domain)?)
}

crate::register_ops! {
    FROM_EXPRS, FROM_POLYS, WITH_RING, ZEROS, EYE, UNARY, BINARY, SCALAR,
    SLICE, RREF, NULLSPACE, RANK, EXPRS, REPR,
}
