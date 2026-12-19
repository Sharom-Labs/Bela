//! The deprecated components data of tensors (SymPy's "valued tensors":
//! the `.data` properties and `_TensorDataLazyEvaluator`).
//!
//! Arrays are attached to index types (their metric) and to tensor heads,
//! fully contravariant, in a table shared by the whole session, as SymPy's
//! `_tensor_data_substitution_dict` is; the data of a tensor expression
//! is computed when asked for, raising and lowering indices with the
//! metrics and contracting the dummies. Results keep the classes SymPy's
//! array operations give them ([`Kind`]).
//!
//! - this module: the table, `__getitem__`/`_get`, `__setitem__` and the
//!   `data` properties, deleters, `__pow__` and `get_matrix`;
//! - [`ops`]: the array operations.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod ops;

use std::cell::RefCell;

use super::arrays::Arr;
use super::expr::{self as te, get_indices};
use super::{
    T, class, component, head_index_types, head_symmetry, index_type, is, is_head, is_tens_expr,
    is_tensor, is_up, value_error,
};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

/// The class of an array value.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// `MutableDenseNDimArray`.
    Mutable,
    /// `ImmutableDenseNDimArray`.
    Immutable,
    /// A (mutable) `Matrix`.
    Matrix,
}

/// Components data: a scalar or an array of some class.
#[derive(Clone, Debug)]
pub enum Data {
    Scalar(Expr),
    Array(Kind, Arr),
}

#[derive(Default)]
struct Store {
    /// `_substitutions_dict`: heads and index types.
    subs: Vec<(Expr, Data)>,
    /// `_substitutions_dict_tensmul`: the metrics by index positions.
    tensmul: Vec<(Expr, Vec<bool>, Data)>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

/// Whether the data store is empty (see `bela_core::tens::at_default`).
pub(crate) fn at_default() -> bool {
    STORE.with(|s| {
        let s = s.borrow();
        s.subs.is_empty() && s.tensmul.is_empty()
    })
}

fn lookup(key: &Expr) -> Option<Data> {
    STORE.with(|s| {
        s.borrow()
            .subs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, d)| d.clone())
    })
}

fn insert(key: Expr, d: Data) {
    // A thread whose state leaves its default must have registered it.
    crate::install();
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        match s.subs.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = d,
            None => s.subs.push((key, d)),
        }
    })
}

/// `key in _tensor_data_substitution_dict`.
pub fn contains(key: &Expr) -> bool {
    lookup(key).is_some()
}

/// `del _tensor_data_substitution_dict[key]` when present.
fn remove(key: &Expr) {
    STORE.with(|s| s.borrow_mut().subs.retain(|(k, _)| k != key))
}

fn metric_lookup(head: &Expr, sig: &[bool]) -> Option<Data> {
    STORE.with(|s| {
        s.borrow()
            .tensmul
            .iter()
            .find(|(h, g, _)| h == head && g == sig)
            .map(|(_, _, d)| d.clone())
    })
}

fn metric_insert(head: &Expr, sig: Vec<bool>, d: Data) {
    // A thread whose state leaves its default must have registered it.
    crate::install();
    STORE.with(|s| {
        let mut s = s.borrow_mut();
        match s
            .tensmul
            .iter_mut()
            .find(|(h, g, _)| h == head && *g == sig)
        {
            Some(slot) => slot.2 = d,
            None => s.tensmul.push((head.clone(), sig, d)),
        }
    })
}

fn metric_remove(head: &Expr, sig: &[bool]) {
    STORE.with(|s| {
        s.borrow_mut()
            .tensmul
            .retain(|(h, g, _)| !(h == head && g == sig))
    })
}

fn none_attr(attr: &str) -> Error {
    Error::Attribute(format!("'NoneType' object has no attribute '{attr}'"))
}

const MIXING: &str =
    "Mixing tensors with associated components data with tensors without components data";

// -- reading ------------------------------------------------------------------

/// `_tensor_data_substitution_dict[key]`: a rank-zero array (or a vector
/// of one) is given as its element.
pub fn get(key: &Expr) -> Result<Option<Data>> {
    Ok(eval(key)?.map(ops::unwrap_scalar))
}

/// `_TensorDataLazyEvaluator._get(key)`.
fn eval(key: &Expr) -> Result<Option<Data>> {
    if let Some(d) = lookup(key) {
        return Ok(Some(d));
    }
    let ctx = key.context();
    match class(key) {
        Some(T::TensorHead | T::WildTensorHead) => Ok(None),
        Some(T::Tensor | T::WildTensor) => {
            let sig: Vec<bool> = get_indices(key)?.iter().map(is_up).collect();
            if let Some(d) = metric_lookup(component(key), &sig) {
                return Ok(Some(d));
            }
            let d = data_from_tensor(key)?
                .ok_or_else(|| value_error("Index not valid with an empty array"))?;
            Ok(Some(data_contract_dum(&ctx, &[d], &te::dum(key)?)?))
        }
        Some(T::TensMul) => {
            let args = key.args();
            if args.len() == 1 && te::components(&args[0])?.len() == 1 {
                let sig: Vec<bool> = get_indices(&args[0])?.iter().map(is_up).collect();
                if let Some(d) = metric_lookup(&te::components(&args[0])?[0], &sig) {
                    return Ok(Some(d));
                }
            }
            let mut data = vec![];
            let mut coeff = vec![];
            for a in args {
                if is_tensor(a) {
                    data.push(data_from_tensor(a)?);
                } else if is_tens_expr(a) {
                    data.push(data_of(a)?);
                } else {
                    coeff.push(a.clone());
                }
            }
            if data.iter().all(Option::is_none) {
                return Ok(None);
            }
            let Some(data) = data.into_iter().collect::<Option<Vec<_>>>() else {
                return Err(value_error(MIXING));
            };
            let result = data_contract_dum(&ctx, &data, &te::dum(key)?)?;
            let coeff = if coeff.is_empty() {
                ctx.one()
            } else {
                ctx.mul(coeff)?
            };
            Ok(Some(ops::scale(&ctx, &coeff, &result, true)?))
        }
        Some(T::TensAdd) => {
            let mut data = vec![];
            let mut frees = vec![];
            for a in key.args() {
                if is_tens_expr(a) {
                    data.push(data_of(a)?);
                    frees.push(te::free(a)?.into_iter().map(|(i, _)| i).collect());
                } else {
                    data.push(Some(Data::Scalar(a.clone())));
                    frees.push(vec![]);
                }
            }
            if data.iter().all(Option::is_none) {
                return Ok(None);
            }
            let Some(data) = data.into_iter().collect::<Option<Vec<_>>>() else {
                return Err(value_error(MIXING));
            };
            let key_free = te::free_args(key)?;
            let mut sum: Option<Data> = None;
            for (d, free) in data.into_iter().zip(frees) {
                let free: Vec<Expr> = free;
                let d = if free.len() < 2 {
                    d
                } else {
                    let axes = key_free
                        .iter()
                        .map(|f| {
                            free.iter()
                                .position(|x| x == f)
                                .ok_or_else(|| Error::Key(crate::display::to_str(f)))
                        })
                        .collect::<Result<Vec<_>>>()?;
                    ops::permutedims(&d, &axes)?
                };
                sum = Some(match sum {
                    None => d,
                    Some(s) => ops::add(&ctx, &s, &d)?,
                });
            }
            Ok(sum)
        }
        _ => Ok(None),
    }
}

/// `data_contract_dum(ndarray_list, dum, ext_rank)`.
fn data_contract_dum(ctx: &Context, list: &[Data], dum: &[(usize, usize)]) -> Result<Data> {
    let arrays: Vec<Data> = list.iter().map(ops::mutable).collect();
    let prod = ops::tensorproduct(ctx, &arrays)?;
    let groups: Vec<Vec<usize>> = dum.iter().map(|&(a, b)| vec![a, b]).collect();
    ops::tensorcontraction(ctx, &prod, &groups)
}

/// `data_from_tensor(tensor)`: the head's data with the indices lowered
/// as the tensor's are.
fn data_from_tensor(t: &Expr) -> Result<Option<Data>> {
    let Some(d) = get(component(t))? else {
        return Ok(None);
    };
    Ok(Some(correct_signature(
        &t.context(),
        d,
        &get_indices(t)?,
        false,
    )?))
}

/// `_correct_signature_from_indices(data, indices, free, dum, inverse)`.
fn correct_signature(
    ctx: &Context,
    mut data: Data,
    indices: &[Expr],
    inverse: bool,
) -> Result<Data> {
    for (i, idx) in indices.iter().enumerate() {
        if is_up(idx) {
            continue;
        }
        let metric = get(index_type(idx))?;
        let metric = if inverse {
            ops::inverse_matrix(ctx, &metric.ok_or_else(|| none_attr("tomatrix"))?)?
        } else {
            metric.ok_or_else(|| none_attr("rank"))?
        };
        data = flip_index_by_metric(ctx, &data, &metric, i)?;
    }
    Ok(data)
}

/// `_flip_index_by_metric(data, metric, pos)`.
fn flip_index_by_metric(ctx: &Context, data: &Data, metric: &Data, pos: usize) -> Result<Data> {
    let mdim = metric.rank()?;
    let ddim = data.rank()?;
    if pos == 0 {
        let p = ops::tensorproduct(ctx, &[metric.clone(), data.clone()])?;
        ops::tensorcontraction(ctx, &p, &[vec![1, mdim + pos]])
    } else {
        let p = ops::tensorproduct(ctx, &[data.clone(), metric.clone()])?;
        ops::tensorcontraction(ctx, &p, &[vec![pos, ddim]])
    }
}

/// The `data` property of any of the classes.
pub fn data_of(e: &Expr) -> Result<Option<Data>> {
    match class(e) {
        Some(T::TensMul | T::TensAdd) => get(&super::canon::expand(e)?),
        _ => get(e),
    }
}

// -- writing ------------------------------------------------------------------

/// `_check_permutations_on_data(tens, data)`: the data must have the
/// symmetry of the slots.
fn check_permutations(ctx: &Context, key: &Expr, data: &Data) -> Result<()> {
    let (rank, sym) = match class(key) {
        Some(T::TensorHead | T::WildTensorHead) => {
            (super::head::head_rank(key), head_symmetry(key).clone())
        }
        Some(T::Tensor | T::WildTensor) => (
            te::rank(key)?,
            head_symmetry(&te::components(key)?[0]).clone(),
        ),
        Some(T::TensorIndexType) => {
            let m = super::index::metric(key)?.ok_or_else(|| none_attr("rank"))?;
            (super::head::head_rank(&m), head_symmetry(&m).clone())
        }
        _ => {
            return Err(Error::UnboundLocal(
                "cannot access local variable 'generators' where it is not associated with a value"
                    .into(),
            ));
        }
    };
    for g in super::symmetry::generators(&sym)? {
        let sign = if g.get(rank) == Some(&rank) { 1 } else { -1 };
        let axes: Vec<usize> = g[..rank.min(g.len())].to_vec();
        let mut swapped = data.clone();
        let mut last = data.clone();
        for _ in 0..order(&g).saturating_sub(1) {
            swapped = ops::permutedims(&swapped, &axes)?;
            let diff = ops::sub_scaled(ctx, &last.arr(), sign, &swapped.arr())?;
            if ops::any_nonzero(&diff) {
                return Err(value_error("Component data symmetry structure error"));
            }
            last = swapped.clone();
        }
    }
    Ok(())
}

/// The order of a permutation in array form.
fn order(g: &[usize]) -> usize {
    fn gcd(a: usize, b: usize) -> usize {
        if b == 0 { a } else { gcd(b, a % b) }
    }
    let mut seen = vec![false; g.len()];
    let mut l = 1;
    for i in 0..g.len() {
        if seen[i] {
            continue;
        }
        let mut n = 0;
        let mut j = i;
        while !seen[j] {
            seen[j] = true;
            j = g[j];
            n += 1;
        }
        l = l / gcd(l, n) * n;
    }
    l
}

/// `_tensor_data_substitution_dict[key] = data` (the data parsed to a
/// `MutableDenseNDimArray`).
pub fn set(key: &Expr, data: Arr) -> Result<()> {
    let ctx = key.context();
    let data = Data::Array(Kind::Mutable, data);
    check_permutations(&ctx, key, &data)?;
    let (key, data) = if is_head(key) || is(key, T::TensorIndexType) {
        (key.clone(), data)
    } else {
        if is(key, T::TensAdd) {
            return Err(value_error("cannot assign data to TensAdd"));
        }
        let comps = te::components(key)?;
        if comps.len() != 1 {
            return Err(value_error(
                "cannot assign data to TensMul with multiple components",
            ));
        }
        let d = correct_signature(&ctx, data, &get_indices(key)?, true)?;
        (comps[0].clone(), d)
    };
    if is_head(&key) {
        let shape = data.arr().shape;
        for (n, t) in shape.iter().zip(head_index_types(&key)) {
            if get(&t)?.is_none() {
                return Err(value_error(format!(
                    "index type {} has no components data associated (needed to raise/lower index)",
                    super::name(&t)
                )));
            }
            let d = super::dim(&t);
            if !d.is_number() {
                continue;
            }
            if *d != ctx.int(*n as i64) {
                return Err(value_error("wrong dimension of ndarray"));
            }
        }
    }
    insert(key, data);
    Ok(())
}

/// The `data` setter of `TensorIndexType`: a metric (a vector for a
/// diagonal one), with the Kronecker delta's data.
pub fn set_index_type(t: &Expr, mut data: Arr) -> Result<()> {
    let ctx = t.context();
    let dim = super::dim(t).clone();
    if data.shape.len() > 2 {
        return Err(value_error(
            "data have to be of rank 1 (diagonal metric) or 2.",
        ));
    }
    if data.shape.len() == 1 {
        let n = data.shape[0];
        if dim.is_number() && dim != ctx.int(n as i64) {
            return Err(value_error("Dimension mismatch"));
        }
        let mut diag = vec![ctx.zero(); n * n];
        for (i, v) in data.data.iter().enumerate() {
            diag[i * n + i] = v.clone();
        }
        data = Arr {
            shape: vec![n, n],
            data: diag,
        };
    }
    if data.shape.len() != 2 {
        return Err(Error::Unpack {
            expected: 2,
            got: data.shape.len(),
        });
    }
    let (d1, d2) = (data.shape[0], data.shape[1]);
    if d1 != d2 {
        return Err(value_error("Non-square matrix tensor."));
    }
    if dim.is_number() && dim != ctx.int(d1 as i64) {
        return Err(value_error("Dimension mismatch"));
    }
    let data = Data::Array(Kind::Mutable, data);
    insert(t.clone(), data.clone());
    if let Some(m) = super::index::metric(t)? {
        add_metric_data(&ctx, &m, &data)?;
    }
    let delta = super::index::delta(t)?;
    let i1 = super::new_index(&ctx, "i1", t, true);
    let i2 = super::new_index(&ctx, "i2", t, true);
    let kd = super::head::call(&delta, vec![i1, super::neg(&i2)])?;
    let mut eye = vec![ctx.zero(); d1 * d1];
    for i in 0..d1 {
        eye[i * d1 + i] = ctx.one();
    }
    set(
        &kd,
        Arr {
            shape: vec![d1, d1],
            data: eye,
        },
    )
}

/// `add_metric_data(metric, data)`: the metric with each index position.
fn add_metric_data(ctx: &Context, metric: &Expr, data: &Data) -> Result<()> {
    metric_insert(metric, vec![true, true], data.clone());
    let invt = ops::inverse_transpose_matrix(ctx, data)?;
    metric_insert(metric, vec![false, false], invt.clone());
    let m = ops::to_matrix(data)?;
    let i = ops::to_matrix(&invt)?;
    metric_insert(
        metric,
        vec![true, false],
        ops::from_matrix(ctx.matrix_mul(&m, &i), Kind::Matrix),
    );
    metric_insert(
        metric,
        vec![false, true],
        ops::from_matrix(ctx.matrix_mul(&i, &m), Kind::Matrix),
    );
    Ok(())
}

/// The `data` setter of a class.
pub fn set_data(e: &Expr, data: Arr) -> Result<()> {
    match class(e) {
        Some(T::TensorIndexType) => set_index_type(e, data),
        Some(T::TensMul) => Err(value_error(
            "Not possible to set component data to a tensor expression",
        )),
        _ => set(e, data),
    }
}

/// The `data` deleter of a class.
pub fn delete_data(e: &Expr) -> Result<()> {
    match class(e) {
        Some(T::TensorIndexType) => {
            remove(e);
            if let Some(m) = super::index::metric(e)? {
                remove(&m);
            }
            Ok(())
        }
        Some(T::TensMul) => Err(value_error(
            "Not possible to delete component data to a tensor expression",
        )),
        Some(T::Tensor | T::WildTensor) => {
            remove(e);
            Err(Error::Attribute(format!(
                "'{}' object has no attribute 'metric'",
                crate::order::class_name(e)
            )))
        }
        _ => {
            remove(e);
            Ok(())
        }
    }
}

/// `_components_data_full_destroy()` of an index type or a head.
pub fn full_destroy(e: &Expr) -> Result<()> {
    if is(e, T::TensorIndexType) {
        remove(e);
        if let Some(m) = super::index::metric(e)? {
            for sig in [[true, true], [true, false], [false, true], [false, false]] {
                metric_remove(&m, &sig);
            }
        }
        remove(&super::index::delta(e)?);
    } else if super::name(e) != "KD" {
        remove(e);
    }
    Ok(())
}

// -- derived values -----------------------------------------------------------

fn pow_half(ctx: &Context, m: Data, other: &Expr) -> Result<Expr> {
    let exp = ctx.mul([other.clone(), ctx.rational(1, 2)?])?;
    match m {
        Data::Scalar(s) => ctx.pow(&s, &exp),
        Data::Array(k, _) => Err(Error::Type(format!(
            "unsupported operand type(s) for ** or pow(): '{}' and '{}'",
            match k {
                Kind::Mutable => "MutableDenseNDimArray",
                Kind::Immutable => "ImmutableDenseNDimArray",
                Kind::Matrix => "MutableDenseMatrix",
            },
            crate::order::class_name(&exp)
        ))),
    }
}

/// `TensorHead.__pow__(other)`: the square norm of the data with the
/// metrics, to the power `other/2`.
pub fn head_pow(h: &Expr, other: &Expr) -> Result<Expr> {
    let ctx = h.context();
    let Some(mut m) = get(h)? else {
        return Err(value_error("No power on abstract tensors."));
    };
    let metrics = head_index_types(h)
        .iter()
        .map(get)
        .collect::<Result<Vec<_>>>()?;
    let r = m.rank()?;
    for metric in metrics {
        let metric = metric
            .ok_or_else(|| Error::Type("unsupported operand type(s) for *: 'NoneType'".into()))?;
        let p = ops::tensorproduct(&ctx, &[m.clone(), metric, m.clone()])?;
        m = ops::tensorcontraction(&ctx, &p, &[vec![0, r], vec![r + 1, r + 2]])?;
    }
    pow_half(&ctx, m, other)
}

/// `TensExpr.__pow__(other)`.
pub fn expr_pow(e: &Expr, other: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let Some(mut m) = data_of(e)? else {
        return Err(value_error("No power without ndarray data."));
    };
    let free = te::free(e)?;
    let r = m.rank()?;
    for (i, _) in free {
        let metric = get(index_type(&i))?
            .ok_or_else(|| Error::Type("unsupported operand type(s) for *: 'NoneType'".into()))?;
        let p = ops::tensorproduct(&ctx, &[m.clone(), metric, m.clone()])?;
        m = ops::tensorcontraction(&ctx, &p, &[vec![0, r], vec![r + 1, r + 2]])?;
    }
    pow_half(&ctx, m, other)
}

/// `TensExpr.get_matrix()`: the data of a rank one or two expression as
/// a (mutable) matrix.
pub fn get_matrix(e: &Expr) -> Result<Data> {
    let rank = te::rank(e)?;
    if !(1..=2).contains(&rank) {
        return Err(Error::NotImplemented(
            "missing multidimensional reduction to matrix.".into(),
        ));
    }
    let d = data_of(e)?.ok_or_else(|| none_attr("shape"))?;
    let a = d.arr();
    let rows = *a
        .shape
        .first()
        .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
    let cols = if rank == 2 {
        *a.shape
            .get(1)
            .ok_or_else(|| Error::Index("tuple index out of range".into()))?
    } else {
        1
    };
    if a.data.len() < rows * cols {
        return Err(Error::Index("index out of range".into()));
    }
    Ok(Data::Array(
        Kind::Matrix,
        Arr {
            shape: vec![rows, cols],
            data: a.data[..rows * cols].to_vec(),
        },
    ))
}
