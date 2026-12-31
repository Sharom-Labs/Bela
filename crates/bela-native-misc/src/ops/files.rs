//! `to_bytes` and `from_bytes`: values as files that later releases can
//! read (`docs/file-format.md`). The format is in `bela-serialization`.
//!
//! [`Value`]s have no identity, and a list that occurs twice is one object
//! of a runtime. So a runtime may convert its own objects, through
//! [`TAKE`] and [`GIVE`]; the conversions here are for callers without one.

use std::sync::Arc;

use bela_core::Error;
use bela_core::matrix_data::{Matrix, MatrixStorage};
use bela_core::raw::FunctionRef;
use bela_native_matrix_support::{MatrixClass, values as matrices};
use bela_serialization::{self as files, Entries, Shared, Value as Stored, Values};

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Ty, pos};
use crate::payload::{Attempt, CapabilityRequest, CapabilitySpec};
use crate::value::Value;

pub static TO_BYTES: Op = Op::function(
    "to_bytes",
    "sympy_bela._files.to_bytes",
    &[pos("value", Ty::Any)],
    Ty::Any,
    to_bytes,
)
.borrow_objects()
.source_documentation(Some(
    "Turn an expression into bytes that every later version of Bela can read.

``value`` can be an expression, equation, set, matrix, or polynomial, a plain
Python value such as a number or string, or a tuple, list, dict, or set of
all these. ``from_bytes`` gives it back in every detail.

What can't be stored, such as an object of your own class, raises a
``TypeError`` that says what it is. A value beyond a limit of the format
raises a ``ValueError``.

Examples
========

>>> from sympy_bela import from_bytes, to_bytes
>>> from sympy_bela.sympy import sin, symbols
>>> x = symbols(\"x\")
>>> data = to_bytes({\"f\": sin(x), \"df\": sin(x).diff(x)})
>>> from_bytes(data)[\"df\"]
cos(x)
",
));

pub static FROM_BYTES: Op = Op::function(
    "from_bytes",
    "sympy_bela._files.from_bytes",
    &[pos("data", Ty::Any)],
    Ty::Any,
    from_bytes,
)
.source_documentation(Some(
    "Give back the value that ``to_bytes`` turned into bytes.

``data`` is a ``bytes`` object; anything else raises a ``TypeError``. Loading
never runs code from it, unlike ``pickle``. Bytes that aren't from
``to_bytes``, are damaged, or need a newer version of Bela raise a
``ValueError`` that says so.

Examples
========

>>> from sympy_bela import from_bytes, to_bytes
>>> from sympy_bela.sympy import symbols
>>> x = symbols(\"x\", positive=True)
>>> from_bytes(to_bytes(x**2 + 1)) == x**2 + 1
True
",
));

/// A runtime's object as what a file holds, into a `Option<Stored>`.
pub static TAKE: CapabilitySpec = CapabilitySpec {
    key: "files.take",
    native: |_, _, _| Ok(Attempt::Declined),
};

/// What a file holds as a runtime's object, in a [`Given`].
pub static GIVE: CapabilitySpec = CapabilitySpec {
    key: "files.give",
    native: |_, _, _| Ok(Attempt::Declined),
};

/// What a file held, and the object that a runtime makes of it.
pub struct Given {
    pub stored: Stored,
    pub object: Value,
}

/// Python's exception: `TypeError` for what files can't hold, `ValueError`
/// for the rest.
pub fn error(error: files::Error) -> Error {
    match error {
        files::Error::Unsupported(_) => Error::Type(error.to_string()),
        _ => Error::InvalidArgument(error.to_string()),
    }
}

fn to_bytes(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let value = args.value(0);
    let mut taken: Option<Stored> = None;
    let request = CapabilityRequest {
        spec: &TAKE,
        arguments: &[],
    };
    let stored = match ctx
        .host
        .capability_into(ctx.core, &value, request, &mut taken)?
    {
        Attempt::Handled(()) => taken.expect("the runtime's value"),
        Attempt::Declined => stored(&value)?,
    };
    let file = files::write(&Values::Single(stored)).map_err(error)?;
    Ok(Value::Bytes(file.into()))
}

fn from_bytes(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    without_panic(|| read(ctx, args))
}

/// A file must never do worse than being refused, so a panic, which is a bug
/// of ours, counts as a file that can't be read.
fn without_panic<T>(read: impl FnOnce() -> Result<T>) -> Result<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or_else(|payload| {
        bela_core::unwind::recover_after_panic();
        let text = payload.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| payload.downcast_ref::<&str>().copied());
        Err(Error::InvalidArgument(format!(
            "the file can't be read, because of an error in Bela: {}",
            text.unwrap_or("a panic")
        ))
        .into())
    })
}

fn read(ctx: &Ctx<'_>, args: &Args) -> Result<Value> {
    let Value::Bytes(file) = args.value(0) else {
        return Err(Error::Type("from_bytes() takes a bytes object".into()).into());
    };
    let stored = match files::read(ctx.core, &file).map_err(error)? {
        Values::Single(stored) => stored,
        Values::Named(values) => {
            let names: Vec<&str> = values.iter().map(|(name, _)| name.as_str()).collect();
            return Err(Error::InvalidArgument(format!(
                "this file holds {} named values ({}), not a single one",
                names.len(),
                names.join(", ")
            ))
            .into());
        }
    };
    let mut given = Given {
        stored,
        object: Value::None,
    };
    let request = CapabilityRequest {
        spec: &GIVE,
        arguments: &[],
    };
    match ctx
        .host
        .capability_into(ctx.core, &Value::None, request, &mut given)?
    {
        Attempt::Handled(()) => {
            // What comparing the keys of a dict or set noted down.
            if let Some(noted) = bela_core::take_pending_error() {
                return Err(Error::InvalidArgument(format!("the file is damaged: {noted}")).into());
            }
            Ok(given.object)
        }
        Attempt::Declined => value(ctx.core, &given.stored),
    }
}

/// A value without a runtime. Lists and mutable matrices are stored once
/// for each time that they occur.
fn stored(value: &Value) -> Result<Stored> {
    let all = |items: &[Value]| -> Result<Shared<Stored>> { items.iter().map(stored).collect() };
    Ok(match value {
        Value::None => Stored::None,
        Value::Bool(b) => Stored::Bool(*b),
        Value::Int(i) => Stored::Int(i.to_big()),
        Value::Float(x) => Stored::Float(x.to_bits()),
        Value::Str(s) => Stored::Str(s.clone()),
        Value::Tuple(items) => Stored::Tuple(all(items)?),
        Value::List(items) => Stored::List(all(items)?),
        Value::Set(items) => Stored::Set(all(items)?),
        Value::FrozenSet(items) => Stored::FrozenSet(all(items)?),
        Value::Dict(items) => Stored::Dict(
            items
                .iter()
                .map(|(key, value)| Ok((stored(key)?, stored(value)?)))
                .collect::<Result<_>>()?,
        ),
        Value::Function(FunctionRef::Head(head)) => Stored::Function(head.clone()),
        _ => {
            if let Some((matrix, sparse)) = mutable_matrix(value) {
                return Ok(Stored::Matrix(Arc::new(stored_matrix(&matrix, sparse))));
            }
            let e = value
                .to_expr()
                .ok_or_else(|| Error::Type("cannot store this kind of object".into()))?;
            Stored::Expr(e)
        }
    })
}

/// A mutable matrix and whether it is sparse.
fn mutable_matrix(value: &Value) -> Option<(Matrix, bool)> {
    if let Some((matrix, class)) = matrices::get(value) {
        return match class {
            MatrixClass::ImmutableDense | MatrixClass::ImmutableSparse => None,
            _ => Some((matrix.clone(), *class == MatrixClass::MutableSparse)),
        };
    }
    let Value::Shared(object) = value else {
        return None;
    };
    let sparse = match object.kind() {
        "MutableDenseMatrix" => false,
        "MutableSparseMatrix" => true,
        _ => return None,
    };
    let storage = object.typed::<MatrixStorage>()?;
    let storage = storage.lock().unwrap_or_else(|e| e.into_inner());
    Some((storage.matrix.clone(), sparse))
}

/// The content of a mutable matrix, as files hold it.
pub fn stored_matrix(matrix: &Matrix, sparse: bool) -> files::Matrix {
    let cells = || matrix.data.iter();
    files::Matrix {
        rows: matrix.rows,
        columns: matrix.cols,
        entries: if sparse {
            let filled = (0u64..).zip(cells()).filter(|(_, e)| !e.is_zero());
            Entries::Sparse(filled.map(|(i, e)| (i, e.clone())).collect())
        } else {
            Entries::Dense(cells().cloned().collect())
        },
    }
}

/// The matrix with all its cells, and whether it is sparse.
pub fn whole_matrix(ctx: &bela_core::Context, matrix: &files::Matrix) -> (Matrix, bool) {
    let (rows, cols) = (matrix.rows, matrix.columns);
    let (data, sparse) = match &matrix.entries {
        Entries::Dense(cells) => (cells.clone(), false),
        Entries::Sparse(filled) => {
            // The reader has a limit for the number of cells.
            let mut data = vec![ctx.zero(); rows * cols];
            for (i, e) in filled {
                data[*i as usize] = e.clone();
            }
            (data, true)
        }
    };
    (Matrix { rows, cols, data }, sparse)
}

fn value(ctx: &bela_core::Context, stored: &Stored) -> Result<Value> {
    let all = |items: &[Stored]| -> Result<Vec<Value>> {
        items.iter().map(|item| value(ctx, item)).collect()
    };
    Ok(match stored {
        Stored::Expr(e) => Value::Expr(e.clone()),
        Stored::Function(head) => Value::Function(FunctionRef::Head(head.clone())),
        Stored::Matrix(matrix) => {
            let (matrix, sparse) = whole_matrix(ctx, matrix);
            let class = match sparse {
                true => MatrixClass::MutableSparse,
                false => MatrixClass::MutableDense,
            };
            matrices::of(matrix, class)
        }
        Stored::None => Value::None,
        Stored::Bool(b) => Value::Bool(*b),
        Stored::Int(n) => Value::Int(bela_core::Integer::from_big(n.clone())),
        Stored::Float(bits) => Value::Float(f64::from_bits(*bits)),
        Stored::Complex(..) => {
            return Err(
                Error::Type("this file holds a complex, which has no value here".into()).into(),
            );
        }
        Stored::Str(s) => Value::Str(s.clone()),
        Stored::Tuple(items) => Value::Tuple(all(items)?),
        Stored::List(items) => Value::List(all(items)?),
        Stored::Set(items) => Value::Set(all(items)?),
        Stored::FrozenSet(items) => Value::FrozenSet(all(items)?),
        Stored::Dict(items) => Value::Dict(
            items
                .iter()
                .map(|(k, v)| Ok((value(ctx, k)?, value(ctx, v)?)))
                .collect::<Result<_>>()?,
        ),
    })
}

crate::register_ops! {
    TO_BYTES,
    FROM_BYTES,
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_panic_is_a_bad_file() {
        let result = super::without_panic::<()>(|| panic!("no entry"));
        let error = result.err().expect("an error");
        assert!(format!("{error:?}").contains("no entry"));
    }
}
