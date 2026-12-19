//! `PermutationMatrix(perm)` and `MatrixPermute(M, perm, axis)`
//! (`permutation.py`), and MatMul's `combine_permutations`. A
//! `Permutation` is an opaque node whose argument is its array form.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.

mod native;

use bela_combinatorics::perm;

use super::{MatClass, class, is, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Func, Node};

/// The class of `AppliedPermutation(perm, x)` (a Python class, set when
/// the bindings load it).
static APPLIED: std::sync::OnceLock<crate::opaque::OpaqueClass> = std::sync::OnceLock::new();

/// Register the `AppliedPermutation` class.
pub fn set_applied_permutation_class(c: crate::opaque::OpaqueClass) {
    let _ = APPLIED.set(c);
}

/// The class of `Permutation` (a Python class, set when the bindings load
/// it).
static PERMUTATION: std::sync::OnceLock<crate::opaque::OpaqueClass> = std::sync::OnceLock::new();

/// Register the `Permutation` class.
pub fn set_permutation_class(c: crate::opaque::OpaqueClass) {
    let _ = PERMUTATION.set(c);
}

/// A `Permutation` node for the array form `af`.
pub fn permutation_node(ctx: &Context, af: &[usize]) -> Result<Expr> {
    // Python may register its own class; standalone engine clients use a
    // native definition without preventing a later Python registration.
    let class = PERMUTATION.get().unwrap_or_else(|| native::class());
    let key: Vec<String> = af.iter().map(usize::to_string).collect();
    ctx.opaque(class, &[ctx.str_atom(&key.join(","))])
}

/// The array form of a `Permutation` node.
pub fn array_form(e: &Expr) -> Option<Vec<usize>> {
    let Node::Opaque(c, args) = e.node() else {
        return None;
    };
    if c.name() != "Permutation" || args.len() != 1 {
        return None;
    }
    let Node::Str(s) = args[0].node() else {
        return None;
    };
    if s.is_empty() {
        return Some(vec![]);
    }
    s.split(',').map(|x| x.parse().ok()).collect()
}

/// A `Permutation` node like `proto` (its class) for `af`.
pub fn permutation_like(proto: &Expr, af: &[usize]) -> Result<Expr> {
    let Node::Opaque(c, _) = proto.node() else {
        return Err(Error::Type("not a Permutation".into()));
    };
    let ctx = proto.context();
    let key: Vec<String> = af.iter().map(usize::to_string).collect();
    ctx.opaque(c, &[ctx.str_atom(&key.join(","))])
}

fn af(e: &Expr) -> Result<Vec<usize>> {
    array_form(e).ok_or_else(|| Error::Type("not a Permutation".into()))
}

fn comb_err(e: bela_combinatorics::Error) -> Error {
    match e.kind {
        bela_combinatorics::ErrorKind::Type => Error::Type(e.message),
        bela_combinatorics::ErrorKind::NotImplemented => Error::NotImplemented(e.message),
        bela_combinatorics::ErrorKind::Index => Error::Index(e.message),
        bela_combinatorics::ErrorKind::Value => Error::InvalidArgument(e.message),
    }
}

/// `PermutationMatrix(perm)`.
pub fn new(ctx: &Context, p: &Expr) -> Result<Expr> {
    if array_form(p).is_none() {
        return Err(Error::InvalidArgument(format!(
            "{} must be a SymPy Permutation instance.",
            bela_core::display::to_str(p)
        )));
    }
    Ok(raw(ctx, MatClass::PermutationMatrix, vec![p.clone()]))
}

/// The shape `(size, size)`.
pub fn size(e: &Expr) -> Result<Expr> {
    Ok(e.context().int(af(&e.args()[0])?.len() as i64))
}

/// `is_Identity`.
pub fn is_identity(e: &Expr) -> Option<bool> {
    Some(perm::is_identity(&array_form(&e.args()[0])?))
}

/// `doit()`: the identity permutation's matrix is `Identity`.
pub fn doit(e: &Expr) -> Result<Expr> {
    if is_identity(e) == Some(true) {
        return super::special::identity(&e.context(), &size(e)?);
    }
    Ok(e.clone())
}

/// `perm.apply(i)`: the image of an integer, else
/// `AppliedPermutation(perm, i)`.
pub fn apply(p: &Expr, i: &Expr) -> Result<Expr> {
    use crate::assume::{Fact, ask};
    let ctx = i.context();
    let a = af(p)?;
    let n = a.len() as i64;
    if ask(i, Fact::Integer) == Some(false) {
        return Err(Error::NotImplemented(format!(
            "{} should be an integer.",
            bela_core::display::to_str(i)
        )));
    }
    let out = || {
        Error::NotImplemented(format!(
            "{} should be an integer between 0 and {}",
            bela_core::display::to_str(i),
            n - 1
        ))
    };
    if ctx.is_lt(i, &ctx.zero()) == Some(true) || ctx.is_ge(i, &ctx.int(n)) == Some(true) {
        return Err(out());
    }
    if let Some(k) = super::as_int(i) {
        return Ok(ctx.int(a[k as usize] as i64));
    }
    let class = APPLIED.get().unwrap_or_else(|| native::applied_class());
    ctx.opaque(class, &[p.clone(), i.clone()])
}

/// `_entry(i, j)`: `KroneckerDelta(perm.apply(i), j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let pi = apply(&e.args()[0], i)?;
    ctx.func(Func::KroneckerDelta, &[pi, j.clone()])
}

/// `_eval_power(exp)`: the matrix of the permutation's power.
pub fn eval_power(e: &Expr, exp: &Expr) -> Result<Expr> {
    let p = &e.args()[0];
    let n =
        super::as_int(exp).ok_or_else(|| Error::Type("Cannot convert symbols to int".into()))?;
    let q = permutation_like(p, &perm::pow(&af(p)?, n))?;
    doit(&new(&e.context(), &q)?)
}

/// `_eval_inverse()` (and the transpose and adjoint).
pub fn inverse(e: &Expr) -> Result<Expr> {
    let p = &e.args()[0];
    let q = permutation_like(p, &perm::invert(&af(p)?))?;
    new(&e.context(), &q)
}

/// `_eval_determinant()`: the permutation's signature.
pub fn determinant(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    Ok(ctx.int(if perm::parity(&af(&e.args()[0])?) == 0 {
        1
    } else {
        -1
    }))
}

/// `combine_permutations(mul)`: adjacent permutation matrices multiplied
/// as permutations.
pub fn combine_permutations(e: &Expr) -> Result<Expr> {
    let args = e.args();
    if args.len() < 2 {
        return Ok(e.clone());
    }
    let ctx = e.context();
    let mut result = vec![args[0].clone()];
    for b in &args[1..] {
        let a = result.last().unwrap();
        if is(a, MatClass::PermutationMatrix) && is(b, MatClass::PermutationMatrix) {
            let (p, q) = (&a.args()[0], &b.args()[0]);
            let pq = permutation_like(p, &perm::mul(&af(p)?, &af(q)?))?;
            *result.last_mut().unwrap() = new(&ctx, &pq)?;
        } else {
            result.push(b.clone());
        }
    }
    super::matmul::new(&ctx, result, true)
}

/// `_eval_rewrite_as_BlockDiagMatrix`: the matrix as the block diagonal
/// matrix of the permutations of its independent groups of cycles.
pub fn rewrite_as_block_diag(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let p = &e.args()[0];
    let full = perm::forms::full_cyclic_form(&af(p)?);
    let mut picks: Vec<Vec<Vec<usize>>> = vec![];
    let (mut a, mut b, mut c) = (0usize, 0usize, 0usize);
    let mut flag = false;
    let mut temp: Vec<Vec<usize>> = vec![];
    for cycle in full {
        let l = cycle.len();
        let m = *cycle.iter().max().unwrap();
        if !flag {
            if m + 1 > a + l {
                flag = true;
                temp = vec![cycle];
                b = m;
                c = l;
            } else {
                picks.push(vec![cycle]);
                a += l;
            }
        } else if m > b {
            if m + 1 == a + c + l {
                temp.push(cycle);
                picks.push(std::mem::take(&mut temp));
                flag = false;
                a = m + 1;
            } else {
                b = m;
                temp.push(cycle);
                c += l;
            }
        } else if b + 1 == a + c + l {
            temp.push(cycle);
            picks.push(std::mem::take(&mut temp));
            flag = false;
            a = b + 1;
        } else {
            temp.push(cycle);
            c += l;
        }
    }
    let mut offset = 0;
    let mut blocks = vec![];
    for pick in picks {
        let mut l = 0;
        let cycles: Vec<Vec<i64>> = pick
            .iter()
            .map(|cy| {
                l += cy.len();
                cy.iter().map(|&i| (i - offset) as i64).collect()
            })
            .collect();
        offset += l;
        let q = perm::forms::from_cycles(&cycles, None).map_err(comb_err)?;
        blocks.push(new(&ctx, &permutation_like(p, &q)?)?);
    }
    super::blockmatrix::diag(&ctx, blocks)
}

/// `MatrixPermute(mat, perm, axis)`: `perm` a `Permutation` (or a
/// `PermutationMatrix`), resized to the matrix along `axis`.
pub fn permute_new(ctx: &Context, mat: &Expr, p: &Expr, axis: &Expr) -> Result<Expr> {
    if !super::is_matrix(mat) {
        return Err(Error::InvalidArgument(format!(
            "{} must be a SymPy matrix instance.",
            bela_core::display::to_str(p)
        )));
    }
    let p = if is(p, MatClass::PermutationMatrix) {
        p.args()[0].clone()
    } else {
        p.clone()
    };
    let Some(a) = array_form(&p) else {
        return Err(Error::InvalidArgument(format!(
            "{} must be a SymPy Permutation or a PermutationMatrix instance",
            bela_core::display::to_str(&p)
        )));
    };
    let ax = match super::as_int(axis) {
        Some(k @ (0 | 1)) => k,
        _ => return Err(Error::InvalidArgument("The axis must be 0 or 1.".into())),
    };
    let (r, c) = shape(mat)?;
    let mat_size = if ax == 0 { r } else { c };
    let p = match super::as_int(&mat_size) {
        Some(n) if n as usize != a.len() => match perm::forms::resize(&a, n as usize) {
            Ok(Some(b)) => permutation_like(&p, &b)?,
            Ok(None) => p,
            Err(_) => {
                return Err(Error::InvalidArgument(format!(
                    "Size does not match between the permutation {} and the matrix {} threaded over the axis {} and cannot be converted.",
                    bela_core::display::to_str(&p),
                    bela_core::display::to_str(mat),
                    ax
                )));
            }
        },
        _ => p,
    };
    Ok(raw(
        ctx,
        MatClass::MatrixPermute,
        vec![mat.clone(), p, ctx.int(ax)],
    ))
}

/// `MatrixPermute.doit()` of a node whose arguments are done.
pub fn permute_doit(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (mat, p, axis) = (&e.args()[0], &e.args()[1], &e.args()[2]);
    let a = af(p)?;
    if perm::is_identity(&a) {
        return Ok(mat.clone());
    }
    if super::special::is_identity(mat) == Some(true) {
        if axis.is_zero() {
            return new(&ctx, p);
        }
        return new(&ctx, &permutation_like(p, &perm::invert(&a))?);
    }
    if matches!(class(mat), Some(MatClass::ZeroMatrix | MatClass::OneMatrix)) {
        return Ok(mat.clone());
    }
    if is(mat, MatClass::MatrixPermute) && mat.args()[2] == *axis {
        let q = &mat.args()[1];
        let pq = permutation_like(p, &perm::mul(&a, &af(q)?))?;
        return permute_new(&ctx, &mat.args()[0], &pq, axis);
    }
    Ok(e.clone())
}

/// `MatrixPermute._entry(i, j)`.
pub fn permute_entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let (mat, p, axis) = (&e.args()[0], &e.args()[1], &e.args()[2]);
    if axis.is_zero() {
        super::matexpr::getitem(mat, &apply(p, i)?, j)
    } else {
        super::matexpr::getitem(mat, i, &apply(p, j)?)
    }
}

/// `MatrixPermute._eval_rewrite_as_MatMul` (with the matrix already
/// rewritten).
pub fn permute_rewrite_as_matmul(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (mat, p, axis) = (&e.args()[0], &e.args()[1], &e.args()[2]);
    if axis.is_zero() {
        return super::matmul::new(&ctx, vec![new(&ctx, p)?, mat.clone()], true);
    }
    let inv = permutation_like(p, &perm::invert(&af(p)?))?;
    super::matmul::new(&ctx, vec![mat.clone(), new(&ctx, &inv)?], true)
}
