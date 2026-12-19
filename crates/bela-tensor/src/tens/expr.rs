//! What all tensor expressions (`TensExpr`) share: their indices and
//! index structure, coefficients, `doit`, index replacement and the
//! arithmetic operators.
#[allow(unused_imports)]
use crate::prelude::*;

use super::structure::IndexStructure;
use super::{T, class, is_tens_expr, value_error};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// `get_indices(t)`: the indices, `()` for a scalar.
pub fn get_indices(e: &Expr) -> Result<Vec<Expr>> {
    Ok(match class(e) {
        Some(T::Tensor | T::WildTensor) => super::tensor_indices(e).to_vec(),
        Some(T::TensMul) => {
            let mut v = vec![];
            for a in e.args() {
                v.extend(get_indices(a)?);
            }
            v
        }
        Some(T::TensAdd) => {
            let mut v: Vec<Expr> = vec![];
            for a in e.args() {
                for i in get_indices(a)? {
                    if !v.contains(&i) {
                        v.push(i);
                    }
                }
            }
            v
        }
        Some(T::TensorElement) => super::element::free_indices(e)?,
        Some(T::PartialDerivative) => super::partial::contracted(e)?.indices,
        _ => vec![],
    })
}

/// `t._index_structure` (`get_index_structure(t)`): of a scalar, empty.
pub fn index_structure(e: &Expr) -> Result<IndexStructure> {
    match class(e) {
        Some(T::Tensor | T::WildTensor) => IndexStructure::from_indices(super::tensor_indices(e)),
        Some(T::TensMul) => {
            let (indices, free, dum) = super::mul::free_dum(e.args())?;
            let index_types = indices
                .iter()
                .map(|i| super::index_type(i).clone())
                .collect();
            Ok(IndexStructure::new(free, dum, index_types, indices))
        }
        Some(T::TensorElement) => {
            let f = super::element::free_indices(e)?;
            let types = f.iter().map(|i| super::index_type(i).clone()).collect();
            let free = f.iter().cloned().enumerate().map(|(i, x)| (x, i)).collect();
            Ok(IndexStructure::new(free, vec![], types, f))
        }
        Some(T::PartialDerivative) => {
            let c = super::partial::contracted(e)?;
            let types = c
                .indices
                .iter()
                .map(|i| super::index_type(i).clone())
                .collect();
            Ok(IndexStructure::new(c.free, c.dum, types, c.indices))
        }
        Some(T::TensAdd) => Err(Error::Attribute(
            "'TensAdd' object has no attribute '_index_structure'".into(),
        )),
        _ => Ok(IndexStructure::new(vec![], vec![], vec![], vec![])),
    }
}

/// `t.free`: `(index, position)` of the free indices.
pub fn free(e: &Expr) -> Result<Vec<(Expr, usize)>> {
    Ok(index_structure(e)?.free)
}

/// `t.dum`.
pub fn dum(e: &Expr) -> Result<Vec<(usize, usize)>> {
    Ok(index_structure(e)?.dum)
}

/// `t.ext_rank`.
pub fn ext_rank(e: &Expr) -> Result<usize> {
    Ok(index_structure(e)?.ext_rank())
}

/// `get_free_indices(t)`: by position, `()` for a scalar.
pub fn get_free_indices(e: &Expr) -> Result<Vec<Expr>> {
    match class(e) {
        Some(T::TensAdd) => match e.args().first() {
            Some(a) if is_tens_expr(a) => get_free_indices(a),
            _ => Ok(vec![]),
        },
        Some(T::TensorElement) => super::element::free_indices(e),
        Some(c) if c.is_expr() => Ok(index_structure(e)?.get_free_indices()),
        _ => Ok(vec![]),
    }
}

/// `get_dummy_indices(t)`.
pub fn get_dummy_indices(e: &Expr) -> Result<Vec<Expr>> {
    let free = get_free_indices(e)?;
    Ok(get_indices(e)?
        .into_iter()
        .filter(|i| !free.contains(i))
        .collect())
}

/// `t.coeff`.
pub fn coeff(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    match class(e) {
        Some(T::TensMul) => {
            let factors: Vec<Expr> = e
                .args()
                .iter()
                .filter(|a| !is_tens_expr(a))
                .cloned()
                .collect();
            ctx.mul(factors)
        }
        Some(c) if c.is_expr() => Ok(ctx.one()),
        _ => Ok(e.clone()),
    }
}

/// `t.nocoeff`.
pub fn nocoeff(e: &Expr) -> Result<Expr> {
    match class(e) {
        Some(T::TensMul) => {
            let ctx = e.context();
            let c = coeff(e)?;
            if bela_matrices::is_matrix(&c) {
                // `1/self.coeff`: `MatrixExpr.__rtruediv__` (a gamma_trace
                // whose simplified line keeps a matrix factor).
                return Err(crate::Error::NotImplemented(String::new()));
            }
            let mut args = e.args().to_vec();
            args.push(ctx.div(&ctx.one(), &c)?);
            let m = super::mul::new(&ctx, args)?;
            super::mul::doit(&m, false)
        }
        _ => Ok(e.clone()),
    }
}

/// `t.components`: the heads of the tensors.
pub fn components(e: &Expr) -> Result<Vec<Expr>> {
    match class(e) {
        Some(T::Tensor | T::WildTensor) => Ok(vec![super::component(e).clone()]),
        Some(T::TensMul) => {
            let mut v = vec![];
            for a in e.args() {
                if !is_tens_expr(a) || super::is(a, T::TensAdd) {
                    continue;
                }
                v.extend(components(a)?);
            }
            Ok(v)
        }
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'components'",
            crate::order::class_name(e)
        ))),
    }
}

/// `t.rank`: the number of free indices.
pub fn rank(e: &Expr) -> Result<usize> {
    match class(e) {
        Some(T::TensAdd) => match e.args().first() {
            Some(a) if is_tens_expr(a) => rank(a),
            _ => Ok(0),
        },
        _ => Ok(get_free_indices(e)?.len()),
    }
}

/// `t.xreplace(repl)` of the indices.
pub(crate) fn xreplace(e: &Expr, repl: &[(Expr, Expr)]) -> Result<Expr> {
    let mut map = crate::hash::ExprMap::default();
    for (a, b) in repl {
        map.insert(a.clone(), b.clone());
    }
    Ok(crate::subs::xreplace(std::slice::from_ref(e), &map)?.remove(0))
}

/// `t._replace_indices(repl)`.
pub fn replace_indices(e: &Expr, repl: &[(Expr, Expr)]) -> Result<Expr> {
    if repl.is_empty() {
        return Ok(e.clone());
    }
    let ctx = e.context();
    match class(e) {
        Some(T::Tensor | T::WildTensor | T::TensorElement) => xreplace(e, repl),
        Some(T::TensMul | T::TensAdd) => {
            let args = e
                .args()
                .iter()
                .map(|a| {
                    if is_tens_expr(a) {
                        replace_indices(a, repl)
                    } else {
                        Ok(a.clone())
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            if super::is(e, T::TensMul) {
                super::mul::new(&ctx, args)
            } else {
                super::add::new(&ctx, args)
            }
        }
        Some(T::PartialDerivative) => super::partial::replace_indices(e, repl),
        _ => Ok(e.clone()),
    }
}

/// `t.doit(deep=...)`.
pub fn doit(e: &Expr, deep: bool) -> Result<Expr> {
    match class(e) {
        Some(T::Tensor | T::WildTensor) => {
            let (args, _, _, _) = super::mul::contract_indices(vec![e.clone()], true)?;
            Ok(args.into_iter().next().unwrap())
        }
        Some(T::TensMul) => super::mul::doit(e, deep),
        Some(T::TensAdd) => super::add::doit(e, deep),
        Some(T::PartialDerivative) => super::partial::doit(e),
        _ => e.context().doit(e),
    }
}

/// `e.doit(deep=deep)` of a scalar or tensor expression (a scalar's
/// shallow `doit` is itself).
pub fn doit_with(e: &Expr, deep: bool) -> Result<Expr> {
    if is_tens_expr(e) {
        return doit(e, deep);
    }
    if deep {
        return e.context().doit(e);
    }
    Ok(e.clone())
}

/// A scalar or tensor expression `doit()` (deep).
pub fn doit_any(e: &Expr) -> Result<Expr> {
    if is_tens_expr(e) {
        return doit(e, true);
    }
    e.context().doit(e)
}

// -- the arithmetic of `TensExpr` -------------------------------------------------

/// `-t`.
pub fn neg(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if !is_tens_expr(e) {
        return ctx.neg(e);
    }
    let m = if super::is(e, T::TensMul) {
        super::mul::new(&ctx, vec![ctx.int(-1), e.clone()])?
    } else {
        super::mul::new(&ctx, vec![e.clone(), ctx.int(-1)])?
    };
    super::mul::doit(&m, false)
}

/// `a + b` with a tensor among them.
pub fn add(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let s = super::add::new(&ctx, vec![a.clone(), b.clone()])?;
    super::add::doit_any(&s, false)
}

/// `a - b` with a tensor among them.
pub fn sub(a: &Expr, b: &Expr) -> Result<Expr> {
    add(a, &neg(b)?)
}

/// `a * b` with a tensor among them.
pub fn mul(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let m = super::mul::new(&ctx, vec![a.clone(), b.clone()])?;
    super::mul::doit_any(&m, false)
}

/// `t / x`.
pub fn div(t: &Expr, x: &Expr) -> Result<Expr> {
    if is_tens_expr(x) {
        return Err(value_error("cannot divide by a tensor"));
    }
    let ctx = t.context();
    let m = super::mul::new(&ctx, vec![t.clone(), ctx.div(&ctx.one(), x)?])?;
    super::mul::doit_any(&m, false)
}

/// A product of scalars and tensors as Python's `reduce(operator.mul, ...)`
/// would make it.
pub fn times(ctx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if is_tens_expr(a) || is_tens_expr(b) {
        return mul(a, b);
    }
    ctx.mul([a.clone(), b.clone()])
}

/// `t.free_args`: the free indices sorted (`TensorIndex.__lt__`); a sum's
/// are its first term's.
pub fn free_args(e: &Expr) -> Result<Vec<Expr>> {
    match class(e) {
        Some(T::TensAdd) => {
            let a = &e.args()[0];
            if is_tens_expr(a) {
                free_args(a)
            } else {
                Ok(vec![])
            }
        }
        _ => {
            let mut v: Vec<Expr> = free(e)?.into_iter().map(|(i, _)| i).collect();
            v.sort_by(super::cmp_index);
            Ok(v)
        }
    }
}

/// Which indices `iterate_indices` gives.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Which {
    All,
    Free,
    Dummy,
}

/// `t._iterate_indices` (and `_iterate_free_indices`,
/// `_iterate_dummy_indices`): each index with its path of argument
/// positions, through tuples and tensor expressions.
pub fn iterate_indices(e: &Expr, which: Which) -> Result<Vec<(Expr, Vec<usize>)>> {
    let keep = match which {
        Which::All => None,
        _ => Some(index_set(e, which)?),
    };
    fn walk(
        x: &Expr,
        path: &mut Vec<usize>,
        keep: &Option<Vec<Expr>>,
        out: &mut Vec<(Expr, Vec<usize>)>,
    ) {
        if super::is_index(x) {
            if keep.as_ref().is_none_or(|k| k.contains(x)) {
                out.push((x.clone(), path.clone()));
            }
        } else if is_tens_expr(x)
            || matches!(
                x.node(),
                crate::expr::Node::Compound(crate::expr::Compound::Tuple, _)
            )
        {
            for (p, a) in x.args().iter().enumerate() {
                path.push(p);
                walk(a, path, keep, out);
                path.pop();
            }
        }
    }
    let mut out = vec![];
    walk(e, &mut vec![], &keep, &mut out);
    Ok(out)
}

/// `_get_free_indices_set()` and `_get_dummy_indices_set()`: of a tensor
/// or product its own, of other expressions the union of their tensor
/// arguments'.
fn index_set(e: &Expr, which: Which) -> Result<Vec<Expr>> {
    match class(e) {
        Some(T::Tensor | T::WildTensor | T::TensMul) => Ok(match which {
            Which::Dummy => {
                let s = index_structure(e)?;
                let pos: Vec<usize> = s.dum.iter().flat_map(|&(a, b)| [a, b]).collect();
                s.indices
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| pos.contains(k))
                    .map(|(_, i)| i.clone())
                    .collect()
            }
            _ => free(e)?.into_iter().map(|(i, _)| i).collect(),
        }),
        _ => {
            let mut out: Vec<Expr> = vec![];
            for a in e.args().iter().filter(|a| is_tens_expr(a)) {
                for i in index_set(a, which)? {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                }
            }
            Ok(out)
        }
    }
}

/// `t(*indices)` (deprecated): the free indices replaced in order.
pub fn call(e: &Expr, indices: &[Expr]) -> Result<Expr> {
    let ctx = e.context();
    let fa = free_args(e)?;
    let types =
        |v: &[Expr]| -> Vec<Expr> { v.iter().map(|i| super::index_type(i).clone()).collect() };
    if !indices.iter().all(super::is_index) || types(indices) != types(&fa) {
        return Err(value_error("incompatible types"));
    }
    if indices == fa.as_slice() {
        return Ok(e.clone());
    }
    let tuples: Vec<(Expr, Expr)> = fa.into_iter().zip(indices.iter().cloned()).collect();
    if class(e) == Some(T::TensAdd) {
        let a = e
            .args()
            .iter()
            .map(|x| {
                let s = super::canon::substitute_indices(x, &tuples)?;
                ctx.rebuild(s.node(), s.args().to_vec())
            })
            .collect::<Result<Vec<_>>>()?;
        return super::add::doit(&super::add::new(&ctx, a)?, false);
    }
    let t = super::canon::substitute_indices(e, &tuples)?;
    let mut seen: Vec<Expr> = vec![];
    for i in indices {
        let k = if super::is_up(i) {
            i.clone()
        } else {
            super::neg(i)
        };
        if !seen.contains(&k) {
            seen.push(k);
        }
    }
    if seen.len() != indices.len() {
        return ctx.rebuild(t.node(), t.args().to_vec());
    }
    Ok(t)
}
