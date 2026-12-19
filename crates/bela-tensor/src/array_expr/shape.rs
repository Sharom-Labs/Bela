//! `get_rank`, `get_shape` and the subranks of the operation classes
//! (`_subranks`, `_get_subrank`, `_get_subranks`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{ArrClass as A, class, is_codegen};
use crate::error::{Error, Result};
use crate::expr::Expr;
use crate::indexed;
use bela_matrices::expressions as mx;

/// A shape: `None` when unknown (an `IndexedBase` without one inside).
pub type Shape = Option<Vec<Expr>>;

pub use crate::shape::explicit_array_shape;
pub use crate::shape::is_explicit_array_class;
pub use crate::shape::shape_attr;

/// `e.shape` of an array expression (`ExtFamily::shape` of the family):
/// `None` when `e` is not one.
pub fn class_shape_attr(e: &Expr) -> Option<Result<crate::ext::ShapeAttr>> {
    let c = class(e)?;
    Some((|| {
        Ok(match c {
            A::ArrayElement => None,
            // Scalar operands have an exact rank-zero shape, even when
            // the scalar itself (e.g. Trace) has no .shape attribute.
            A::ArrayElementwiseApplyFunc => Some(get_shape(&e.args()[1])?),
            _ => Some(codegen_shape(e, c)?),
        })
    })())
}

/// Whether `e` is an explicit N-dimensional array (`NDimArray`).
pub fn is_explicit_array(e: &Expr) -> bool {
    explicit_array_shape(e).is_some()
}

/// `get_shape(expr)`: the shape, `()` for objects without one.
pub fn get_shape(e: &Expr) -> Result<Shape> {
    Ok(shape_attr(e)?.unwrap_or(Some(vec![])))
}

/// The shape of an operation, as its constructor computed `_shape`.
fn codegen_shape(e: &Expr, c: A) -> Result<Shape> {
    let a = e.args();
    Ok(match c {
        A::ArraySymbol => Some(a[1].args().to_vec()),
        A::ZeroArray | A::OneArray => Some(a.to_vec()),
        A::ArrayElement => Some(vec![]),
        A::ArrayTensorProduct => {
            let mut out = vec![];
            for x in a {
                match get_shape(x)? {
                    Some(s) => out.extend(s),
                    None => return Ok(None),
                }
            }
            Some(out)
        }
        A::ArraySum => shape_of(&a[0])?,
        A::ArrayAdd => {
            let mut first = None;
            for x in a {
                match get_shape(x)? {
                    Some(s) => {
                        if first.is_none() {
                            first = Some(s);
                        }
                    }
                    None => return Ok(None),
                }
            }
            first
        }
        A::PermuteDims => {
            let af = super::perm::af_of(&a[1])?;
            get_shape(&a[0])?.map(|s| (0..s.len()).map(|i| s[af[i]].clone()).collect())
        }
        A::ArrayDiagonal => match get_shape(&a[0])? {
            None => None,
            Some(s) => {
                let groups = super::groups(e)?;
                Some(super::diagonal::positions_shape(&s, &groups).1)
            }
        },
        A::ArrayContraction => match get_shape(&a[0])? {
            None => None,
            Some(s) if s.is_empty() => Some(s),
            Some(s) => {
                let groups = super::groups(e)?;
                Some(
                    s.into_iter()
                        .enumerate()
                        .filter(|(i, _)| !groups.iter().any(|g| g.contains(i)))
                        .map(|(_, x)| x)
                        .collect(),
                )
            }
        },
        A::ArrayElementwiseApplyFunc => get_shape(&a[1])?,
        A::Reshape => Some(a[1].args().to_vec()),
        // `TensorProduct.shape`: the shapes of the arguments, `()` for
        // scalars.
        A::TensorProduct => {
            let mut out = vec![];
            for x in a {
                match shape_attr(x)? {
                    Some(Some(s)) => out.extend(s),
                    Some(None) => {
                        return Err(Error::Type(
                            "can only concatenate tuple (not \"NoneType\") to tuple".into(),
                        ));
                    }
                    None => {}
                }
            }
            Some(out)
        }
    })
}

/// `expr.shape` of an object that must have one.
pub fn shape_of(e: &Expr) -> Result<Shape> {
    shape_attr(e)?.ok_or_else(|| {
        Error::Attribute(format!(
            "'{}' object has no attribute 'shape'",
            crate::order::class_name(e)
        ))
    })
}

/// The known shape of `e`, an error when unknown.
pub fn known_shape(e: &Expr) -> Result<Vec<Expr>> {
    get_shape(e)?.ok_or_else(|| Error::Type("object of type 'NoneType' has no len()".into()))
}

/// `get_rank(expr)`.
pub fn get_rank(e: &Expr) -> Result<i64> {
    if mx::is_matrix(e) {
        return Ok(2);
    }
    // A matrix entry is a scalar, consistently with get_shape (master #30132).
    if mx::is(e, bela_matrices::MatClass::MatrixElement) {
        return Ok(0);
    }
    if is_codegen(e) {
        return Ok(known_shape(e)?.len() as i64);
    }
    if let Some(s) = explicit_array_shape(e) {
        return Ok(s.len() as i64);
    }
    match indexed::kind(e) {
        Some(indexed::Kind::Indexed) => return Ok(e.args().len() as i64 - 1),
        Some(indexed::Kind::Base) => {
            return Ok(match indexed::shape(e)? {
                None => -1,
                Some(s) => s.args().len() as i64,
            });
        }
        _ => {}
    }
    match shape_attr(e)? {
        Some(Some(s)) => Ok(s.len() as i64),
        Some(None) => Err(Error::Type("object of type 'NoneType' has no len()".into())),
        None => Ok(0),
    }
}

/// `get_rank(expr)` as a count of axes.
pub fn rank(e: &Expr) -> Result<usize> {
    // A negative rank (an `IndexedBase` without a shape) spans no axes.
    Ok(get_rank(e)?.max(0) as usize)
}

/// `expr.subranks` of an operation (its `_subranks`).
pub fn codegen_subranks(e: &Expr) -> Result<Vec<i64>> {
    let a = e.args();
    Ok(match class(e) {
        Some(A::ArrayTensorProduct) => a.iter().map(get_rank).collect::<Result<_>>()?,
        Some(A::ArrayAdd) => {
            let mut v: Vec<i64> = vec![];
            for x in a {
                let r = get_rank(x)?;
                if !v.contains(&r) {
                    v.push(r);
                }
            }
            v
        }
        Some(A::PermuteDims) => vec![get_rank(&a[0])?],
        Some(A::ArrayDiagonal | A::ArrayContraction) => subranks(&a[0])?,
        Some(A::ArrayElementwiseApplyFunc) => subranks(&a[1])?,
        _ => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '_subranks'",
                crate::order::class_name(e)
            )));
        }
    })
}

/// `_get_subranks(expr)`.
pub fn subranks(e: &Expr) -> Result<Vec<i64>> {
    if is_codegen(e) {
        return codegen_subranks(e);
    }
    Ok(vec![get_rank(e)?])
}

/// `_get_subrank(expr)`.
pub fn subrank(e: &Expr) -> Result<i64> {
    if is_codegen(e) {
        return Ok(codegen_subranks(e)?.iter().sum());
    }
    get_rank(e)
}

/// The subranks as counts of axes.
pub fn usubranks(e: &Expr) -> Result<Vec<usize>> {
    Ok(subranks(e)?
        .into_iter()
        .map(|r| r.max(0) as usize)
        .collect())
}

/// `codegen_subranks` as counts of axes.
pub fn ucodegen_subranks(e: &Expr) -> Result<Vec<usize>> {
    Ok(codegen_subranks(e)?
        .into_iter()
        .map(|r| r.max(0) as usize)
        .collect())
}

/// `_get_subrank` as a count of axes.
pub fn usubrank(e: &Expr) -> Result<usize> {
    Ok(subrank(e)?.max(0) as usize)
}
