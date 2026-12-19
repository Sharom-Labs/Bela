//! Native explicit-array expressions for clients without host class registration.
//! Arrays are immutable value snapshots; sparse payloads are native `Dict`s.
use super::{Array, Storage, offset, size};
use crate::matrix_node as immutable;
use crate::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Error, Expr, Node, Result};
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use std::collections::BTreeMap;
use std::sync::OnceLock;
use bela_matrices::expressions as mx;

pub use crate::containers::{dict, dict_ordered_pairs, is_dict, is_native_dict};

fn value(message: impl Into<String>) -> Error {
    Error::InvalidArgument(message.into())
}

pub fn integer(e: &Expr) -> Result<usize> {
    match e.as_number() {
        Some(crate::number::Number::Integer(n)) => n
            .to_big()
            .to_usize()
            .ok_or_else(|| value("negative or oversized array dimension")),
        _ => Err(Error::Type("Shape should contain integers only.".into())),
    }
}

pub fn shape(e: &Expr) -> Result<Vec<usize>> {
    match e.node() {
        Node::Compound(Compound::Tuple, a) => a.iter().map(integer).collect(),
        _ => Ok(vec![integer(e)?]),
    }
}

pub fn is_array(e: &Expr) -> bool {
    crate::indexed::is_explicit_array(e)
}

/// Only engine-owned packed arrays, not host array subclass expressions.
pub fn is_native(e: &Expr) -> bool {
    matches!(e.node(), Node::Opaque(c, _) if c.def().as_any().is::<NativeArray>())
}

/// `base[indices]` of an explicit array with concrete integer indices
/// (`crate::indexed::ArrayElement`, registered by `install`); `Ok(None)`
/// when an index is not a concrete integer.
pub fn array_element(base: &Expr, indices: &[Expr]) -> Result<Option<Expr>> {
    let array = read(base)?;
    if indices.len() != array.shape.len() {
        return Ok(None);
    }
    use num_traits::Signed;
    let mut offset = 0usize;
    for (i, &n) in indices.iter().zip(&array.shape) {
        let Some(mut i) = i
            .as_number()
            .and_then(|n| n.as_integer())
            .map(|i| i.to_big())
        else {
            return Ok(None);
        };
        let dimension = num_bigint::BigInt::from(n);
        if i.is_negative() {
            i += &dimension;
        }
        if i.is_negative() || i >= dimension {
            return Err(Error::InvalidArgument("Index out of border".into()));
        }
        offset = offset * n + i.to_usize().expect("bounded by native dimension");
    }
    Ok(Some(match array.storage {
        Storage::Dense(data) => data[offset].clone(),
        Storage::Sparse(data) => data
            .get(&offset)
            .cloned()
            .unwrap_or_else(|| base.context().zero()),
    }))
}

pub fn entries(a: &Array) -> Vec<(usize, Expr)> {
    match &a.storage {
        Storage::Dense(v) => v.iter().cloned().enumerate().collect(),
        Storage::Sparse(v) => v.iter().map(|(i, e)| (*i, e.clone())).collect(),
    }
}

pub fn dense(c: &Context, a: &Array) -> Result<Vec<Expr>> {
    match &a.storage {
        Storage::Dense(v) => Ok(v.clone()),
        Storage::Sparse(v) => Ok((0..size(&a.shape).map_err(value)?)
            .map(|i| v.get(&i).cloned().unwrap_or_else(|| c.zero()))
            .collect()),
    }
}

pub fn read(e: &Expr) -> Result<Array> {
    if !is_array(e) {
        return Err(Error::Type("expected an explicit array".into()));
    }
    let s = shape(&e.args()[1])?;
    let storage = if is_dict(&e.args()[0]) {
        let mut v = BTreeMap::new();
        let n = size(&s).map_err(value)?;
        for pair in e.args()[0].args() {
            if pair.args().len() != 2 {
                return Err(value("invalid sparse array entry"));
            }
            let i = integer(&pair.args()[0])?;
            if i >= n {
                return Err(value("index out of range"));
            }
            v.insert(i, pair.args()[1].clone());
        }
        Storage::Sparse(v)
    } else {
        let v = e.args()[0].args().to_vec();
        if v.len() != size(&s).map_err(value)? {
            return Err(value("Wrong number of elements for the given shape"));
        }
        Storage::Dense(v)
    };
    Ok(Array { shape: s, storage })
}

/// Flatten a nested expression tuple, existing array, or explicit matrix.
pub fn scan(e: &Expr) -> Result<Array> {
    if is_array(e) {
        return read(e);
    }
    if mx::is_explicit(e) {
        let m = immutable::to_matrix(e)?;
        return Ok(Array {
            shape: vec![m.rows, m.cols],
            storage: Storage::Dense(m.data),
        });
    }
    if let Node::Compound(Compound::Tuple, args) = e.node() {
        let mut data = Vec::new();
        let mut subshape = None;
        for e in args.iter() {
            let a = scan(e)?;
            if subshape.as_ref().is_some_and(|s| s != &a.shape) {
                return Err(value("could not determine shape unambiguously"));
            }
            subshape = Some(a.shape.clone());
            data.extend(dense(&e.context(), &a)?);
        }
        let mut shape = vec![args.len()];
        shape.extend(subshape.unwrap_or_default());
        return Ok(Array {
            shape,
            storage: Storage::Dense(data),
        });
    }
    Ok(Array {
        shape: vec![],
        storage: Storage::Dense(vec![e.clone()]),
    })
}

/// Resolve a bounded flat or full-coordinate dictionary key without allocating
/// dense storage. Shared by symbolic and typed sparse dictionary constructors.
pub fn dictionary_index(key: &Expr, shape: &[usize]) -> Result<usize> {
    let i = if matches!(key.node(), Node::Compound(Compound::Tuple, _)) {
        let index = self::shape(key)?;
        if index.len() != shape.len() || index.iter().zip(shape).any(|(i, n)| i >= n) {
            return Err(value("index out of range"));
        }
        offset(&index, shape)
    } else {
        integer(key)?
    };
    if i >= size(shape).map_err(value)? {
        return Err(value("index out of range"));
    }
    Ok(i)
}

/// Create an array from nested data or a native Dict of flat/coordinate keys.
pub fn construct(c: &Context, data: &Expr, sh: Option<&Expr>, sparse: bool) -> Result<Expr> {
    let mut a = if is_dict(data) {
        let s = shape(sh.ok_or_else(|| value("shape required"))?)?;
        size(&s).map_err(value)?;
        let mut v = BTreeMap::new();
        for pair in data.args() {
            if pair.args().len() != 2 {
                return Err(value("invalid dictionary entry"));
            }
            let (key, e) = (&pair.args()[0], &pair.args()[1]);
            let i = dictionary_index(key, &s)?;
            if !e.is_zero() {
                v.insert(i, e.clone());
            }
        }
        Array {
            shape: s,
            storage: Storage::Sparse(v),
        }
    } else {
        let mut a = scan(data)?;
        if let Some(sh) = sh {
            let s = shape(sh)?;
            if size(&s).map_err(value)? != size(&a.shape).map_err(value)? {
                return Err(value("Wrong number of elements for the given shape"));
            }
            a.shape = s;
        }
        a
    };
    a.storage = if sparse {
        Storage::Sparse(
            entries(&a)
                .into_iter()
                .filter(|(_, e)| !e.is_zero())
                .collect(),
        )
    } else {
        Storage::Dense(dense(c, &a)?)
    };
    pack(c, a)
}

pub fn pack(c: &Context, a: Array) -> Result<Expr> {
    pack_impl(c, a, false)
}
/// Preserve explicitly stored sparse zero entries (as produced by division).
pub fn pack_stored(c: &Context, a: Array) -> Result<Expr> {
    pack_impl(c, a, true)
}
fn pack_impl(c: &Context, a: Array, keep_zeros: bool) -> Result<Expr> {
    let n = size(&a.shape).map_err(value)?;
    match &a.storage {
        Storage::Dense(v) if v.len() != n => {
            return Err(value("Wrong number of elements for the given shape"));
        }
        Storage::Sparse(v) if v.keys().any(|i| *i >= n) => return Err(value("index out of range")),
        _ => {}
    }
    let sh = c.tuple(
        &a.shape
            .iter()
            .map(|n| c.integer(BigInt::from(*n)))
            .collect::<Vec<_>>(),
    )?;
    let (sparse, data) = match a.storage {
        Storage::Dense(v) => (false, c.tuple(&v)?),
        Storage::Sparse(v) => (
            true,
            dict(
                c,
                v.into_iter()
                    .filter(|(_, e)| keep_zeros || !e.is_zero())
                    .map(|(i, e)| (c.integer(BigInt::from(i)), e))
                    .collect(),
            )?,
        ),
    };
    c.opaque(array_class(sparse), &[data, sh])
}

struct NativeArray;
impl OpaqueDef for NativeArray {
    fn derivative(&self, e: &Expr, variable: &Expr) -> Option<Expr> {
        let c = e.context();
        let derived = read(e)
            .and_then(|a| {
                let b = Array {
                    shape: vec![],
                    storage: Storage::Dense(vec![variable.clone()]),
                };
                super::ops::derive(&c, &a, &b, false)
            })
            .and_then(|a| pack(&c, a));
        match derived {
            Ok(e) => Some(e),
            Err(error) => {
                crate::build::defer_error(error);
                None
            }
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn str(&self, e: &Expr) -> Option<String> {
        let a = read(e).ok()?;
        if a.shape.contains(&0) {
            let Node::Opaque(class, _) = e.node() else {
                return None;
            };
            return Some(format!(
                "{}([], {})",
                class.name(),
                crate::display::to_str(&e.args()[1])
            ));
        }
        let data = dense(&e.context(), &a).ok()?;
        fn nested(data: &[Expr], shape: &[usize], start: &mut usize) -> String {
            if shape.is_empty() {
                let s = crate::display::to_str(&data[*start]);
                *start += 1;
                return s;
            }
            format!(
                "[{}]",
                (0..shape[0])
                    .map(|_| nested(data, &shape[1..], start))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Some(nested(&data, &a.shape, &mut 0))
    }
}
fn class(name: &str, def: Box<dyn OpaqueDef>) -> OpaqueClass {
    OpaqueClass::new(
        ClassSpec {
            name: name.into(),
            class_key: (5, 0),
            kind: OpaqueKind::Basic,
            precedence: None,
            given: vec![],
            fact_hooks: 0,
            hooks: hooks::STR | hooks::DERIVATIVE | hooks::NOT_SCALAR | hooks::DIFF_WRT,
        },
        def,
    )
    .expect("native arrays have no assumptions")
}
fn array_class(sparse: bool) -> &'static OpaqueClass {
    static DENSE: OnceLock<OpaqueClass> = OnceLock::new();
    static SPARSE: OnceLock<OpaqueClass> = OnceLock::new();
    crate::install();
    if sparse {
        SPARSE.get_or_init(|| class("ImmutableSparseNDimArray", Box::new(NativeArray)))
    } else {
        DENSE.get_or_init(|| class("ImmutableDenseNDimArray", Box::new(NativeArray)))
    }
}
