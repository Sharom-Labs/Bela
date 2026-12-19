//! `replace_with_arrays`: tensor expressions evaluated with arrays for the
//! tensors and metrics (`_extract_data` of each class), over a small dense
//! array kernel; the results are explicit `ImmutableDenseNDimArray`s.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_matrix::prelude::*;

use std::sync::OnceLock;

use super::expr::{get_free_indices, get_indices};
use super::{T, class, index_type, is, is_tens_expr, is_tensor, is_up, neg, value_error};
use crate::array::{coordinates, offset};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node};
use crate::opaque::OpaqueClass;

static ARRAY_CLASS: OnceLock<OpaqueClass> = OnceLock::new();

/// Register `ImmutableDenseNDimArray` (from the bindings).
pub fn set_array_class(c: OpaqueClass) {
    let _ = ARRAY_CLASS.set(c);
}

/// A value of the computation: a scalar, or a dense array.
#[derive(Clone, Debug)]
pub enum Val {
    Scalar(Expr),
    Array(Arr),
}

/// A dense array in row-major order.
#[derive(Clone, Debug)]
pub struct Arr {
    pub shape: Vec<usize>,
    pub data: Vec<Expr>,
}

fn size(shape: &[usize]) -> usize {
    shape.iter().product()
}

impl Arr {
    /// `Array(x)`: an explicit array or matrix, or a scalar (rank zero).
    pub fn of(e: &Expr) -> Result<Arr> {
        if let Node::Opaque(c, a) = e.node()
            && crate::array_expr::shape::is_explicit_array_class(c.name())
        {
            let shape = a[1]
                .args()
                .iter()
                .map(crate::array_expr::to_usize)
                .collect::<Result<Vec<_>>>()?;
            if c.name() == "ImmutableSparseNDimArray" {
                return Err(Error::NotImplemented(
                    "sparse arrays in tensor replacements".into(),
                ));
            }
            return Ok(Arr {
                shape,
                data: a[0].args().to_vec(),
            });
        }
        if bela_matrices::expressions::is_explicit(e) {
            let m = crate::matrix_node::to_matrix(e)?;
            return Ok(Arr {
                shape: vec![m.rows, m.cols],
                data: m.data.clone(),
            });
        }
        Ok(Arr {
            shape: vec![],
            data: vec![e.clone()],
        })
    }

    /// The explicit array node.
    pub fn node(&self, ctx: &Context) -> Result<Expr> {
        let c = ARRAY_CLASS.get().ok_or_else(|| {
            Error::NotImplemented("ImmutableDenseNDimArray is not registered".into())
        })?;
        let shape: Vec<Expr> = self.shape.iter().map(|&n| ctx.int(n as i64)).collect();
        ctx.opaque(c, &[ctx.tuple(&self.data)?, ctx.tuple(&shape)?])
    }
}

impl Val {
    pub fn of(e: &Expr) -> Result<Val> {
        Ok(Val::Array(Arr::of(e)?))
    }

    fn arr(&self) -> Arr {
        match self {
            Val::Array(a) => a.clone(),
            Val::Scalar(s) => Arr {
                shape: vec![],
                data: vec![s.clone()],
            },
        }
    }

    /// The value for Python.
    pub fn expr(&self, ctx: &Context) -> Result<Expr> {
        match self {
            Val::Scalar(s) => Ok(s.clone()),
            Val::Array(a) => a.node(ctx),
        }
    }

    /// `x.shape` (a scalar has none).
    fn shape(&self) -> Result<Vec<usize>> {
        match self {
            Val::Array(a) => Ok(a.shape.clone()),
            Val::Scalar(s) => Err(Error::Attribute(format!(
                "'{}' object has no attribute 'shape'",
                crate::order::class_name(s)
            ))),
        }
    }
}

/// `tensorproduct(a, b)`.
fn tensorproduct(ctx: &Context, a: &Val, b: &Val) -> Result<Val> {
    let (a, b) = (a.arr(), b.arr());
    let mut data = Vec::with_capacity(a.data.len() * b.data.len());
    for x in &a.data {
        for y in &b.data {
            data.push(ctx.mul([x.clone(), y.clone()])?);
        }
    }
    let mut shape = a.shape.clone();
    shape.extend(b.shape.iter());
    Ok(Val::Array(Arr { shape, data }))
}

/// `tensorcontraction(a, *groups)`: a scalar once no axes remain.
fn tensorcontraction(ctx: &Context, a: &Val, groups: &[Vec<usize>]) -> Result<Val> {
    let a = a.arr();
    let free = crate::array::groups(&a.shape, groups).map_err(value_error)?;
    let shape: Vec<usize> = free.iter().map(|&i| a.shape[i]).collect();
    let mut out = vec![ctx.zero(); size(&shape)];
    for (i, e) in a.data.iter().enumerate() {
        let c = coordinates(i, &a.shape);
        let Some(o) = crate::array::project(&c, &free, groups, false) else {
            continue;
        };
        let k = offset(&o, &shape);
        out[k] = ctx.add([out[k].clone(), e.clone()])?;
    }
    if shape.is_empty() {
        return Ok(Val::Scalar(out.remove(0)));
    }
    Ok(Val::Array(Arr { shape, data: out }))
}

/// `permutedims(a, perm)`.
fn permutedims(a: &Val, p: &[usize]) -> Result<Val> {
    let a = a.arr();
    if p.len() != a.shape.len() {
        return Err(value_error("wrong permutation size"));
    }
    let shape: Vec<usize> = p.iter().map(|&i| a.shape[i]).collect();
    let mut out = a.data.clone();
    for (i, e) in a.data.iter().enumerate() {
        let c = coordinates(i, &a.shape);
        let d: Vec<usize> = p.iter().map(|&k| c[k]).collect();
        out[offset(&d, &shape)] = e.clone();
    }
    Ok(Val::Array(Arr { shape, data: out }))
}

/// `x*y` of a scalar and a value.
fn scale(ctx: &Context, c: &Expr, v: &Val) -> Result<Val> {
    Ok(match v {
        Val::Scalar(s) => Val::Scalar(ctx.mul([c.clone(), s.clone()])?),
        Val::Array(a) => Val::Array(Arr {
            shape: a.shape.clone(),
            data: a
                .data
                .iter()
                .map(|x| ctx.mul([c.clone(), x.clone()]))
                .collect::<Result<_>>()?,
        }),
    })
}

/// `a + b` of arrays of the same shape.
fn add(ctx: &Context, a: &Arr, b: &Arr) -> Result<Arr> {
    if a.shape != b.shape {
        return Err(value_error("array shape mismatch"));
    }
    Ok(Arr {
        shape: a.shape.clone(),
        data: a
            .data
            .iter()
            .zip(&b.data)
            .map(|(x, y)| ctx.add([x.clone(), y.clone()]))
            .collect::<Result<_>>()?,
    })
}

/// `_TensorDataLazyEvaluator.inverse_matrix(ndarray)`.
fn inverse_matrix(ctx: &Context, a: &Val) -> Result<Val> {
    let a = a.arr();
    if a.shape.len() != 2 {
        return Err(value_error("Dimensions must be of size of 2"));
    }
    let m = crate::matrix_data::Matrix::new(a.shape[0], a.shape[1], a.data.clone());
    let inv = ctx.matrix_inv(&m)?;
    Ok(Val::Array(Arr {
        shape: vec![inv.rows, inv.cols],
        data: inv.data,
    }))
}

/// `_contract_and_permute_with_metric(metric, array, pos, dim)`.
fn contract_and_permute(
    ctx: &Context,
    metric: &Val,
    array: &Val,
    pos: usize,
    dim: usize,
) -> Result<Val> {
    let t = tensorproduct(ctx, metric, array)?;
    let c = tensorcontraction(ctx, &t, &[vec![1, 2 + pos]])?;
    let mut p: Vec<usize> = (0..dim).collect();
    // Contraction leaves the metric's free axis first. Move it back to
    // its original slot without permuting any of the other array axes.
    p[..=pos].rotate_left(1);
    permutedims(&c, &p)
}

/// `data_contract_dum(ndarray_list, dum, ext_rank)`.
fn data_contract_dum(ctx: &Context, arrays: &[Val], dum: &[(usize, usize)]) -> Result<Val> {
    let mut prod = Val::Array(Arr {
        shape: vec![],
        data: vec![ctx.one()],
    });
    for a in arrays {
        prod = tensorproduct(ctx, &prod, a)?;
    }
    if dum.is_empty() {
        return Ok(prod);
    }
    let groups: Vec<Vec<usize>> = dum.iter().map(|&(a, b)| vec![a, b]).collect();
    tensorcontraction(ctx, &prod, &groups)
}

/// A replacement table: tensors (and index types for the metrics) and
/// their arrays, in order.
pub type Repl = [(Expr, Val)];

fn lookup<'a>(repl: &'a Repl, k: &Expr) -> Option<&'a Val> {
    repl.iter().find(|(a, _)| a == k).map(|(_, v)| v)
}

/// `TensExpr._match_indices_with_other_tensor(array, free_ind1,
/// free_ind2, replacement_dict)`.
fn match_indices(
    ctx: &Context,
    mut array: Val,
    free1: &[Expr],
    free2: &mut [Expr],
    repl: &Repl,
) -> Result<Val> {
    let types1: Vec<Expr> = free1.iter().map(|i| index_type(i).clone()).collect();
    let mut up = vec![];
    let mut down = vec![];
    let mut remaining: Vec<Option<Expr>> = free2.iter().cloned().map(Some).collect();
    for (pos1, i1) in free1.iter().enumerate() {
        if let Some(p2) = remaining.iter().position(|x| x.as_ref() == Some(i1)) {
            remaining[p2] = None;
            continue;
        }
        let n1 = neg(i1);
        if let Some(p2) = remaining.iter().position(|x| x.as_ref() == Some(&n1)) {
            remaining[p2] = None;
            free2[p2] = i1.clone();
            if is_up(i1) {
                up.push(p2);
            } else {
                down.push(p2);
            }
        } else {
            let i2 = remaining
                .get(pos1)
                .cloned()
                .ok_or_else(|| Error::Index("list index out of range".into()))?
                .ok_or_else(|| {
                    value_error(format!(
                        "incompatible indices: {} and {}",
                        show(free1),
                        show(free2)
                    ))
                })?;
            remaining[pos1] = None;
            free2[pos1] = i1.clone();
            if is_up(i1) != is_up(&i2) {
                if is_up(i1) {
                    up.push(pos1);
                } else {
                    down.push(pos1);
                }
            }
        }
    }
    let common = free1.iter().filter(|x| free2.contains(x)).count();
    let mut uniq: Vec<&Expr> = vec![];
    for x in free1 {
        if free2.contains(x) && !uniq.contains(&x) {
            uniq.push(x);
        }
    }
    let _ = common;
    let mut set1: Vec<&Expr> = vec![];
    for x in free1 {
        if !set1.contains(&x) {
            set1.push(x);
        }
    }
    if uniq.len() < free1.len() {
        return Err(value_error(format!(
            "incompatible indices: {} and {}",
            show(free1),
            show(free2)
        )));
    }
    for pos in up {
        let m = types1
            .get(pos)
            .and_then(|t| lookup(repl, t))
            .ok_or_else(|| value_error("No metric provided to lower index"))?;
        let inv = inverse_matrix(ctx, m)?;
        array = contract_and_permute(ctx, &inv, &array, pos, free1.len())?;
    }
    for pos in down {
        let m = types1
            .get(pos)
            .and_then(|t| lookup(repl, t))
            .ok_or_else(|| value_error("No metric provided to lower index"))?;
        array = contract_and_permute(ctx, m, &array, pos, free1.len())?;
    }
    if !free1.is_empty() {
        let p = free1
            .iter()
            .map(|i| {
                free2
                    .iter()
                    .position(|x| x == i)
                    .ok_or_else(|| value_error("index is not in list"))
            })
            .collect::<Result<Vec<_>>>()?;
        array = permutedims(&array, &p)?;
    }
    if let Val::Array(a) = &array
        && a.shape.is_empty()
    {
        array = Val::Scalar(a.data[0].clone());
    }
    Ok(array)
}

fn show(v: &[Expr]) -> String {
    let items: Vec<String> = v.iter().map(super::mul::index_str).collect();
    format!("[{}]", items.join(", "))
}

/// `expr._extract_data(replacement_dict)`: the free indices and the
/// value.
pub fn extract_data(e: &Expr, repl: &Repl) -> Result<(Vec<Expr>, Val)> {
    let ctx = e.context();
    match class(e) {
        Some(T::Tensor | T::WildTensor) => tensor_data(e, repl),
        Some(T::TensMul) => {
            let mut idx = vec![];
            let mut arrays = vec![];
            for a in e.args().iter().filter(|a| is_tens_expr(a)) {
                let (i, v) = extract_data(a, repl)?;
                idx.push(i);
                arrays.push(v);
            }
            let mut coeff = ctx.one();
            for a in e.args().iter().filter(|a| !is_tens_expr(a)) {
                coeff = ctx.mul([coeff, a.clone()])?;
            }
            let (_, mut free, _, dummy) = super::mul::indices_to_free_dum(&idx)?;
            let dum: Vec<(usize, usize)> = dummy.iter().map(|d| (d.pos_up, d.pos_down)).collect();
            free.sort_by_key(|x| x.1);
            let fi = free.into_iter().map(|x| x.0).collect();
            let v = data_contract_dum(&ctx, &arrays, &dum)?;
            Ok((fi, scale(&ctx, &coeff, &v)?))
        }
        Some(T::TensAdd) => {
            let mut idx = vec![];
            let mut arrays = vec![];
            for a in e.args() {
                if is_tens_expr(a) {
                    let (i, v) = extract_data(a, repl)?;
                    idx.push(i);
                    arrays.push(v.arr());
                } else {
                    idx.push(vec![]);
                    arrays.push(Arr::of(a)?);
                }
            }
            let reference = idx[0].clone();
            let mut last_shape = arrays.last().map(|a| a.shape.clone()).unwrap_or_default();
            for i in 1..idx.len() {
                last_shape = arrays[i].shape.clone();
                let p = reference
                    .iter()
                    .map(|r| {
                        idx[i]
                            .iter()
                            .position(|x| x == r)
                            .ok_or_else(|| value_error("index is not in list"))
                    })
                    .collect::<Result<Vec<_>>>()?;
                arrays[i] = permutedims(&Val::Array(arrays[i].clone()), &p)?.arr();
            }
            let mut acc = Arr {
                shape: last_shape.clone(),
                data: vec![ctx.zero(); size(&last_shape)],
            };
            for a in &arrays {
                acc = add(&ctx, &acc, a)?;
            }
            Ok((reference, Val::Array(acc)))
        }
        Some(T::TensorElement) => super::element::extract_data(e, repl),
        Some(T::PartialDerivative) => super::partial::extract_data(e, repl),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute '_extract_data'",
            crate::order::class_name(e)
        ))),
    }
}

/// `Tensor._extract_data(replacement_dict)`.
fn tensor_data(t: &Expr, repl: &Repl) -> Result<(Vec<Expr>, Val)> {
    let ctx = t.context();
    let Some((other, array)) = repl
        .iter()
        .find(|(k, _)| is_tensor(k) && super::component(k) == super::component(t))
        .cloned()
    else {
        return Err(value_error(format!("{t} not found in replacement dict")));
    };
    let mut array = array;
    let dum1 = super::expr::dum(t)?;
    let dum2 = super::expr::dum(&other)?;
    let mut dum1 = dum1;
    if !dum2.is_empty() {
        for pair in &dum2 {
            if !dum1.contains(pair) {
                return Err(Error::NotImplemented(format!(
                    "{other} with contractions is not implemented"
                )));
            }
        }
        dum1.retain(|p| !dum2.contains(p));
    }
    let mut other = other;
    if !dum1.is_empty() {
        let i1 = get_indices(t)?;
        let i2 = get_indices(&other)?;
        let mut r: Vec<(Expr, Expr)> = vec![];
        for &(p1, p2) in &dum1 {
            r.push((i2[p2].clone(), neg(&i2[p1])));
            for pos in [p1, p2] {
                if is_up(&i1[pos]) != is_up(&i2[pos]) {
                    let m = lookup(repl, index_type(&i1[pos]))
                        .ok_or_else(|| Error::Key(super::name(index_type(&i1[pos]))))?;
                    let m = if is_up(&i1[pos]) {
                        inverse_matrix(&ctx, m)?
                    } else {
                        m.clone()
                    };
                    array = contract_and_permute(&ctx, &m, &array, pos, i2.len())?;
                }
            }
        }
        other = super::expr::doit(&super::expr::xreplace(&other, &r)?, true)?;
        array = data_contract_dum(&ctx, &[array], &dum1)?;
    }
    let free1 = get_free_indices(t)?;
    let mut free2 = get_free_indices(&other)?;
    let v = match_indices(&ctx, array, &free1, &mut free2, repl)?;
    Ok((free2, v))
}

/// `expr.replace_with_arrays(replacement_dict, indices)`.
pub fn replace_with_arrays(e: &Expr, repl: &[(Expr, Expr)], indices: Vec<Expr>) -> Result<Expr> {
    let ctx = e.context();
    let free = get_free_indices(e)?;
    let mut remap: Vec<(Expr, Expr)> = vec![];
    for k in &free {
        let key = if is_up(k) {
            k.args()[0].clone()
        } else {
            ctx.neg(&k.args()[0])?
        };
        remap.push((key, k.clone()));
    }
    let find = |x: &Expr| {
        remap
            .iter()
            .rev()
            .find(|(a, _)| a == x)
            .map(|(_, b)| b.clone())
    };
    let mut indices = indices;
    for index in indices.iter_mut() {
        if matches!(index.node(), Node::Symbol(_) | Node::Mul(_)) {
            *index = match find(index) {
                Some(k) => k,
                None => {
                    let n = ctx.neg(index)?;
                    neg(&find(&n).ok_or_else(|| Error::Key(n.to_string()))?)
                }
            };
        }
    }
    let mut table: Vec<(Expr, Val)> = vec![];
    for (k, v) in repl {
        table.push((k.clone(), Val::of(v)?));
    }
    for (tensor, array) in &table {
        let expected: Vec<Expr> = if is(tensor, T::TensorIndexType) {
            vec![super::dim(tensor).clone(); 2]
        } else if is_tensor(tensor) {
            super::head_index_types(super::component(tensor))
                .iter()
                .map(|t| super::dim(t).clone())
                .collect()
        } else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'index_types'",
                crate::order::class_name(tensor)
            )));
        };
        let shape = array.shape()?;
        let ok = expected.len() == shape.len()
            && expected
                .iter()
                .zip(&shape)
                .all(|(d1, d2)| !crate::assume::is_number(d1) || *d1 == ctx.int(*d2 as i64));
        if !ok {
            let exp: Vec<String> = expected.iter().map(crate::display::to_str).collect();
            let sh: Vec<String> = shape.iter().map(|n| n.to_string()).collect();
            let comma = if sh.len() == 1 { "," } else { "" };
            return Err(value_error(format!(
                "shapes for tensor {} expected to be [{}], replacement array shape is ({}{comma})",
                crate::display::to_str(tensor),
                exp.join(", "),
                sh.join(", ")
            )));
        }
    }
    let (mut ret, array) = extract_data(e, &table)?;
    let v = match_indices(&ctx, array, &indices, &mut ret, &table)?;
    v.expr(&ctx)
}

/// `expr._extract_data(replacement_dict)`: the free indices and the
/// value (an explicit array, or a scalar).
pub fn extract(e: &Expr, repl: &[(Expr, Expr)]) -> Result<(Vec<Expr>, Expr)> {
    let table = repl
        .iter()
        .map(|(k, v)| Ok((k.clone(), Val::of(v)?)))
        .collect::<Result<Vec<_>>>()?;
    let (indices, v) = extract_data(e, &table)?;
    Ok((indices, v.expr(&e.context())?))
}

/// The dense data of a value (rank zero for a scalar).
pub(crate) fn val_arr(v: &Val) -> Arr {
    v.arr()
}

/// Rebuild a value from dense data.
pub(crate) fn val_from(a: Arr) -> Val {
    Val::Array(a)
}

/// `permutedims` for the other modules.
pub(crate) fn val_permutedims(v: &Val, p: &[usize]) -> Result<Val> {
    permutedims(v, p)
}

/// `tensorcontraction` for the other modules.
pub(crate) fn val_contract(ctx: &Context, v: &Val, groups: &[Vec<usize>]) -> Result<Val> {
    tensorcontraction(ctx, v, groups)
}

/// `tensorproduct` for the other modules.
pub(crate) fn val_tensorproduct(ctx: &Context, a: &Val, b: &Val) -> Result<Val> {
    tensorproduct(ctx, a, b)
}
