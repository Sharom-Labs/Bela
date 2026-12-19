//! Tensor-array constructors and operations over native engine entry points.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use crate::{Kwargs, arity, integer_value, is_tuple, items};
use bela_matrices::expressions as mx;
use bela_tensor::array::Array;
use bela_tensor::array::Storage;
use bela_tensor::array::expr as native;
use bela_tensor::array::ops;
use bela_tensor::array_expr as a;
use bela_tensor::array_expr::ArrClass;

pub(crate) const NAMES: &[&str] = &[
    "ArrayAdd",
    "ArrayContraction",
    "ArrayDiagonal",
    "ArrayElement",
    "ArrayElementwiseApplyFunc",
    "ArraySymbol",
    "ArrayTensorProduct",
    "OneArray",
    "PermuteDims",
    "Reshape",
    "ZeroArray",
    "array_derive",
    "convert_array_to_matrix",
    "convert_matrix_to_array",
    "derive_by_array",
    "permutedims",
    "tensorcontraction",
    "tensordiagonal",
    "tensorproduct",
];

fn integer(e: &Expr) -> Result<i64> {
    integer_value(e).ok_or_else(|| Error::Type("axis must be an integer".into()))
}
fn axes(e: &Expr) -> Result<Vec<usize>> {
    items(e)
        .iter()
        .map(|v| {
            usize::try_from(integer(v)?)
                .map_err(|_| Error::InvalidArgument("axis must be nonnegative".into()))
        })
        .collect()
}
fn symbolic(e: &Expr) -> bool {
    a::is_array_expr(e) || a::is_codegen(e) || (mx::is_matrix(e) && !mx::is_explicit(e))
}
fn array_value(e: &Expr) -> bool {
    native::is_array(e) || is_tuple(e) || mx::is_explicit(e)
}
fn result(c: &Context, array: Array, scalar: bool) -> Result<Expr> {
    if scalar && array.shape.is_empty() {
        Ok(native::entries(&array)
            .into_iter()
            .find(|(i, _)| *i == 0)
            .map(|(_, e)| e)
            .unwrap_or_else(|| c.zero()))
    } else {
        native::pack(c, array)
    }
}

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    if !NAMES.contains(&name) {
        return Ok(None);
    }
    let canonicalize = if matches!(
        name,
        "ArrayAdd" | "ArrayTensorProduct" | "ArrayContraction" | "ArrayDiagonal" | "PermuteDims"
    ) {
        kw.bool("canonicalize", false)?
    } else {
        false
    };
    Ok(Some(match name {
        "PermuteDims" | "permutedims" => permutation(c, name, args, kw, canonicalize)?,
        "tensorproduct" => {
            if args.iter().any(symbolic) {
                a::product::tensor_product(c, args.to_vec())?
            } else if !args.iter().any(array_value) {
                c.mul(args.iter().cloned())?
            } else {
                let sparse = args.iter().filter(|e| array_value(e)).all(|e| {
                    native::read(e).is_ok_and(|a| matches!(a.storage, Storage::Sparse(_)))
                });
                let arrays = args.iter().map(native::scan).collect::<Result<Vec<_>>>()?;
                native::pack(c, ops::product(c, &arrays, sparse)?)?
            }
        }
        "tensorcontraction" | "tensordiagonal" => {
            arity(name, args, 1, usize::MAX)?;
            let groups = args[1..].iter().map(axes).collect::<Result<Vec<_>>>()?;
            if symbolic(&args[0]) {
                if name == "tensorcontraction" {
                    a::contraction::contraction(c, &args[0], groups)?
                } else {
                    a::diagonal::diagonal(c, &args[0], groups, false)?
                }
            } else {
                result(
                    c,
                    ops::contract(
                        c,
                        &native::scan(&args[0])?,
                        &groups,
                        name == "tensordiagonal",
                    )?,
                    true,
                )?
            }
        }
        "derive_by_array" => {
            arity(name, args, 2, 2)?;
            if args.iter().any(symbolic) {
                return Err(Error::Unsupported(
                    "derive_by_array: use array_derive for symbolic array expressions".into(),
                ));
            }
            result(
                c,
                ops::derive(
                    c,
                    &native::scan(&args[0])?,
                    &native::scan(&args[1])?,
                    array_value(&args[1]),
                )?,
                !args.iter().any(array_value),
            )?
        }
        "array_derive" => {
            arity(name, args, 2, 2)?;
            a::derivative::array_derive(&args[0], &args[1])?
        }
        "convert_matrix_to_array" => {
            arity(name, args, 1, 1)?;
            a::from_matrix::convert_matrix_to_array(&args[0])?
        }
        "convert_array_to_matrix" => {
            arity(name, args, 1, 1)?;
            a::to_matrix::convert_array_to_matrix(&args[0])?.unwrap_or_else(|| args[0].clone())
        }
        _ => {
            let cls = ArrClass::from_name(name).expect("listed array class");
            let e = a::rebuild(c, cls, args.to_vec())?;
            if canonicalize {
                a::canonicalize(&e)?
            } else {
                e
            }
        }
    }))
}

fn option(args: &[Expr], kw: &mut Kwargs<'_>, i: usize, key: &str) -> Result<Option<Expr>> {
    let v = kw.opt_expr(key);
    if args.len() > i && v.is_some() {
        return Err(Error::Type(format!(
            "permutedims() got multiple values for argument '{key}'"
        )));
    }
    Ok(args.get(i).cloned().or(v))
}
fn labels(c: &Context, e: &Expr) -> Vec<Expr> {
    if let crate::Node::Symbol(s) = e.node() {
        s.name()
            .chars()
            .map(|ch| c.symbol(&ch.to_string()))
            .collect()
    } else {
        items(e)
    }
}
fn permutation(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
    canonicalize: bool,
) -> Result<Expr> {
    arity(
        name,
        args,
        if name == "PermuteDims" { 2 } else { 1 },
        if name == "PermuteDims" { 2 } else { 4 },
    )?;
    let explicit = if name == "permutedims" && !symbolic(&args[0]) {
        Some(native::scan(&args[0])?)
    } else {
        None
    };
    let rank = match &explicit {
        Some(a) => a.shape.len(),
        None => a::shape::rank(&args[0])?,
    };
    let (perm, old, new) = if name == "PermuteDims" {
        (Some(args[1].clone()), None, None)
    } else {
        (
            option(args, kw, 1, "perm")?,
            option(args, kw, 2, "index_order_old")?,
            option(args, kw, 3, "index_order_new")?,
        )
    };
    let af = match (perm, old, new) {
        (Some(p), None, None) => {
            a::perm::from_array(&items(&p).iter().map(integer).collect::<Result<Vec<_>>>()?)?
        }
        (None, Some(old), Some(new)) => {
            a::permute::from_index_orders(&labels(c, &old), &labels(c, &new), rank as i64)?
        }
        (None, None, None) => return Err(Error::InvalidArgument("Permutation not defined".into())),
        _ => {
            return Err(Error::InvalidArgument(
                "inconsistent permutation arguments".into(),
            ));
        }
    };
    match explicit {
        Some(array) => native::pack(c, ops::permute(c, &array, &af)?),
        None => a::permute::new(c, &args[0], &af, canonicalize || name == "permutedims"),
    }
}
