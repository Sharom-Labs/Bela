//! Matrix transports shared by MA1 kernels, never a second storage model.
use crate::error::NativeError;
use crate::object::{base, slot};
use crate::{Ctx, Result, Value};
use bela_core::matrix_data::{Matrix, MatrixError};
use bela_core::{Error, Expr};

pub fn items(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    match value {
        Value::List(items) | Value::Tuple(items) => Ok(items.clone()),
        _ => {
            let iterator = c.host.iterator(value)?;
            let mut values = Vec::new();
            while let Some(value) = c.host.next_object(&iterator)? {
                values.push(value);
            }
            Ok(values)
        }
    }
}

pub fn map_items<T>(
    c: &Ctx<'_>,
    value: &Value,
    mut convert: impl FnMut(Value) -> Result<T>,
) -> Result<Vec<T>> {
    let iterator = c.host.iterator(value)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_object(&iterator)? {
        out.push(convert(value)?);
    }
    Ok(out)
}

pub fn exprs(c: &Ctx<'_>, value: &Value) -> Result<Vec<Expr>> {
    map_items(c, value, |value| c.convert(&value))
}

pub fn flat(c: &Ctx<'_>, value: &Value) -> Result<Matrix> {
    // Python's former Flat binding was exactly (usize, usize, Vec<Basic>).
    // This is a typed transport, not constructor input: bulk projection is
    // safe here; constructor readers retain raw identity and callback order.
    let fields = match value {
        Value::Foreign(_) => match c.host.iter_items(value, false)? {
            Some(fields) => fields,
            None => items(c, value)?,
        },
        _ => items(c, value)?,
    };
    let [rows, cols, values] = fields.as_slice() else {
        return Err(Error::Type("expected a matrix triple".into()).into());
    };
    let size = |v: &Value| -> Result<usize> {
        usize::try_from(c.index_big(v, "matrix dimension")?)
            .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()).into())
    };
    let (rows, cols) = (size(rows)?, size(cols)?);
    let values = items(c, values)?;
    if values.len() != rows * cols {
        return Err(Error::InvalidArgument("matrix data length".into()).into());
    }
    Ok(Matrix::new(
        rows,
        cols,
        values.iter().map(|v| c.convert(v)).collect::<Result<_>>()?,
    ))
}

pub fn flat_value(m: Matrix) -> Value {
    Value::Tuple(vec![
        Value::int_u64(m.rows as u64),
        Value::int_u64(m.cols as u64),
        Value::List(m.data.into_iter().map(Value::Expr).collect()),
    ])
}

pub fn matrix_error(error: MatrixError) -> NativeError {
    let error = bela_core::take_pending_error().map_or(error, MatrixError::Core);
    if matches!(&error,MatrixError::PrecisionExhausted(message) if message.is_empty()) {
        // The old adapter used PrecisionExhausted(), not PrecisionExhausted("").
        return NativeError::Raised {
            module: "sympy.core.evalf",
            class: "PrecisionExhausted",
            args: vec![],
            message: String::new(),
        };
    }
    error.into()
}

pub fn string(c: &Ctx<'_>, value: &Value) -> Result<String> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        other => c
            .host
            .str_arg(other)
            .ok_or_else(|| Error::Type("expected a string".into()).into()),
    }
}

pub fn global(c: &Ctx<'_>, module: &str, name: &str, fallback: Value) -> Result<Value> {
    base::global_value(c, module, name, fallback)
}

pub fn instance(c: &Ctx<'_>, value: &Value, module: &str, name: &str) -> Result<bool> {
    c.host
        .instance_of(value, &global(c, module, name, Value::Class(name.into()))?)
}

pub fn index(c: &Ctx<'_>, value: &Value, i: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int(i as i64))
}

pub fn fuzzy(value: Option<bool>) -> Value {
    value.map_or(Value::None, Value::Bool)
}
