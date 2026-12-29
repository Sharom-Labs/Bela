//! Array creation policy. Storage/result boxing belongs to the adapters;
//! scanning and constructor validation are common Python/C operations.
use super::slim_te1_protocol::*;
use crate::arrays::ArrayValue;
use crate::context::readers::value_error;
use crate::object::{attr, slot};
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::{Error, Expr, Node};
use bela_native_matrix_support as matrix_owner;
use bela_tensor::array::{
    self as ar, Array, Storage, creation,
    snapshot::{Class, Snapshot},
};
use num_traits::ToPrimitive;
use std::sync::Arc;

pub static STORAGE: Op = Op::function(
    "_slim_te1_array_storage",
    "sympy_bela._runtime._slim_te1_array_storage",
    &[
        pos("obj", Ty::Any),
        opt("sh", Ty::Any, Lit::None),
        opt("sparse", Ty::Truthy, Lit::Bool(false)),
        opt("immutable", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {STORAGE}
pub fn shape(c: &Ctx<'_>, v: &Value) -> Result<Vec<usize>> {
    let index = |v: &Value| -> Result<i64> {
        c.host.index_integer(v)?.to_i64().ok_or_else(|| {
            Error::Overflow("Python int too large to convert to C ssize_t".into()).into()
        })
    };
    let values = if let Ok(n) = index(v) {
        vec![n]
    } else {
        list(c, v)?.iter().map(index).collect::<Result<Vec<_>>>()?
    };
    values
        .into_iter()
        .map(|n| usize::try_from(n).map_err(|_| value_error("negative shape")))
        .collect()
}
pub fn read(c: &Ctx<'_>, v: &Value) -> Result<Array> {
    if owned_array(&v) {
        let source = crate::ops::arrays::array_of(c, v)?;
        if source.snapshot.valueless {
            return Err(value_error("Index not valid with an empty array"));
        }
        return source.materialize(c);
    }
    let stored = attr::get(c, v, "_array_storage")?;
    let source = crate::ops::arrays::array_of(c, &stored)?;
    if source.snapshot.valueless {
        return Err(value_error("Index not valid with an empty array"));
    }
    // Keep read_structure -> raw cells -> optional fresh snapshot ordering.
    let raw = attr::get(c, v, "_array_storage")?;
    let raw = crate::ops::arrays::array_of(c, &raw)?;
    if raw.raw.is_empty() {
        return Ok(source.snapshot.array.clone());
    }
    crate::ops::arrays::array_of(c, v)?.materialize(c)
}
pub fn scan(c: &Ctx<'_>, v: &Value) -> Result<(Vec<Expr>, Vec<usize>)> {
    let native = c.host.native_expression(v)?;
    if let Some(e) = &native
        && matches!(e.node(), Node::Number(_))
    {
        return Ok((vec![e.clone()], vec![]));
    }
    if c.host.exact_integer(v)?.is_some() {
        return Ok((vec![c.convert(v)?], vec![]));
    }
    if let Some(m) = matrix_owner::get(v) {
        return Ok((m.0.data.clone(), vec![m.0.rows, m.0.cols]));
    }
    if attr::has(c, v, "_array_storage")? || owned_array(&v) {
        let a = read(c, v)?;
        return Ok((creation::dense(c.core, &a)?, a.shape));
    }
    if instance(c, v, "sympy.matrices.matrixbase", "MatrixBase")? {
        return Ok((
            list(c, v)?
                .iter()
                .map(|v| c.sympify_expr(v))
                .collect::<Result<_>>()?,
            shape(c, &attr::get(c, v, "shape")?)?,
        ));
    }
    // An indexable object without `__iter__` is a row too, not one element.
    if c.string_value(v).is_none()
        && (instance(c, v, "collections.abc", "Iterable")?
            || native.is_none() && matches!(v, Value::Foreign(_)) && c.host.is_sequence(v)?)
    {
        let it = c.host.iterator(v)?;
        let mut flat = vec![];
        let mut sub = None;
        let mut len = 0;
        while let Some(v) = c.host.next_object(&it)? {
            let (f, s) = scan(c, &v)?;
            if sub.as_ref().is_some_and(|p| p != &s) {
                return Err(value_error("could not determine shape unambiguously"));
            }
            sub = Some(s);
            flat.extend(f);
            len += 1;
        }
        let mut shape = vec![len];
        shape.extend(sub.unwrap_or_default());
        return Ok((flat, shape));
    }
    let cell = if let Some(e) = native {
        e
    } else if let Some(f) = c.host.function_reference(v)? {
        bela_core::raw::function_class(c.core, &f)
    } else {
        c.sympify_expr(v)?
    };
    Ok((vec![cell], vec![]))
}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    create(
        c,
        a.value(0),
        a.value(1),
        c.host.truthy(&a.value(2))?,
        c.host.truthy(&a.value(3))?,
    )
}
pub fn create(c: &Ctx<'_>, obj: Value, sh: Value, sparse: bool, immutable: bool) -> Result<Value> {
    let class = match (sparse, immutable) {
        (false, false) => Class::MutableDense,
        (false, true) => Class::ImmutableDense,
        (true, false) => Class::MutableSparse,
        (true, true) => Class::ImmutableSparse,
    };
    if immutable && none(c, &obj) && none(c, &sh) {
        return Err(value_error("arrays without shape need one scalar value"));
    }
    if none(c, &obj) && none(c, &sh) {
        return Ok(bela_native_tensor_support::value(Arc::new(ArrayValue {
            live: Default::default(),
            snapshot: Snapshot::checked(
                Array {
                    shape: vec![],
                    storage: if sparse {
                        Storage::Sparse(Default::default())
                    } else {
                        Storage::Dense(vec![])
                    },
                },
                vec![],
                class,
                true,
            )?,
            source: None,
            raw: Default::default(),
        })));
    }
    let mut order = vec![];
    let array = if attr::has(c, &obj, "_array_storage")? || owned_array(&obj) {
        if let Some(a) = bela_native_tensor_support::ARRAY.get(&obj) {
            order = crate::arrays::mutable::record(a).order;
        } else if owned_array(&obj) {
            order = crate::ops::arrays::array_of(c, &obj)?
                .snapshot
                .order
                .clone();
        } else {
            let stored = attr::get(c, &obj, "_array_storage")?;
            order = crate::ops::arrays::array_of(c, &stored)?
                .snapshot
                .order
                .clone();
        }
        let a = read(c, &obj)?;
        if !none(c, &sh) {
            creation::reshape_input(a, shape(c, &sh)?)?
        } else {
            a
        }
    } else if matches!(obj, Value::Dict(_))
        || instance(c, &obj, "builtins", "dict")?
        || instance(c, &obj, "sympy.core", "Dict")?
    {
        if none(c, &sh) {
            return Err(value_error("shape required"));
        }
        let shape = shape(c, &sh)?;
        let size = shape
            .iter()
            .try_fold(1u128, |n, s| n.checked_mul(*s as u128))
            .ok_or_else(|| value_error("array size overflow"))?;
        let mut values = std::collections::BTreeMap::new();
        let entries = match &obj {
            Value::Dict(v) => v.clone(),
            _ => list(c, &attr::call(c, &obj, "items", vec![])?)?
                .iter()
                .map(|v| {
                    Ok((
                        slot::get_item(c, v, &Value::int(0))?,
                        slot::get_item(c, v, &Value::int(1))?,
                    ))
                })
                .collect::<Result<Vec<_>>>()?,
        };
        for (k, v) in entries {
            let i = if let Ok(n) = c.host.index_integer(&k)
                && let Some(i) = n.to_big().to_usize()
            {
                i
            } else {
                let coords = self::shape(c, &k)?;
                if coords.len() != shape.len() || coords.iter().zip(&shape).any(|(i, n)| i >= n) {
                    return Err(value_error("index out of range"));
                }
                ar::offset(&coords, &shape)
            };
            if i as u128 >= size {
                return Err(value_error("index out of range"));
            }
            let e = c.sympify_expr(&v)?;
            if e != c.core.integer(0) {
                order.push(i);
                values.insert(i, e);
            }
        }
        Array {
            shape,
            storage: Storage::Sparse(values),
        }
    } else {
        let (values, inferred) = scan(c, &obj)?;
        let shape = if none(c, &sh) {
            inferred
        } else {
            shape(c, &sh)?
        };
        creation::inferred(values, shape, immutable)?
    };
    let array = creation::convert_storage(c.core, array, sparse)?;
    if order.is_empty() {
        order = match &array.storage {
            Storage::Sparse(v) => v.keys().copied().collect(),
            Storage::Dense(_) => vec![],
        };
    }
    let mut value = ArrayValue {
        live: Default::default(),
        snapshot: Snapshot {
            array,
            order,
            class,
            valueless: false,
        },
        source: None,
        raw: Default::default(),
    };
    if !sparse && !value.snapshot.order.is_empty() {
        let record = crate::arrays::mutable::record(&value);
        let _ = value.live.set(Arc::new(std::sync::Mutex::new(record)));
        value.snapshot.order.clear();
    }
    Ok(bela_native_tensor_support::value(Arc::new(value)))
}
