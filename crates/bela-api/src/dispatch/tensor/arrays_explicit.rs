//! Container construction for explicit tensor arrays. Mutable host classes
//! return immutable value snapshots, as explicit matrices do in this API.
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Expr, Result};
use crate::{Kwargs, arity, is_tuple, items};
use bela_tensor::array::expr as native;

pub(crate) const NAMES: &[&str] = &[
    "Array",
    "DenseNDimArray",
    "Dict",
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
    "NDimArray",
    "SparseNDimArray",
];

pub(crate) fn dispatch(
    c: &Context,
    name: &str,
    args: &[Expr],
    kw: &mut Kwargs<'_>,
) -> Result<Option<Expr>> {
    if !NAMES.contains(&name) {
        return Ok(None);
    }
    if name == "Dict" {
        let pairs = if args.len() == 1 && is_tuple(&args[0]) && args[0].args().iter().all(is_tuple)
        {
            items(&args[0])
        } else {
            args.to_vec()
        };
        let pairs = pairs
            .iter()
            .map(|p| {
                if !is_tuple(p) || p.args().len() != 2 {
                    return Err(Error::Type("Dict requires (key, value) pairs".into()));
                }
                Ok((p.args()[0].clone(), p.args()[1].clone()))
            })
            .collect::<Result<Vec<_>>>()?;
        return Ok(Some(native::dict(c, pairs)?));
    }
    arity(name, args, 0, 2)?;
    for (i, key) in [(0, "iterable"), (1, "shape")] {
        if args.len() > i && kw.unread().contains(&key) {
            return Err(Error::Type(format!(
                "{name}() got multiple values for argument '{key}'"
            )));
        }
    }
    let ikw = kw.opt_expr("iterable");
    let skw = kw.opt_expr("shape");
    let data = args.first().or(ikw.as_ref());
    let sh = args.get(1).or(skw.as_ref());
    let sparse = name.contains("Sparse");
    let Some(data) = data else {
        if name.starts_with("Mutable") {
            return Err(Error::Unsupported(
                "valueless mutable arrays have no immutable value snapshot".into(),
            ));
        }
        if sparse {
            return Err(Error::InvalidArgument(
                "arrays without shape need one scalar value".into(),
            ));
        }
        let cls = if name == "NDimArray" {
            name
        } else {
            "ImmutableDenseNDimArray"
        };
        return Err(Error::Type(format!(
            "{cls}.__new__() missing 1 required positional argument: 'iterable'"
        )));
    };
    Ok(Some(native::construct(c, data, sh, sparse)?))
}
