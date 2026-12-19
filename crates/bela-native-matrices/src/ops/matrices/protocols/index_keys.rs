//! Matrix key normalization over the shared slice codec.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static KEY2IJ: Op = super::method(
    "MatrixBase.key2ij",
    "sympy.matrices.matrixbase.MatrixBase.key2ij",
    &[pos("self", Ty::Matrix), pos("key", Ty::Any)],
    Ty::Any,
    key2ij,
);
pub static KEY2BOUNDS: Op = super::method(
    "MatrixBase.key2bounds",
    "sympy.matrices.matrixbase.MatrixBase.key2bounds",
    &[pos("self", Ty::Matrix), pos("keys", Ty::Any)],
    Ty::Any,
    key2bounds,
);
pub fn index(ctx: &Ctx<'_>, key: &Value, n: usize) -> Result<usize> {
    let mut value = match ctx.host.index_integer(key) {
        Ok(i) => i.to_big(),
        Err(_) => {
            return Err(Error::Index(format!("Invalid index a[{}]", ctx.host.repr(key)?)).into());
        }
    };
    if value < 0.into() {
        value += n;
    }
    if value < 0.into() || value >= n.into() {
        return Err(Error::Index(format!("Index out of range: a[{value}]")).into());
    }
    use num_traits::ToPrimitive;
    Ok(value.to_usize().expect("bounded matrix index"))
}
fn key2ij(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (rows, cols) = ctx.host.matrix_dimensions(&a.value(0))?;
    let key = a.value(1);
    if ctx.host.is_sequence(&key)? {
        if ctx.host.sequence_len(&key)? != 2 {
            return Err(Error::Type("key must be a sequence of length 2".into()).into());
        }
        let mut out = Vec::new();
        for (i, n) in [rows, cols].into_iter().enumerate() {
            let k = ctx.host.sequence_item(&key, i)?;
            out.push(if matches!(k, Value::Slice(_)) {
                k
            } else {
                Value::int(index(ctx, &k, n)? as i64)
            });
        }
        return Ok(Value::List(out));
    }
    if let Value::Slice(s) = &key {
        let (start, stop, _) = s.indices(ctx, &(rows * cols).into())?;
        return Ok(Value::Tuple(vec![
            Value::Int(start.into()),
            Value::Int(stop.into()),
        ]));
    }
    let k = index(ctx, &key, rows * cols)?;
    if cols == 0 {
        return Err(Error::ZeroDivision("integer division or modulo by zero".into()).into());
    }
    Ok(Value::Tuple(vec![
        Value::int((k / cols) as i64),
        Value::int((k % cols) as i64),
    ]))
}
fn key2bounds(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (rows, cols) = ctx.host.matrix_dimensions(&a.value(0))?;
    let keys = a.value(1);
    // SymPy first consumes the iterable to classify every item, then
    // unpacks the two booleans, and only afterward indexes the original.
    let iterator = ctx.host.iterator(&keys)?;
    let mut slices = Vec::new();
    while let Some(key) = ctx.host.next_item(&iterator)? {
        slices.push(matches!(key, Value::Slice(_)));
    }
    let count = slices.len();
    if count < 2 {
        return Err(Error::InvalidArgument(format!(
            "not enough values to unpack (expected 2, got {count})"
        ))
        .into());
    }
    if count > 2 {
        return Err(Error::InvalidArgument("too many values to unpack (expected 2)".into()).into());
    }
    let mut out = Vec::new();
    for (i, n) in [rows, cols].into_iter().enumerate() {
        if slices[i] {
            if n == 0 {
                out.extend([Value::int(0), Value::int(0)]);
                continue;
            }
            let key = ctx.host.sequence_item(&keys, i)?;
            let Value::Slice(s) = key else {
                return Err(Error::Type("expected a slice".into()).into());
            };
            let (start, stop, _) = s.indices(ctx, &n.into())?;
            out.extend([Value::Int(start.into()), Value::Int(stop.into())]);
        } else {
            let key = ctx.host.sequence_item(&keys, i)?;
            let k = index(ctx, &key, n)? as i64;
            out.extend([Value::int(k), Value::int(k + 1)]);
        }
    }
    Ok(Value::Tuple(out))
}
