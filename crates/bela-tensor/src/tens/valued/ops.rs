//! The array operations of the valued-tensor evaluator, keeping the class
//! SymPy's operations give their results (`MutableDenseNDimArray`,
//! `ImmutableDenseNDimArray` or a mutable `Matrix`).
#[allow(unused_imports)]
use crate::prelude::*;
use bela_matrix::prelude::DmContext as _;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use super::{Data, Kind};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::tens::arrays::{Arr, Val, val_contract, val_from, val_permutedims, val_tensorproduct};

fn scalar_arr(s: &Expr) -> Arr {
    Arr {
        shape: vec![],
        data: vec![s.clone()],
    }
}

impl Data {
    /// The dense data (rank zero for a scalar).
    pub fn arr(&self) -> Arr {
        match self {
            Data::Scalar(s) => scalar_arr(s),
            Data::Array(_, a) => a.clone(),
        }
    }

    /// `x.rank()`.
    pub fn rank(&self) -> Result<usize> {
        match self {
            Data::Array(_, a) => Ok(a.shape.len()),
            Data::Scalar(s) => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'rank'",
                crate::order::class_name(s)
            ))),
        }
    }

    /// Whether this is an `NDimArray` (not a scalar or a matrix).
    pub fn is_ndim_array(&self) -> bool {
        matches!(self, Data::Array(Kind::Mutable | Kind::Immutable, _))
    }
}

fn from_val(v: Val, kind: Kind) -> Data {
    match v {
        Val::Scalar(s) => Data::Scalar(s),
        Val::Array(a) => Data::Array(kind, a),
    }
}

/// `MutableDenseNDimArray(x)`.
pub fn mutable(d: &Data) -> Data {
    Data::Array(Kind::Mutable, d.arr())
}

/// `_arrayfy(x)`: a matrix as an immutable array.
fn arrayfy(d: &Data) -> Data {
    match d {
        Data::Array(Kind::Matrix, a) => Data::Array(Kind::Immutable, a.clone()),
        _ => d.clone(),
    }
}

/// `x*y` of a scalar and a value (the array's class is kept).
pub fn scale(ctx: &Context, c: &Expr, d: &Data, left: bool) -> Result<Data> {
    let m = |x: &Expr| {
        if left {
            ctx.mul([c.clone(), x.clone()])
        } else {
            ctx.mul([x.clone(), c.clone()])
        }
    };
    Ok(match d {
        Data::Scalar(s) => Data::Scalar(m(s)?),
        Data::Array(k, a) => Data::Array(
            *k,
            Arr {
                shape: a.shape.clone(),
                data: a.data.iter().map(m).collect::<Result<_>>()?,
            },
        ),
    })
}

/// `tensorproduct(*args)`.
pub fn tensorproduct(ctx: &Context, args: &[Data]) -> Result<Data> {
    let Some(first) = args.first() else {
        return Ok(Data::Scalar(ctx.one()));
    };
    let mut acc = arrayfy(first);
    for b in &args[1..] {
        let b = arrayfy(b);
        acc = match (&acc, &b) {
            (Data::Scalar(x), Data::Scalar(y)) => Data::Scalar(ctx.mul([x.clone(), y.clone()])?),
            (Data::Scalar(x), _) => scale(ctx, x, &b, true)?,
            (_, Data::Scalar(y)) => scale(ctx, y, &acc, false)?,
            _ => from_val(
                val_tensorproduct(ctx, &val_from(acc.arr()), &val_from(b.arr()))?,
                Kind::Immutable,
            ),
        };
    }
    Ok(acc)
}

/// `tensorcontraction(array, *groups)`: a scalar once no axes remain.
pub fn tensorcontraction(ctx: &Context, d: &Data, groups: &[Vec<usize>]) -> Result<Data> {
    let d = arrayfy(d);
    let kind = match &d {
        Data::Array(k, _) => *k,
        Data::Scalar(_) => Kind::Immutable,
    };
    Ok(from_val(
        val_contract(ctx, &val_from(d.arr()), groups)?,
        kind,
    ))
}

/// `permutedims(array, perm)`.
pub fn permutedims(d: &Data, p: &[usize]) -> Result<Data> {
    let d = arrayfy(d);
    let kind = match &d {
        Data::Array(k, _) => *k,
        Data::Scalar(_) => Kind::Immutable,
    };
    Ok(from_val(val_permutedims(&val_from(d.arr()), p)?, kind))
}

/// `a + b`.
pub fn add(ctx: &Context, a: &Data, b: &Data) -> Result<Data> {
    match (a, b) {
        (Data::Scalar(x), Data::Scalar(y)) => Ok(Data::Scalar(ctx.add([x.clone(), y.clone()])?)),
        (Data::Array(k, x), Data::Array(_, y)) => {
            if x.shape != y.shape {
                return Err(Error::InvalidArgument("array shape mismatch".into()));
            }
            Ok(Data::Array(
                *k,
                Arr {
                    shape: x.shape.clone(),
                    data: x
                        .data
                        .iter()
                        .zip(&y.data)
                        .map(|(p, q)| ctx.add([p.clone(), q.clone()]))
                        .collect::<Result<_>>()?,
                },
            ))
        }
        _ => Err(Error::Type(
            "unsupported operand type(s) for +: scalar and array".into(),
        )),
    }
}

/// The matrix of a rank-2 value (`x.tomatrix()`).
pub fn to_matrix(d: &Data) -> Result<crate::matrix_data::Matrix> {
    let a = d.arr();
    if a.shape.len() != 2 {
        return Err(Error::InvalidArgument(
            "Dimensions must be of size of 2".into(),
        ));
    }
    Ok(crate::matrix_data::Matrix::new(
        a.shape[0], a.shape[1], a.data,
    ))
}

/// A matrix as a value of class `kind`.
pub fn from_matrix(m: crate::matrix_data::Matrix, kind: Kind) -> Data {
    Data::Array(
        kind,
        Arr {
            shape: vec![m.rows, m.cols],
            data: m.data,
        },
    )
}

/// `parse_data(ndarray.tomatrix().inv())`.
pub fn inverse_matrix(ctx: &Context, d: &Data) -> Result<Data> {
    let inv = ctx.matrix_inv(&to_matrix(d)?)?;
    Ok(from_matrix(inv, Kind::Mutable))
}

/// `parse_data(ndarray.tomatrix().inv().T)`.
pub fn inverse_transpose_matrix(ctx: &Context, d: &Data) -> Result<Data> {
    let inv = ctx.matrix_inv(&to_matrix(d)?)?;
    Ok(from_matrix(inv.transpose(), Kind::Mutable))
}

/// The value `x[()]` of a rank-zero array, `x[0]` of a vector of one.
pub fn unwrap_scalar(d: Data) -> Data {
    match d {
        Data::Array(Kind::Mutable | Kind::Immutable, a)
            if a.shape.is_empty() || (a.shape.len() == 1 && a.shape[0] == 1) =>
        {
            Data::Scalar(a.data[0].clone())
        }
        d => d,
    }
}

/// The array of a value given to a setter (any `Data` from the bindings),
/// for symmetry checks: `any(Flatten(x))` over the entries.
pub fn any_nonzero(a: &Arr) -> bool {
    a.data.iter().any(|x| match x.as_number() {
        Some(n) => !n.is_zero(),
        None => !matches!(
            x.node(),
            crate::expr::Node::Special(crate::expr::Special::False)
        ),
    })
}

/// `a - c*b` of two arrays of the same shape.
pub fn sub_scaled(ctx: &Context, a: &Arr, c: i64, b: &Arr) -> Result<Arr> {
    let c = ctx.int(c);
    Ok(Arr {
        shape: a.shape.clone(),
        data: a
            .data
            .iter()
            .zip(&b.data)
            .map(|(x, y)| {
                let cy = ctx.mul([c.clone(), y.clone()])?;
                ctx.add([x.clone(), ctx.mul([ctx.int(-1), cy])?])
            })
            .collect::<Result<_>>()?,
    })
}
