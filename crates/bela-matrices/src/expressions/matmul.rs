//! `MatMul`, a product of matrices (and scalars), and its
//! canonicalization (`matmul.py`).

use super::matadd::{flatten, rm_id, unpack};
use super::shape::validate_matmul;
use super::special::{generic_identity, is_identity, is_zero_matrix};
use super::{MatClass, is, is_explicit, is_matrix, is_square, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr};

/// `MatMul(*args, evaluate=False, check=True)`: a product without
/// matrices is the product of its scalars.
pub fn new(ctx: &Context, args: Vec<Expr>, check: bool) -> Result<Expr> {
    if args.is_empty() {
        return Ok(generic_identity(ctx));
    }
    let args: Vec<Expr> = args
        .into_iter()
        .filter(|a| !is(a, MatClass::GenericIdentity))
        .collect();
    let obj = raw(ctx, MatClass::MatMul, args);
    let (factor, mats) = as_coeff_matrices(&obj)?;
    if check {
        validate_matmul(&mats)?;
    }
    if mats.is_empty() {
        return Ok(factor);
    }
    Ok(obj)
}

/// `MatMul(*args, evaluate=True)`.
pub fn new_evaluated(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    canonicalize(&new(ctx, args, true)?)
}

/// `as_coeff_matrices()`: the product of the scalars, and the matrices.
pub fn as_coeff_matrices(e: &Expr) -> Result<(Expr, Vec<Expr>)> {
    let ctx = e.context();
    let (mats, scalars): (Vec<Expr>, Vec<Expr>) = e.args().iter().cloned().partition(is_matrix);
    let coeff = ctx.mul_(scalars);
    if crate::assume::ask(&coeff, crate::assume::Fact::Commutative) == Some(false) {
        return Err(Error::NotImplemented(
            "noncommutative scalars in MatMul are not supported.".into(),
        ));
    }
    Ok((coeff, mats))
}

/// `newmul(*args)`: the unchecked product, without a leading 1.
fn newmul(ctx: &Context, mut args: Vec<Expr>) -> Expr {
    if args.first().is_some_and(Expr::is_one) {
        args.remove(0);
    }
    raw(ctx, MatClass::MatMul, args)
}

/// `distribute_monom`: `2*(A + B)` is `2*A + 2*B`.
fn distribute_monom(e: &Expr) -> Result<Expr> {
    let a = e.args();
    if a.len() == 2 {
        let ctx = e.context();
        let rational = |x: &Expr| {
            matches!(
                x.as_number(),
                Some(crate::Number::Integer(_) | crate::Number::Rational(_))
            )
        };
        let dist = |sum: &Expr, k: &Expr, left: bool| -> Result<Expr> {
            let terms = sum
                .args()
                .iter()
                .map(|m| {
                    let args = if left {
                        vec![k.clone(), m.clone()]
                    } else {
                        vec![m.clone(), k.clone()]
                    };
                    doit(&new(&ctx, args, true)?)
                })
                .collect::<Result<Vec<_>>>()?;
            super::matadd::new(&ctx, terms, true)
        };
        if is(&a[0], MatClass::MatAdd) && rational(&a[1]) {
            return dist(&a[0], &a[1], false);
        }
        if is(&a[1], MatClass::MatAdd) && rational(&a[0]) {
            return dist(&a[1], &a[0], true);
        }
    }
    Ok(e.clone())
}

/// `any_zeros`: a zero factor makes the product a `ZeroMatrix`.
fn any_zeros(e: &Expr) -> Result<Expr> {
    let zero = |x: &Expr| {
        if is_matrix(x) {
            is_zero_matrix(x)
        } else {
            crate::assume::ask(x, crate::assume::Fact::Zero) == Some(true)
        }
    };
    if e.args().iter().any(zero) {
        let mats: Vec<&Expr> = e.args().iter().filter(|x| is_matrix(x)).collect();
        let (r, c) = (shape(mats[0])?.0, shape(mats[mats.len() - 1])?.1);
        return super::special::zero(&e.context(), &r, &c);
    }
    Ok(e.clone())
}

/// `remove_ids`: drop the identity matrices.
fn remove_ids(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mats) = as_coeff_matrices(e)?;
    let mmul = raw(&ctx, MatClass::MatMul, mats);
    let result = rm_id(&mmul, |x| is_identity(x) == Some(true));
    if result != mmul {
        let mut args = vec![factor];
        args.extend(result.args().iter().cloned());
        return Ok(newmul(&ctx, args));
    }
    Ok(e.clone())
}

/// `factor_in_front`: the scalars, multiplied, go first.
fn factor_in_front(e: &Expr) -> Result<Expr> {
    let (factor, mats) = as_coeff_matrices(e)?;
    if !factor.is_one() {
        let mut args = vec![factor];
        args.extend(mats);
        return Ok(newmul(&e.context(), args));
    }
    Ok(e.clone())
}

/// `combine_one_matrices`: `OneMatrix(2, 3)*OneMatrix(3, 4)` is
/// `3*OneMatrix(2, 4)`.
fn combine_one_matrices(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (mut factor, mats) = as_coeff_matrices(e)?;
    let mut new_args: Vec<Expr> = vec![mats[0].clone()];
    for b in &mats[1..] {
        let a = new_args.last().unwrap().clone();
        if !is(&a, MatClass::OneMatrix) || !is(b, MatClass::OneMatrix) {
            new_args.push(b.clone());
            continue;
        }
        new_args.pop();
        new_args.push(raw(
            &ctx,
            MatClass::OneMatrix,
            vec![shape(&a)?.0, shape(b)?.1],
        ));
        factor = ctx.mul_(vec![factor, shape(&a)?.1]);
    }
    let mut args = vec![factor];
    args.extend(new_args);
    Ok(newmul(&ctx, args))
}

/// `combine_powers`: `A*A**2` is `A**3`, and inverses cancel.
fn combine_powers(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mut args) = as_coeff_matrices(e)?;
    let mut new_args: Vec<Expr> = vec![args[0].clone()];
    let mut i = 1;
    while i < args.len() {
        let a = new_args.last().unwrap().clone();
        let b = args[i].clone();
        if is(&b, MatClass::Inverse) && is(&b.args()[0], MatClass::MatMul) {
            let bargs = b.args()[0].args();
            let l = bargs.len();
            if new_args.len() >= l && new_args[new_args.len() - l..] == *bargs {
                new_args.truncate(new_args.len() - l);
                new_args.push(super::special::identity(&ctx, &shape(&b)?.0)?);
                i += 1;
                continue;
            }
        }
        if is(&a, MatClass::Inverse) && is(&a.args()[0], MatClass::MatMul) {
            let aargs = a.args()[0].args();
            let l = aargs.len();
            if i + l <= args.len() && args[i..i + l] == *aargs {
                let id = super::special::identity(&ctx, &shape(&a)?.0)?;
                *new_args.last_mut().unwrap() = id.clone();
                for arg in args.iter_mut().skip(i).take(l) {
                    *arg = id.clone();
                }
                i += 1;
                continue;
            }
        }
        if is_square(&a)? == Some(false) || is_square(&b)? == Some(false) {
            new_args.push(b);
            i += 1;
            continue;
        }
        let base_exp = |x: &Expr| {
            if matches!(super::class(x), Some(MatClass::MatPow | MatClass::Inverse)) {
                (x.args()[0].clone(), x.args()[1].clone())
            } else {
                (x.clone(), ctx.one())
            }
        };
        let (a_base, a_exp) = base_exp(&a);
        let (b_base, b_exp) = base_exp(&b);
        if a_base == b_base {
            let exp = ctx.add_(vec![a_exp, b_exp]);
            *new_args.last_mut().unwrap() =
                super::matpow::doit_shallow(&super::matpow::new(&ctx, &a_base, &exp)?)?;
            i += 1;
            continue;
        } else if !is_explicit(&b_base) {
            let inv = match super::doit::inverse(&b_base) {
                Ok(v) => Some(v),
                Err(Error::NonInvertible(_)) => None,
                Err(e) => return Err(e),
            };
            if inv.is_some_and(|v| v == a_base) {
                let exp = ctx.sub_(&a_exp, &b_exp);
                *new_args.last_mut().unwrap() =
                    super::matpow::doit_shallow(&super::matpow::new(&ctx, &a_base, &exp)?)?;
                i += 1;
                continue;
            }
        }
        new_args.push(b);
        i += 1;
    }
    let mut out = vec![factor];
    out.extend(new_args);
    Ok(newmul(&ctx, out))
}

/// `merge_explicit`: multiply adjacent explicit matrices (and numbers).
fn merge_explicit(e: &Expr) -> Result<Expr> {
    let a = e.args();
    if !a.iter().any(is_explicit) {
        return Ok(e.clone());
    }
    // `isinstance(arg, (MatrixBase, Number))`: `oo`, `-oo` and `nan` are
    // Numbers (`zoo` is not), and `last * arg` is Python's: `NaN.__mul__`
    // returns `nan` itself.
    let nan = |x: &Expr| matches!(x.node(), crate::Node::Special(crate::Special::NaN));
    let number = |x: &Expr| {
        x.as_number().is_some()
            || matches!(x.node(), crate::Node::Special(s) if s.is_number_class())
    };
    let mergeable = |x: &Expr| is_explicit(x) || number(x);
    let mut newargs = Vec::new();
    let mut last = a[0].clone();
    for arg in &a[1..] {
        if mergeable(arg) && mergeable(&last) {
            last = if nan(&last) {
                last
            } else {
                super::ops::mul(&last, arg)?
            };
        } else {
            newargs.push(last);
            last = arg.clone();
        }
    }
    newargs.push(last);
    new(&e.context(), newargs, true)
}

/// The canonicalization rule `name` of `matmul.py` (`any_zeros`,
/// `remove_ids`, ...) applied once to the `MatMul` `e`; `None` for an
/// unknown name.
pub fn rule(name: &str, e: &Expr) -> Option<Result<Expr>> {
    let f: super::Rule = match name {
        "distribute_monom" => &distribute_monom,
        "any_zeros" => &any_zeros,
        "remove_ids" => &remove_ids,
        "factor_in_front" => &factor_in_front,
        "combine_one_matrices" => &combine_one_matrices,
        "combine_powers" => &combine_powers,
        "merge_explicit" => &merge_explicit,
        "combine_permutations" => &super::permutation::combine_permutations,
        _ => return None,
    };
    // `mul.as_coeff_matrices()` exists on a MatMul only.
    if matches!(
        name,
        "factor_in_front" | "combine_powers" | "combine_one_matrices"
    ) && !is(e, MatClass::MatMul)
    {
        return Some(Err(Error::Attribute(format!(
            "'{}' object has no attribute 'as_coeff_matrices'",
            crate::order::class_name(e)
        ))));
    }
    Some(f(e))
}

/// One step of `do_one(*rules)`.
fn step(e: &Expr) -> Result<Expr> {
    let rules: [super::Rule; 11] = [
        &distribute_monom,
        &any_zeros,
        &remove_ids,
        &combine_one_matrices,
        &combine_powers,
        &|e| Ok(unpack(e)),
        &|e| Ok(rm_id(e, Expr::is_one)),
        &merge_explicit,
        &factor_in_front,
        &|e| Ok(flatten(e)),
        &super::permutation::combine_permutations,
    ];
    for rule in rules {
        let r = rule(e)?;
        if r != *e {
            return Ok(r);
        }
    }
    Ok(e.clone())
}

/// `canonicalize`: the rules applied while the expression is a `MatMul`
/// and changes.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    while is(&e, MatClass::MatMul) {
        let next = step(&e)?;
        if next == e {
            break;
        }
        e = next;
    }
    Ok(e)
}

/// `MatMul.doit()` of a product whose arguments are done.
pub fn doit(e: &Expr) -> Result<Expr> {
    if !is(e, MatClass::MatMul) {
        return Ok(e.clone());
    }
    canonicalize(&new(&e.context(), e.args().to_vec(), true)?)
}

// The `dummy_generator` `MatMul._entry` hands to the `_entry` of its
// factors: the number of the next `Dummy('i_<n>')`, while one runs.
use crate::build::memo::DUMMY_GENERATOR;

/// Run `f` without the `dummy_generator` of an enclosing `MatMul._entry`
/// (as `__getitem__`, which doesn't pass it on).
pub(crate) fn without_dummy_generator<T>(f: impl FnOnce() -> T) -> T {
    let saved = DUMMY_GENERATOR.replace(None);
    let _scope = crate::unwind::OnDrop(|| DUMMY_GENERATOR.set(saved));
    f()
}

/// `MatMul._entry(i, j)`: a sum over the inner indices, done when the
/// bounds are integers.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (coeff, mats) = as_coeff_matrices(e)?;
    if mats.len() == 1 {
        let x = super::matexpr::getitem(&mats[0], i, j)?;
        return Ok(ctx.mul_(vec![coeff, x]));
    }
    let outer = DUMMY_GENERATOR.get();
    let mut counter = outer.unwrap_or(1);
    let mut indices = vec![i.clone()];
    for _ in 1..mats.len() {
        indices.push(ctx.dummy(Some(&format!("i_{counter}")), &[], None)?);
        counter += 1;
    }
    indices.push(j.clone());
    let ranges: Vec<Expr> = mats[..mats.len() - 1]
        .iter()
        .map(|m| Ok(ctx.sub_(&shape(m)?.1, &ctx.one())))
        .collect::<Result<_>>()?;
    let mut factors = Vec::with_capacity(mats.len());
    DUMMY_GENERATOR.set(Some(counter));
    let scope = crate::unwind::OnDrop(|| {
        if outer.is_none() {
            DUMMY_GENERATOR.set(None);
        }
    });
    for (k, m) in mats.iter().enumerate() {
        factors.push(super::matexpr::entry(m, &indices[k], &indices[k + 1])?);
    }
    drop(scope);
    let body = ctx.mul_(factors);
    let limits = indices[1..indices.len() - 1]
        .iter()
        .zip(&ranges)
        .map(|(v, hi)| ctx.tuple(&[v.clone(), ctx.zero(), hi.clone()]))
        .collect::<Result<Vec<_>>>()?;
    let sum = ctx.limits_new(Compound::Sum, &body, &limits, 1)?;
    let result = ctx.mul_(vec![coeff, sum]);
    // Don't waste time in doit when the bounds are symbolic.
    let integer_bounds = ranges
        .iter()
        .any(|r| matches!(r.as_number(), Some(crate::Number::Integer(_))));
    if integer_bounds {
        return ctx.doit(&result);
    }
    Ok(result)
}

/// `MatMul._eval_transpose`: the reversed product of the transposes.
pub(crate) fn eval_transpose(e: &Expr) -> Result<Expr> {
    let (coeff, mats) = as_coeff_matrices(e)?;
    let mut args = vec![coeff];
    for m in mats.iter().rev() {
        args.push(super::doit::transpose(m)?);
    }
    // `MatMul(...).doit()`: deep, as SymPy's.
    super::doit::doit(&new(&e.context(), args, true)?, true)
}

/// `MatMul._eval_adjoint`.
pub(crate) fn eval_adjoint(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let args = e
        .args()
        .iter()
        .rev()
        .map(super::doit::adjoint)
        .collect::<Result<Vec<_>>>()?;
    super::doit::doit(&new(&ctx, args, true)?, true)
}

/// `MatMul._eval_inverse`.
pub(crate) fn eval_inverse(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut square = true;
    for a in e.args().iter().filter(|a| is_matrix(a)) {
        if is_square(a)? != Some(true) {
            square = false;
        }
    }
    if square {
        let args = e
            .args()
            .iter()
            .rev()
            .map(|a| {
                if is_matrix(a) {
                    super::doit::inverse(a)
                } else {
                    Ok(ctx.pow_(a, &ctx.int(-1)))
                }
            })
            .collect::<Result<Vec<_>>>()?;
        return doit(&new(&ctx, args, true)?);
    }
    Ok(raw(&ctx, MatClass::Inverse, vec![e.clone(), ctx.int(-1)]))
}

/// `only_squares(*matrices)`: the product split into square blocks.
pub fn only_squares(mats: &[Expr]) -> Result<Vec<Expr>> {
    let ctx = mats[0].context();
    if shape(&mats[0])?.0 != shape(&mats[mats.len() - 1])?.1 {
        return Err(Error::Unsupported(
            "Invalid matrices being multiplied".into(),
        ));
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (i, m) in mats.iter().enumerate() {
        if shape(m)?.1 == shape(&mats[start])?.0 {
            out.push(doit(&new(&ctx, mats[start..=i].to_vec(), true)?)?);
            start = i + 1;
        }
    }
    Ok(out)
}

/// `MatMul._eval_determinant`.
pub(crate) fn eval_determinant(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mats) = as_coeff_matrices(e)?;
    let squares = only_squares(&mats)?;
    let rows = shape(e)?.0;
    let mut dets = Vec::new();
    for s in squares {
        dets.push(super::determinant::new(&ctx, &s)?);
    }
    Ok(ctx.mul_(vec![ctx.pow_(&factor, &rows), ctx.mul_(dets)]))
}

/// `MatMul._eval_trace`: `Trace(2*A)` is `2*Trace(A)`.
pub(crate) fn eval_trace(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let (factor, mats) = as_coeff_matrices(e)?;
    if factor.is_one() {
        return Ok(None);
    }
    let mmul = doit(&raw(&ctx, MatClass::MatMul, mats))?;
    Ok(Some(ctx.mul_(vec![factor, super::trace::trace(&mmul)?])))
}
