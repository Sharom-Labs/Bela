//! `ArrayAdd`: the elementwise sum of arrays, and its canonicalization
//! (`_array_add`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::shape::{get_rank, get_shape, shape_of};
use super::{ArrClass as A, is, is_zero_array, raw, value_error};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `ArrayAdd(*args, canonicalize=...)`.
pub fn new(ctx: &Context, args: Vec<Expr>, canonicalize: bool) -> Result<Expr> {
    let mut normalized = Vec::new();
    for arg in args {
        if matches!(arg.node(), crate::expr::Node::Mul(_)) {
            let (coefficient, array) = super::coefficients::split(&arg)?;
            if let Some(array) = array {
                normalized.push(super::product::new(ctx, vec![coefficient, array], false)?);
                continue;
            }
        }
        normalized.push(arg);
    }
    let args = normalized;
    for arg in &args {
        if super::coefficients::plain_scalar(arg)? {
            return Err(crate::error::Error::Type(
                "scalar arguments are not allowed in ArrayAdd".into(),
            ));
        }
    }
    let mut ranks: Vec<i64> = vec![];
    for a in &args {
        let r = get_rank(a)?;
        if !ranks.contains(&r) {
            ranks.push(r);
        }
    }
    if ranks.len() != 1 {
        return Err(value_error("summing arrays of different ranks"));
    }
    // `{arg.shape for arg in args} - {None}` (a `Tuple` equals the tuple
    // of its elements).
    let mut shapes: Vec<Vec<Expr>> = vec![];
    for a in &args {
        if let Some(s) = shape_of(a)? {
            if !shapes.contains(&s) {
                shapes.push(s);
            }
        }
    }
    if shapes.len() > 1 {
        return Err(value_error("mismatching shapes in addition"));
    }
    let e = raw(ctx, A::ArrayAdd, args);
    if canonicalize {
        return self::canonicalize(&e);
    }
    Ok(e)
}

/// `_array_add(*args)`.
pub fn array_add(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    let mut has_scalar = false;
    let mut all_rank_zero = true;
    for arg in &args {
        has_scalar |= super::coefficients::plain_scalar(arg)?;
        all_rank_zero &= get_rank(arg)? == 0;
    }
    if has_scalar && all_rank_zero {
        return ctx.add(args);
    }
    new(ctx, args, true)
}

/// Ordinary scalar addition involving a rank-zero array expression. Keep
/// higher-rank array addition on its established explicit ArrayAdd API.
pub fn scalar_add(left: &Expr, right: &Expr, evaluate: bool) -> Result<Option<Expr>> {
    let ctx = left.context();
    ctx.check(right)?;
    if get_shape(left)? != Some(vec![]) || get_shape(right)? != Some(vec![]) {
        return Ok(None);
    }
    let args = vec![left.clone(), right.clone()];
    if evaluate {
        ctx.add(args).map(Some)
    } else {
        ctx.assoc_constructor(args, false, false, crate::AssocSignature::Default)
            .map(Some)
    }
}

/// `ArrayAdd._canonicalize()`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut args = vec![];
    for a in e.args() {
        if is(a, A::ArrayAdd) {
            args.extend(a.args().iter().cloned());
        } else {
            args.push(a.clone());
        }
    }
    let shapes: Vec<_> = args.iter().map(get_shape).collect::<Result<_>>()?;
    let mut args: Vec<Expr> = args.into_iter().filter(|a| !is_zero_array(a)).collect();
    if args.len() > 1 {
        args = super::coefficients::collect(&ctx, args)?;
    }
    match args.len() {
        0 => super::elements::zero_array(&ctx, shapes[0].clone().unwrap_or_default()),
        1 => Ok(args.into_iter().next().unwrap()),
        _ if args
            .iter()
            .map(super::coefficients::plain_scalar)
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .any(|plain| plain) =>
        {
            ctx.add(args)
        }
        _ => new(&ctx, args, false),
    }
}
