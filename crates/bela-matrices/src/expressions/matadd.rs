//! `MatAdd`, a sum of matrices, and its canonicalization (`matadd.py`).

use super::shape::validate_matadd;
use super::special::generic_zero;
use super::{MatClass, class, is, is_explicit, is_matrix, raw};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `MatAdd(*args, evaluate=False, check=True)`.
pub fn new(ctx: &Context, args: Vec<Expr>, check: bool) -> Result<Expr> {
    if args.is_empty() {
        return Ok(generic_zero(ctx));
    }
    let args: Vec<Expr> = args
        .into_iter()
        .filter(|a| !is(a, MatClass::GenericZeroMatrix))
        .collect();
    if !args.iter().all(is_matrix) {
        return Err(Error::Type("Mix of Matrix and Scalar symbols".into()));
    }
    if check && !args.is_empty() {
        validate_matadd(&args)?;
    }
    Ok(raw(ctx, MatClass::MatAdd, args))
}

/// `MatAdd(*args, evaluate=True)`.
pub fn new_evaluated(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    canonicalize(&new(ctx, args, true)?)
}

/// `as_coeff_mmul()`: the scalar factor and the product of the matrices
/// (a `MatMul`, even of one matrix).
pub fn as_coeff_mmul(e: &Expr) -> Result<(Expr, Expr)> {
    let ctx = e.context();
    if is(e, MatClass::MatMul) {
        let (coeff, mats) = super::matmul::as_coeff_matrices(e)?;
        return Ok((coeff, raw(&ctx, MatClass::MatMul, mats)));
    }
    Ok((ctx.one(), raw(&ctx, MatClass::MatMul, vec![e.clone()])))
}

/// `unpack`: a node with one argument is that argument.
pub(crate) fn unpack(e: &Expr) -> Expr {
    if e.args().len() == 1 {
        e.args()[0].clone()
    } else {
        e.clone()
    }
}

/// `flatten`: inline the arguments of nested nodes of the same class.
pub(crate) fn flatten(e: &Expr) -> Expr {
    let c = class(e).expect("matrix node");
    if !e.args().iter().any(|a| class(a) == Some(c)) {
        return e.clone();
    }
    let mut args = Vec::new();
    for a in e.args() {
        if class(a) == Some(c) {
            args.extend(a.args().iter().cloned());
        } else {
            args.push(a.clone());
        }
    }
    raw(&e.context(), c, args)
}

/// `rm_id(isid)`: drop the identities (keeping one if all are).
pub(crate) fn rm_id(e: &Expr, isid: impl Fn(&Expr) -> bool) -> Expr {
    let ids: Vec<bool> = e.args().iter().map(&isid).collect();
    let n = ids.iter().filter(|x| **x).count();
    let c = class(e).expect("matrix node");
    if n == 0 {
        e.clone()
    } else if n != ids.len() {
        let args = e
            .args()
            .iter()
            .zip(&ids)
            .filter(|(_, id)| !**id)
            .map(|(a, _)| a.clone())
            .collect();
        raw(&e.context(), c, args)
    } else {
        raw(&e.context(), c, vec![e.args()[0].clone()])
    }
}

/// `glom(matrix_of, factor_of, combine)`: `A + 2*A` is `3*A`.
fn glom(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut groups: Vec<(Expr, Vec<Expr>)> = Vec::new();
    for a in e.args() {
        let (coeff, mmul) = as_coeff_mmul(a)?;
        let mat = unpack(&mmul);
        match groups.iter_mut().find(|(m, _)| *m == mat) {
            Some((_, cs)) => cs.push(coeff),
            None => groups.push((mat, vec![coeff])),
        }
    }
    let mut newargs = Vec::with_capacity(groups.len());
    for (mat, coeffs) in groups {
        let cnt = coeffs
            .into_iter()
            .fold(ctx.zero(), |acc, c| ctx.add_(vec![acc, c]));
        newargs.push(if cnt.is_one() {
            mat
        } else {
            super::ops::mul(&cnt, &mat)?
        });
    }
    let same = {
        let mut a: Vec<&Expr> = newargs.iter().collect();
        let mut b: Vec<&Expr> = e.args().iter().collect();
        a.sort_unstable();
        a.dedup();
        b.sort_unstable();
        b.dedup();
        a == b
    };
    Ok(if same {
        e.clone()
    } else {
        raw(&ctx, MatClass::MatAdd, newargs)
    })
}

/// `merge_explicit`: add up the explicit matrices.
pub fn merge_explicit(e: &Expr) -> Result<Expr> {
    let (explicit, rest): (Vec<Expr>, Vec<Expr>) = e.args().iter().cloned().partition(is_explicit);
    if explicit.len() <= 1 {
        return Ok(e.clone());
    }
    let mut it = explicit.into_iter();
    let mut sum = it.next().unwrap();
    for m in it {
        sum = super::ops::explicit_add(&sum, &m)?;
    }
    let mut args = rest;
    args.push(sum);
    new(&e.context(), args, true)
}

/// `sort(default_sort_key)`.
fn sort(e: &Expr) -> Expr {
    let mut args = e.args().to_vec();
    args.sort_by_cached_key(crate::order::sort_key);
    if args.as_slice() == e.args() {
        return e.clone();
    }
    raw(&e.context(), MatClass::MatAdd, args)
}

/// One step of `do_one(*rules)`: the first rule that changes `e`.
fn step(e: &Expr) -> Result<Expr> {
    let zero = |x: &Expr| x.is_zero() || super::is(x, MatClass::ZeroMatrix);
    let rules: [super::Rule; 6] = [
        &|e| Ok(rm_id(e, zero)),
        &|e| Ok(unpack(e)),
        &|e| Ok(flatten(e)),
        &glom,
        &merge_explicit,
        &|e| Ok(sort(e)),
    ];
    for rule in rules {
        let r = rule(e)?;
        if r != *e {
            return Ok(r);
        }
    }
    Ok(e.clone())
}

/// `canonicalize`: the rules applied while the expression is a `MatAdd`
/// and changes.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    while is(&e, MatClass::MatAdd) {
        let next = step(&e)?;
        if next == e {
            break;
        }
        e = next;
    }
    Ok(e)
}

/// `MatAdd.doit()` of a sum whose arguments are done.
pub fn doit(e: &Expr) -> Result<Expr> {
    canonicalize(&new(&e.context(), e.args().to_vec(), true)?)
}

/// `MatAdd._eval_transpose` (`f` is `transpose`) and `_eval_adjoint`
/// (`f` is `adjoint`): applied to each term, then done.
pub(crate) fn map_terms(e: &Expr, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
    let args = e.args().iter().map(f).collect::<Result<Vec<_>>>()?;
    doit(&new(&e.context(), args, true)?)
}
