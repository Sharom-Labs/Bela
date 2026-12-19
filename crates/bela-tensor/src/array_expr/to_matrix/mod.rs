//! `convert_array_to_matrix` (`from_array_to_matrix.py`): matrix
//! expressions recognized in array expressions (contractions of pairs of
//! axes as products, traces, transposes, Hadamard products, ...).
//!
//! - this module: `_array2matrix` and the `_a2m_*` helpers;
//! - [`recognize`]: the recognition of products, traces and Hadamard
//!   products in an edited contraction, and the identity matrices removed;
//! - [`trivial`]: `_remove_trivial_dims`, which drops the axes of
//!   dimension one.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod recognize;
pub mod trivial;

use super::perm::{self, invert};
use super::shape::{get_rank, shape_of, ucodegen_subranks};
use super::{
    ArrClass as A, add, class, contraction, diagonal, elements, is, is_codegen, is_matrix_expr,
    permute, product,
};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use bela_matrices::MatClass as M;
use bela_matrices::expressions as mx;

/// A value that must be an expression (SymPy would fail to sympify the
/// `None` some conversions return).
pub(crate) fn req(e: Option<Expr>) -> Result<Expr> {
    e.ok_or_else(|| Error::Type("SympifyError: None".into()))
}

/// `convert_array_to_matrix(expr)`; `None` where SymPy returns `None`.
pub fn convert_array_to_matrix(e: &Expr) -> Result<Option<Expr>> {
    let Some(rec) = array2matrix(e)? else {
        return Ok(None);
    };
    let rec = absorb_scalars(&rec)?;
    Ok(Some(absorb_scalars(
        &trivial::remove_trivial_dims(&rec)?.0,
    )?))
}

/// `_array2matrix(expr)`.
pub fn array2matrix(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let a = e.args();
    Ok(Some(match class(e) {
        Some(A::ZeroArray) => {
            if get_rank(e)? == 2 {
                mx::special::zero(&ctx, &a[0], &a[1])?
            } else {
                e.clone()
            }
        }
        Some(A::ArrayTensorProduct) => {
            let args = a
                .iter()
                .map(|x| array2matrix(x).and_then(req))
                .collect::<Result<Vec<_>>>()?;
            a2m_tensor_product(&ctx, args)?
        }
        Some(A::ArrayContraction) => return contraction_to_matrix(e),
        Some(A::ArrayDiagonal) => {
            let inner = req(array2matrix(&a[0])?)?;
            let mut p = diagonal::diagonal(&ctx, &inner, super::groups(e)?, false)?;
            p = recognize::identify_hadamard_products(&p)?;
            if is(&p, A::ArrayDiagonal) {
                p = recognize::array_diag2contr_diagmatrix(&p)?;
            }
            if *e == p {
                return Ok(Some(e.clone()));
            }
            return array2matrix(&p);
        }
        Some(A::PermuteDims) => return permute_to_matrix(e),
        Some(A::ArrayAdd) => {
            let args = a
                .iter()
                .map(|x| array2matrix(x).and_then(req))
                .collect::<Result<Vec<_>>>()?;
            a2m_add(&ctx, args)?
        }
        Some(A::ArrayElementwiseApplyFunc) => {
            let sub = req(array2matrix(&a[1])?)?;
            let f = &a[0];
            if is_matrix_expr(&sub) {
                let (r, c) = mx::shape(&sub)?;
                if !(r.is_one() && c.is_one()) {
                    if let Some((w, p)) = match_power(f)? {
                        let hp = mx::hadamard::power(&ctx, &sub, &p)?;
                        return Ok(Some(super::times(&w, &hp)?));
                    }
                }
                elements::elementwise_apply(&ctx, f, &sub)?
            } else if !is_codegen(&sub) && !super::is_array_expr(&sub) {
                // A converted rank-zero operand (for example a trace) is
                // an ordinary commutative scalar, not an array wrapper.
                mx::applyfunc::apply(f, &sub)?
            } else {
                elements::apply_func(&ctx, f, &sub)?
            }
        }
        Some(A::ArrayElement) => {
            let ret = req(array2matrix(&a[0])?)?;
            if is_matrix_expr(&ret) {
                let idx = a[1].args();
                if idx.len() != 2 {
                    return Err(Error::Type(format!(
                        "MatrixElement.__new__() takes 4 positional arguments but {} were given",
                        idx.len() + 2
                    )));
                }
                mx::matexpr::element(&ctx, &ret, &idx[0], &idx[1])?
            } else {
                elements::array_element(&ctx, &ret, a[1].args().to_vec())?
            }
        }
        _ if matches!(e.node(), crate::expr::Node::Mul(_))
            && super::utils::contains_array_operation(e)
            && e.args()
                .iter()
                .map(get_rank)
                .collect::<Result<Vec<_>>>()?
                .iter()
                .all(|rank| *rank == 0) =>
        {
            let args = crate::order::sympy_args(e)
                .iter()
                .map(|arg| array2matrix(arg).and_then(req))
                .collect::<Result<Vec<_>>>()?;
            ctx.mul(args)?
        }
        _ if matches!(e.node(), crate::expr::Node::Pow(_))
            && super::utils::contains_array_operation(e)
            && get_rank(&a[0])? == 0
            && get_rank(&a[1])? == 0 =>
        {
            let base = req(array2matrix(&a[0])?)?;
            let exponent = req(array2matrix(&a[1])?)?;
            ctx.pow(&base, &exponent)?
        }
        _ if matches!(e.node(), crate::expr::Node::Add(_)) => {
            let args = crate::order::sympy_args(e)
                .iter()
                .map(|x| array2matrix(x).and_then(req))
                .collect::<Result<Vec<_>>>()?;
            a2m_add(&ctx, args)?
        }
        _ => e.clone(),
    }))
}

/// `expr.function.expr.match(w*d**p)` with `w` and `p` free of the
/// variable `d`: the coefficient and the power.
fn match_power(f: &Expr) -> Result<Option<(Expr, Expr)>> {
    let ctx = f.context();
    if !crate::lambda::is_lambda(f) {
        return Ok(None);
    }
    let vars = ctx.lambda_variables(f)?;
    let Some(d) = vars.first() else {
        return Ok(None);
    };
    let body = ctx.lambda_expr(f)?;
    let w = ctx.wild("w", &[], vec![d.clone()], vec![])?;
    let p = ctx.wild("p", &[], vec![d.clone()], vec![])?;
    let pattern = ctx.mul([w.clone(), ctx.pow(d, &p)?])?;
    let Some(m) = ctx.pattern_match(&body, &pattern, false)? else {
        return Ok(None);
    };
    let get = |k: &Expr| m.0.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
    match (get(&w), get(&p)) {
        (Some(w), Some(p)) => Ok(Some((w, p))),
        _ => Err(Error::Key("w".into())),
    }
}

/// `_array2matrix` of an `ArrayContraction`.
fn contraction_to_matrix(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let mut expr = contraction::flatten_contraction_of_diagonal(e)?;
    expr = recognize::identify_removable_identity_matrices(&expr)?;
    if !is(&expr, A::ArrayContraction) {
        return array2matrix(&expr);
    }
    expr = contraction::split_multiple_contractions(&expr)?;
    expr = recognize::identify_hadamard_products(&expr)?;
    if !is(&expr, A::ArrayContraction) {
        return array2matrix(&expr);
    }
    let sub = expr.args()[0].clone();
    let mut groups = super::groups(&expr)?;
    let single = |a: usize| groups.len() == 1 && groups[0] == [a];
    let two_singles = groups.len() == 2 && groups[0] == [0] && groups[1] == [1];
    let sub_shape = || -> Result<Vec<Expr>> { Ok(shape_of(&sub)?.unwrap_or_default()) };
    if super::shape::get_rank(&sub)? == 2 && (two_singles || single(0) || single(1)) {
        let shape = sub_shape()?;
        let s = req(array2matrix(&sub)?)?;
        if is_matrix_expr(&s) {
            let one = ctx.one();
            let mut result = s;
            if groups.contains(&vec![0]) {
                let left = mx::special::one(&ctx, &one, &shape[0], false)?;
                result = super::times(&left, &result)?;
            }
            if groups.contains(&vec![1]) {
                let right = mx::special::one(&ctx, &shape[1], &one, false)?;
                result = super::times(&result, &right)?;
            }
            return Ok(Some(result));
        }
    }
    if is(&sub, A::ArrayTensorProduct) {
        let conv = req(array2matrix(&sub)?)?;
        let mut newexpr = contraction::contraction(&ctx, &conv, groups.clone())?;
        groups = contraction_indices_of(&newexpr)?;
        if ucodegen_subranks(&newexpr)?.iter().any(|&r| r > 2) {
            let options: Vec<Vec<Expr>> = sub
                .args()
                .iter()
                .map(|x| {
                    if is(x, A::ArrayAdd) {
                        x.args().to_vec()
                    } else {
                        vec![x.clone()]
                    }
                })
                .collect();
            let mut addends = vec![];
            for combo in cartesian(&options) {
                addends.push(a2m_tensor_product(&ctx, combo)?);
            }
            let sum = add::array_add(&ctx, addends)?;
            newexpr = contraction::contraction(&ctx, &sum, groups.clone())?;
        }
        if is(&newexpr, A::ArrayAdd) {
            return array2matrix(&newexpr);
        }
        if !is(&newexpr, A::ArrayContraction) {
            return Err(Error::InvalidArgument("AssertionError".into()));
        }
        let args = newexpr.args()[0].args().to_vec();
        return recognize::support_function_tp1_recognize(&groups, args).map(Some);
    }
    if !is_codegen(&sub) {
        let ret = req(array2matrix(&sub)?)?;
        if is_matrix_expr(&ret) && groups.len() == 1 && groups[0] == [0, 1] {
            return a2m_trace(&ctx, &ret).map(Some);
        }
        return contraction::contraction(&ctx, &ret, groups).map(Some);
    }
    Ok(None)
}

/// `newexpr.contraction_indices`, failing as SymPy does when `newexpr`
/// is no longer a contraction.
fn contraction_indices_of(e: &Expr) -> Result<Vec<Vec<usize>>> {
    if !is(e, A::ArrayContraction) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'contraction_indices'",
            crate::order::class_name(e)
        )));
    }
    super::groups(e)
}

/// `itertools.product(*options)`.
fn cartesian(options: &[Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut out: Vec<Vec<Expr>> = vec![vec![]];
    for opts in options {
        let mut next = vec![];
        for prefix in &out {
            for o in opts {
                let mut v = prefix.clone();
                v.push(o.clone());
                next.push(v);
            }
        }
        out = next;
    }
    out
}

/// `_array2matrix` of a `PermuteDims`.
fn permute_to_matrix(e: &Expr) -> Result<Option<Expr>> {
    let ctx = e.context();
    let inner = &e.args()[0];
    let p = perm::af_of(&e.args()[1])?;
    if p == [1, 0] {
        let m = req(array2matrix(inner)?)?;
        return a2m_transpose(&m).map(Some);
    }
    if is(inner, A::ArrayTensorProduct) {
        let ranks = ucodegen_subranks(inner)?;
        let inv = invert(&p);
        let total: usize = ranks.iter().sum();
        let newrange: Vec<usize> = (0..total).map(|i| inv[i]).collect();
        let mut scalars = vec![];
        let mut newargs = vec![];
        let mut newperm: Vec<usize> = vec![];
        let mut counter = 0;
        for (r, arg) in ranks.iter().zip(inner.args()) {
            let pos = &newrange[counter..counter + r];
            counter += r;
            let mut sorted = pos.to_vec();
            sorted.sort_unstable();
            if pos.is_empty() {
                scalars.push(req(array2matrix(arg)?)?);
            } else if pos == sorted.as_slice() {
                newargs.push(req(array2matrix(arg)?)?);
                newperm.extend(pos);
            } else if pos.len() == 2 {
                newargs.push(a2m_transpose(&req(array2matrix(arg)?)?)?);
                newperm.extend(pos.iter().rev());
            } else {
                return Err(Error::NotImplemented(String::new()));
            }
        }
        scalars.extend(newargs);
        let tp = a2m_tensor_product(&ctx, scalars)?;
        return permute::permute_dims(&ctx, &tp, &invert(&newperm)).map(Some);
    }
    if is(inner, A::ArrayContraction) {
        let lines = req(array2matrix(inner)?)?;
        if !is(&lines, A::ArrayTensorProduct) {
            return permute::permute_dims(&ctx, &lines, &p).map(Some);
        }
        let mut scalars = vec![];
        let mut matrices = vec![];
        for arg in lines.args() {
            match get_rank(arg)? {
                0 => scalars.push(arg.clone()),
                2 => matrices.push(arg),
                _ => return permute::permute_dims(&ctx, &lines, &p).map(Some),
            }
        }
        let n = matrices.len();
        let q = perm::mul(&perm::identity(2 * n), &p);
        let mut out = scalars;
        for i in 0..n {
            let (p1, p2) = (q[2 * i], q[2 * i + 1]);
            if p1 / 2 != p2 / 2 {
                return permute::permute_dims(&ctx, &lines, &q).map(Some);
            }
            let m = matrices[p1 / 2];
            out.push(if p1 > p2 {
                a2m_transpose(m)?
            } else {
                m.clone()
            });
        }
        return a2m_tensor_product(&ctx, out).map(Some);
    }
    Ok(Some(e.clone()))
}

/// `_a2m_mul(*args)`.
pub fn a2m_mul(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    if !args.iter().any(is_codegen) {
        let m = mx::matmul::new(ctx, args, true)?;
        return mx::doit::doit(&m, true);
    }
    let n = args.len();
    let tp = product::tensor_product(ctx, args)?;
    contraction::contraction(ctx, &tp, (1..n).map(|i| vec![2 * i - 1, 2 * i]).collect())
}

/// `_a2m_tensor_product(*args)`: the scalars multiplied into the first
/// array.
pub fn a2m_tensor_product(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    let mut scalars = vec![];
    let mut arrays = vec![];
    for a in args {
        let a = if is(&a, A::ArrayElementwiseApplyFunc) && get_rank(&a)? == 0 {
            req(array2matrix(&a)?)?
        } else {
            a
        };
        if is_matrix_expr(&a)
            || super::is_array_expr(&a)
            || is_codegen(&a)
            || super::shape::is_explicit_array(&a)
        {
            arrays.push(a);
        } else {
            scalars.push(a);
        }
    }
    let scalar = ctx.mul(scalars)?;
    if arrays.is_empty() {
        return Ok(scalar);
    }
    if !scalar.is_one() {
        if is_codegen(&arrays[0])
            || super::is_array_expr(&arrays[0])
            || super::shape::is_explicit_array(&arrays[0])
            || crate::assume::ask(&scalar, crate::assume::Fact::Commutative) == Some(false)
        {
            arrays.insert(0, scalar);
        } else {
            arrays[0] = super::times(&arrays[0], &scalar)?;
        }
    }
    if arrays.len() == 1 {
        return Ok(arrays.remove(0));
    }
    product::tensor_product(ctx, arrays)
}

/// Restore a matrix coefficient after tensor-product canonicalization.
pub(super) fn absorb_scalars(e: &Expr) -> Result<Expr> {
    if is(e, A::ArrayTensorProduct) {
        let (coefficient, arrays) = super::coefficients::term(e)?;
        if arrays.len() == 1
            && is_matrix_expr(&arrays[0])
            && crate::assume::ask(&coefficient, crate::assume::Fact::Commutative) != Some(false)
        {
            return mx::ops::mul(&coefficient, &arrays[0]);
        }
    }
    Ok(e.clone())
}

/// `_a2m_add(*args)`.
pub fn a2m_add(ctx: &Context, args: Vec<Expr>) -> Result<Expr> {
    if !args.iter().any(is_codegen) {
        if !args.iter().any(is_matrix_expr) {
            return ctx.add(args);
        }
        let m = mx::matadd::new(ctx, args, true)?;
        return mx::doit::doit(&m, true);
    }
    add::array_add(ctx, args)
}

/// `_a2m_trace(arg)`.
pub fn a2m_trace(ctx: &Context, arg: &Expr) -> Result<Expr> {
    if is_codegen(arg) {
        return contraction::contraction(ctx, arg, vec![vec![0, 1]]);
    }
    mx::trace::new(ctx, arg)
}

/// `_a2m_transpose(arg)`.
pub fn a2m_transpose(arg: &Expr) -> Result<Expr> {
    let ctx = arg.context();
    if is_codegen(arg) {
        return permute::permute_dims(&ctx, arg, &[1, 0]);
    }
    let t = mx::transpose::transpose(&ctx, arg);
    mx::doit::doit(&t, true)
}

/// `Transpose(x)`, unevaluated.
pub(crate) fn transpose_node(x: &Expr) -> Expr {
    mx::transpose::transpose(&x.context(), x)
}

/// `isinstance(e, Identity)`.
pub(crate) fn is_identity_class(e: &Expr) -> bool {
    mx::is(e, M::Identity)
}
