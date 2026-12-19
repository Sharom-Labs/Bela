//! `ArrayTensorProduct`: the tensor product of array-like objects, and its
//! canonicalization (`_array_tensor_product`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::shape::{get_rank, get_shape, subrank};
use super::{ArrClass as A, is, is_zero_array, raw};
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `ArrayTensorProduct(*args, canonicalize=...)`.
pub fn new(ctx: &Context, args: Vec<Expr>, canonicalize: bool) -> Result<Expr> {
    let mut normalized = Vec::new();
    for arg in args {
        if matches!(arg.node(), crate::expr::Node::Mul(_)) {
            let (coefficient, array) = super::coefficients::split(&arg)?;
            if let Some(array) = array {
                if !coefficient.is_one() {
                    normalized.push(coefficient);
                }
                normalized.push(array);
                continue;
            }
        }
        normalized.push(arg);
    }
    let args = normalized;
    for a in &args {
        get_rank(a)?;
    }
    let e = raw(ctx, A::ArrayTensorProduct, args);
    if canonicalize {
        return self::canonicalize(&e);
    }
    Ok(e)
}

/// `_array_tensor_product(*args)`.
pub fn tensor_product(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    let mut scalars = true;
    for arg in &args {
        scalars &= super::coefficients::plain_scalar(arg)?;
    }
    if scalars {
        return Ok(ctx.mul_(args));
    }
    new(ctx, args, true)
}

/// `ArrayTensorProduct._flatten(args)`: nested products spliced in.
fn flatten(args: &[Expr]) -> Vec<Expr> {
    let mut out = vec![];
    for a in args {
        if is(a, A::ArrayTensorProduct) {
            out.extend(a.args().iter().cloned());
        } else {
            out.push(a.clone());
        }
    }
    out
}

/// `list(accumulate([0] + ranks))[:-1]`, over signed ranks.
fn starts(ranks: &[i64]) -> Vec<i64> {
    let mut out = Vec::with_capacity(ranks.len());
    let mut acc = 0;
    for r in ranks {
        out.push(acc);
        acc += r;
    }
    out
}

fn range(a: i64, b: i64) -> impl Iterator<Item = i64> {
    a..b.max(a)
}

/// `ArrayTensorProduct._canonicalize()`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut args = flatten(e.args());
    let mut split_args = Vec::new();
    for arg in args {
        if super::is_matrix_expr(&arg) {
            let (coefficient, array) = super::coefficients::split(&arg)?;
            if !coefficient.is_one() {
                split_args.push(coefficient);
            }
            split_args.extend(array);
        } else {
            split_args.push(arg);
        }
    }
    let mut scalars = Vec::new();
    let mut noncommutative = Vec::new();
    let mut arrays = Vec::new();
    let mut saw_scalar = false;
    for arg in split_args {
        if !super::coefficients::plain_scalar(&arg)? {
            arrays.push(arg);
            continue;
        }
        saw_scalar = true;
        let factors = if matches!(arg.node(), crate::expr::Node::Mul(_)) {
            arg.args()
        } else {
            std::slice::from_ref(&arg)
        };
        for factor in factors {
            if crate::assume::ask(factor, crate::assume::Fact::Commutative) == Some(false) {
                noncommutative.push(factor.clone());
            } else {
                scalars.push(factor.clone());
            }
        }
    }
    if saw_scalar {
        let coefficient = ctx.mul_(scalars);
        if crate::assume::ask(&coefficient, crate::assume::Fact::Zero) == Some(true) {
            let mut shape = Vec::new();
            for array in &arrays {
                shape.extend(get_shape(array)?.unwrap_or_default());
            }
            return super::elements::zero_array(&ctx, shape);
        }
        if arrays.is_empty() && noncommutative.is_empty() {
            return Ok(coefficient);
        }
        args = Vec::new();
        if !coefficient.is_one() {
            args.push(coefficient);
        }
        args.extend(noncommutative);
        args.extend(arrays);
    } else {
        args = arrays;
    }
    if let Some(sum) = super::sum::lift_tensor_product(&ctx, &args)? {
        return Ok(sum);
    }
    let ranks: Vec<i64> = args.iter().map(get_rank).collect::<Result<_>>()?;

    // Lift nested permutations up.
    let mut cycles: Vec<Vec<usize>> = vec![];
    for i in 0..args.len() {
        if !is(&args[i], A::PermuteDims) {
            continue;
        }
        let shift: i64 = ranks[..i].iter().sum();
        let af = super::perm::af_of(&args[i].args()[1])?;
        for c in super::perm::cyclic_form(&af) {
            cycles.push(c.iter().map(|&k| (k as i64 + shift) as usize).collect());
        }
        args[i] = args[i].args()[0].clone();
    }
    if !cycles.is_empty() {
        let total: i64 = ranks.iter().sum();
        let p = super::perm::mul(
            &super::perm::identity((total.max(0)) as usize),
            &super::perm::from_cycles(&cycles, None)?,
        );
        let tp = tensor_product(&ctx, args)?;
        return super::permute::permute_dims(&ctx, &tp, &p);
    }

    if args.len() == 1 {
        return Ok(args.remove(0));
    }

    if args.iter().any(is_zero_array) {
        let mut shape = vec![];
        for a in &args {
            shape.extend(get_shape(a)?.unwrap_or_default());
        }
        return super::elements::zero_array(&ctx, shape);
    }

    // Contractions inside: the whole product becomes a contraction.
    if args.iter().any(|a| is(a, A::ArrayContraction)) {
        let ranks: Vec<i64> = args
            .iter()
            .map(|a| {
                if is(a, A::ArrayContraction) {
                    subrank(a)
                } else {
                    get_rank(a)
                }
            })
            .collect::<Result<_>>()?;
        let cum = starts(&ranks);
        let mut groups: Vec<Vec<usize>> = vec![];
        for (i, a) in args.iter().enumerate() {
            if is(a, A::ArrayContraction) {
                for g in super::groups(a)? {
                    groups.push(g.iter().map(|&k| (cum[i] + k as i64) as usize).collect());
                }
            }
        }
        let inner: Vec<Expr> = args
            .iter()
            .map(|a| {
                if is(a, A::ArrayContraction) {
                    a.args()[0].clone()
                } else {
                    a.clone()
                }
            })
            .collect();
        let tp = tensor_product(&ctx, inner)?;
        return super::contraction::contraction(&ctx, &tp, groups);
    }

    if args.iter().any(|a| is(a, A::ArrayDiagonal)) {
        let mut inverse: Vec<i64> = vec![];
        let mut last: Vec<i64> = vec![];
        let ranks: Vec<i64> = args.iter().map(get_rank).collect::<Result<_>>()?;
        let cum = starts(&ranks);
        for (i, a) in args.iter().enumerate() {
            if is(a, A::ArrayDiagonal) {
                let nd = a.args().len() as i64 - 1;
                let i1 = get_rank(a)? - nd;
                inverse.extend(range(0, i1).map(|j| cum[i] + j));
                last.extend(range(i1, i1 + nd).map(|j| cum[i] + j));
            } else {
                inverse.extend(range(0, ranks[i]).map(|j| cum[i] + j));
            }
        }
        inverse.extend(last);
        let inner: Vec<Expr> = args
            .iter()
            .map(|a| {
                if is(a, A::ArrayDiagonal) {
                    a.args()[0].clone()
                } else {
                    a.clone()
                }
            })
            .collect();
        let tp = tensor_product(&ctx, inner)?;
        let ranks2: Vec<i64> = args
            .iter()
            .map(|a| {
                if is(a, A::ArrayDiagonal) {
                    subrank(a)
                } else {
                    get_rank(a)
                }
            })
            .collect::<Result<_>>()?;
        let cum2 = starts(&ranks2);
        let mut groups: Vec<Vec<usize>> = vec![];
        for (i, a) in args.iter().enumerate() {
            if is(a, A::ArrayDiagonal) {
                for g in super::groups(a)? {
                    groups.push(g.iter().map(|&k| (cum2[i] + k as i64) as usize).collect());
                }
            }
        }
        let inverse: Vec<usize> = inverse.iter().map(|&x| x as usize).collect();
        let d = super::diagonal::diagonal(&ctx, &tp, groups, false)?;
        return super::permute::permute_dims(&ctx, &d, &super::perm::invert(&inverse));
    }

    Ok(raw(&ctx, A::ArrayTensorProduct, args))
}
