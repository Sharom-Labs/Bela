//! `KroneckerProduct` (`kronecker.py`).

use super::matadd::{flatten, unpack};
use super::special::is_identity;
use super::{MatClass, is, is_explicit, is_matrix, is_square, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;

/// `KroneckerProduct(*args, check=True)`: of identities, an identity.
pub fn new(ctx: &Context, args: Vec<Expr>, check: bool) -> Result<Expr> {
    if !args.is_empty() && args.iter().all(|a| is_identity(a) == Some(true)) {
        let mut rows = Vec::new();
        for a in &args {
            rows.push(shape(a)?.0);
        }
        let id = super::special::identity(ctx, &ctx.mul_(rows))?;
        if args.iter().all(is_explicit) {
            return super::matexpr::as_explicit(&id);
        }
        return Ok(id);
    }
    if check && !args.iter().all(is_matrix) {
        return Err(Error::Type("Mix of Matrix and Scalar symbols".into()));
    }
    Ok(raw(ctx, MatClass::KroneckerProduct, args))
}

/// `kronecker_product(*matrices)`.
pub fn kronecker_product(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    match args.len() {
        0 => Err(Error::Type("Empty Kronecker product is undefined".into())),
        1 => Ok(args[0].clone()),
        _ => super::doit::doit(&new(ctx, args, true)?, true),
    }
}

/// `matrix_kronecker_product(*matrices)` of explicit matrices: from the
/// right, each entry of a factor scales a copy of the product so far.
pub fn explicit(ctx: &Context, mats: &[Matrix]) -> Matrix {
    let mut acc = mats[mats.len() - 1].clone();
    for m in mats[..mats.len() - 1].iter().rev() {
        let (r, c) = (m.rows * acc.rows, m.cols * acc.cols);
        let mut data = vec![ctx.zero(); r * c];
        for bi in 0..m.rows {
            for bj in 0..m.cols {
                let block = ctx.matrix_scalar_mul(&acc, m.get(bi, bj), false);
                for i in 0..acc.rows {
                    for j in 0..acc.cols {
                        data[(bi * acc.rows + i) * c + bj * acc.cols + j] = block.get(i, j).clone();
                    }
                }
            }
        }
        acc = Matrix::new(r, c, data);
    }
    acc
}

/// `extract_commutative`: the scalar factors in front.
fn extract_commutative(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let mut c_part = Vec::new();
    let mut nc_part = Vec::new();
    for a in e.args() {
        if is(a, MatClass::MatMul) {
            let (c, nc): (Vec<Expr>, Vec<Expr>) =
                a.args().iter().cloned().partition(|x| !is_matrix(x));
            c_part.extend(c);
            nc_part.push(if nc.len() == 1 {
                nc[0].clone()
            } else {
                raw(&ctx, MatClass::MatMul, nc)
            });
        } else {
            nc_part.push(a.clone());
        }
    }
    let c = ctx.mul_(c_part);
    if !c.is_one() {
        let k = new(&ctx, nc_part, true)?;
        return super::ops::mul(&c, &k);
    }
    Ok(e.clone())
}

fn step(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let u = unpack(e);
    if u != *e {
        return Ok(u);
    }
    if e.args().iter().all(is_explicit) {
        let mats = e
            .args()
            .iter()
            .map(immutable::to_matrix)
            .collect::<Result<Vec<_>>>()?;
        return Ok(immutable::from_matrix(&ctx, &explicit(&ctx, &mats)));
    }
    let f = flatten(e);
    if f != *e {
        return Ok(f);
    }
    extract_commutative(e)
}

/// `canonicalize`.
pub fn canonicalize(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    while is(&e, MatClass::KroneckerProduct) {
        let next = step(&e)?;
        if next == e {
            break;
        }
        e = next;
    }
    Ok(e)
}

/// `KroneckerProduct.doit()` of a product whose arguments are done.
pub fn doit(e: &Expr) -> Result<Expr> {
    canonicalize(&new(&e.context(), e.args().to_vec(), true)?)
}

/// `_entry(i, j)`.
pub fn entry(e: &Expr, i: &Expr, j: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (mut i, mut j) = (i.clone(), j.clone());
    let mut result = ctx.one();
    for m in e.args().iter().rev() {
        let (r, c) = shape(m)?;
        let (qi, mi) = divmod(&ctx, &i, &r)?;
        let (qj, nj) = divmod(&ctx, &j, &c)?;
        i = qi;
        j = qj;
        result = ctx.mul_(vec![result, super::matexpr::getitem(m, &mi, &nj)?]);
    }
    Ok(result)
}

/// Python's `divmod(a, b)` of expressions: `(a // b, a % b)`.
fn divmod(ctx: &Context, a: &Expr, b: &Expr) -> Result<(Expr, Expr)> {
    let q = ctx.func(crate::Func::Floor, &[ctx.div_(a, b)])?;
    let r = ctx.func(crate::Func::Mod, &[a.clone(), b.clone()])?;
    Ok((q, r))
}

fn map_args(e: &Expr, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
    let args = e.args().iter().map(f).collect::<Result<Vec<_>>>()?;
    super::doit::doit(&new(&e.context(), args, true)?, true)
}

pub fn eval_transpose(e: &Expr) -> Result<Option<Expr>> {
    map_args(e, super::doit::transpose).map(Some)
}

pub fn eval_adjoint(e: &Expr) -> Result<Expr> {
    map_args(e, super::doit::adjoint)
}

pub fn eval_conjugate(e: &Expr) -> Result<Expr> {
    map_args(e, super::doit::conjugate)
}

pub fn eval_trace(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let ts = e
        .args()
        .iter()
        .map(super::trace::trace)
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(ctx.mul_(ts)))
}

pub fn eval_determinant(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    for a in e.args() {
        if is_square(a)? != Some(true) {
            return Ok(None);
        }
    }
    let m = shape(e)?.0;
    let mut out = Vec::new();
    for a in e.args() {
        let d = super::determinant::det(a)?;
        out.push(ctx.pow_(&d, &ctx.div_(&m, &shape(a)?.0)));
    }
    Ok(Some(ctx.mul_(out)))
}

pub fn eval_inverse(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let invs: Result<Vec<Expr>> = e.args().iter().map(super::doit::inverse).collect();
    match invs {
        Ok(v) => new(&ctx, v, true),
        Err(Error::Shape(_) | Error::NonSquare(_)) => super::matpow::inverse(&ctx, e, None),
        Err(err) => Err(err),
    }
}

/// The scalar coefficient and single Kronecker factor of an addend.
fn coeff_kron(e: &Expr) -> Result<Option<(Expr, Expr)>> {
    if is(e, MatClass::KroneckerProduct) {
        return Ok(Some((e.context().one(), e.clone())));
    }
    if is(e, MatClass::MatMul) {
        let (coefficient, matrices) = super::matmul::as_coeff_matrices(e)?;
        if matrices.len() == 1 && is(&matrices[0], MatClass::KroneckerProduct) {
            return Ok(Some((coefficient, matrices[0].clone())));
        }
    }
    Ok(None)
}

/// Master #30273: distributivity permits merging at most one differing slot.
/// Both products already belong to the same factor-shape group.
fn kronecker_merge_add(left: &(Expr, Expr), right: &(Expr, Expr)) -> Result<Option<(Expr, Expr)>> {
    let ((c1, a), (c2, b)) = (left, right);
    let mut different = None;
    for (i, (x, y)) in a.args().iter().zip(b.args()).enumerate() {
        if x != y {
            if different.is_some() {
                return Ok(None);
            }
            different = Some(i);
        }
    }
    let ctx = a.context();
    let Some(i) = different else {
        return Ok(Some((ctx.add_(vec![c1.clone(), c2.clone()]), a.clone())));
    };
    let mut factors = a.args().to_vec();
    let x = super::ops::mul(c1, &factors[i])?;
    let y = super::ops::mul(c2, &b.args()[i])?;
    factors[i] = super::ops::binary(super::ops::Op::Add, &x, &y)?.expect("matrices");
    Ok(Some((ctx.one(), new(&ctx, factors, true)?)))
}

/// `A._kronecker_mul(B)`: of matching shapes, the product of the products.
fn kronecker_mul(a: &Expr, b: &Expr) -> Result<Expr> {
    let (x, y) = (a.args(), b.args());
    let matching = is(b, MatClass::KroneckerProduct)
        && shape(a)?.1 == shape(b)?.0
        && x.len() == y.len()
        && x.iter()
            .zip(y)
            .map(|(p, q)| Ok(shape(p)?.1 == shape(q)?.0))
            .collect::<Result<Vec<bool>>>()?
            .into_iter()
            .all(|t| t);
    if matching {
        let prods = x
            .iter()
            .zip(y)
            .map(|(p, q)| super::ops::mul(p, q))
            .collect::<Result<Vec<_>>>()?;
        return new(&a.context(), prods, true);
    }
    super::ops::mul(a, b)
}

/// `kronecker_mat_add`: greedily merge compatible pairs by valid linearity.
fn kronecker_mat_add(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    // The products by the shapes of their factors, in order.
    type Group = (Vec<(Expr, Expr)>, Vec<(Expr, Expr)>);
    let mut groups: Vec<Group> = vec![];
    let mut nonkrons = vec![];
    for a in e.args() {
        let Some(pair) = coeff_kron(a)? else {
            nonkrons.push(a.clone());
            continue;
        };
        let key = pair
            .1
            .args()
            .iter()
            .map(shape)
            .collect::<Result<Vec<_>>>()?;
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(pair),
            None => groups.push((key, vec![pair])),
        }
    }
    if groups.is_empty() {
        return Ok(e.clone());
    }
    let mut krons = vec![];
    for (_, group) in groups {
        let mut merged = vec![];
        for pair in group {
            let mut matched = false;
            for other in &mut merged {
                if let Some(combined) = kronecker_merge_add(other, &pair)? {
                    *other = combined;
                    matched = true;
                    break;
                }
            }
            if !matched {
                merged.push(pair);
            }
        }
        for (coefficient, product) in merged {
            krons.push(super::ops::mul(&coefficient, &product)?);
        }
    }
    // Ordinary summands belong in the same matrix sum, not in a list
    // operand added to the result of the Kronecker reductions.
    krons.extend(nonkrons);
    super::matadd::new(&ctx, krons, true)
}

/// `kronecker_mat_mul`: adjacent Kronecker products multiplied factorwise.
fn kronecker_mat_mul(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mut mats) = super::matmul::as_coeff_matrices(e)?;
    let mut i = 0;
    while i + 1 < mats.len() {
        let (a, b) = (&mats[i], &mats[i + 1]);
        if is(a, MatClass::KroneckerProduct) && is(b, MatClass::KroneckerProduct) {
            mats[i] = kronecker_mul(a, b)?;
            mats.remove(i + 1);
        } else {
            i += 1;
        }
    }
    let prod = super::matmul::new(&ctx, mats, true)?;
    super::ops::mul(&factor, &prod)
}

/// `kronecker_mat_pow`: a power of a product of square factors is the
/// product of their powers.
fn kronecker_mat_pow(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (base, exp) = (&e.args()[0], &e.args()[1]);
    if is(base, MatClass::KroneckerProduct)
        && base
            .args()
            .iter()
            .map(|a| Ok(is_square(a)? == Some(true)))
            .collect::<Result<Vec<bool>>>()?
            .into_iter()
            .all(|t| t)
    {
        let pows = base
            .args()
            .iter()
            .map(|a| super::matpow::new(&ctx, a, exp))
            .collect::<Result<Vec<_>>>()?;
        return new(&ctx, pows, true);
    }
    Ok(e.clone())
}

/// `exhaust(condition(haskron, typed({MatAdd: ..., MatMul: ..., MatPow:
/// ...})))`.
fn combine_rule(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    loop {
        let haskron = super::is_matrix_expr(&e)
            && crate::traverse::post_order(std::slice::from_ref(&e))
                .iter()
                .any(|x| is(x, MatClass::KroneckerProduct));
        if !haskron {
            return Ok(e);
        }
        let next = match super::class(&e) {
            Some(MatClass::MatAdd) => kronecker_mat_add(&e)?,
            Some(MatClass::MatMul) => kronecker_mat_mul(&e)?,
            Some(MatClass::MatPow) => kronecker_mat_pow(&e)?,
            _ => e.clone(),
        };
        if next == e {
            return Ok(e);
        }
        e = next;
    }
}

/// `bottom_up(rule)`: the rule on the (unevaluated) rebuild with the
/// arguments done first.
fn combine_bottom_up(e: &Expr) -> Result<Expr> {
    let args = e.args();
    let new = if args.is_empty() {
        e.clone()
    } else {
        let new_args = args
            .iter()
            .map(combine_bottom_up)
            .collect::<Result<Vec<_>>>()?;
        if new_args.as_slice() == args {
            e.clone()
        } else {
            e.context().rebuild(e.node(), new_args)?
        }
    };
    combine_rule(&new)
}

/// `combine_kronecker(expr)`: products, sums and powers of Kronecker
/// products of compatible shapes as one Kronecker product, then `doit`.
pub fn combine_kronecker(e: &Expr) -> Result<Expr> {
    let mut e = e.clone();
    loop {
        let next = combine_bottom_up(&e)?;
        if next == e {
            break;
        }
        e = next;
    }
    super::doit::doit(&e, true)
}
