//! Nonzero matrix iterators retain their backing representation and hooks.
use crate::object::{attr, generator, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::matrix_data::MatrixStorage;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static ITER_ITEMS: Op = Op::method(
    "MatrixBase.iter_items",
    "sympy.matrices.matrixbase.MatrixBase.iter_items",
    "MatrixBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    iter_items,
)
.borrow_objects();
pub static BASE_ITEMS: Op = Op::method(
    "MatrixBase._eval_iter_items",
    "sympy.matrices.matrixbase.MatrixBase._eval_iter_items",
    "MatrixBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    base_items,
)
.borrow_objects();
pub static REP_ITEMS: Op = Op::method(
    "RepMatrix._eval_iter_items",
    "sympy.matrices.repmatrix.RepMatrix._eval_iter_items",
    "RepMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    rep_items,
)
.borrow_objects();
crate::register_ops! { ITER_ITEMS, BASE_ITEMS, REP_ITEMS, CAPTURE_LAYOUT, }

fn canonical(c: &Ctx<'_>, value: &Value) -> bool {
    !c.host.exports_containers()
        && (matrix_owner::get(&(value)).is_some()
            || matches!(value, Value::Expr(e) if bela_matrices::expressions::is_explicit(e))
            || matches!(value, Value::Shared(o) if o.typed::<MatrixStorage>().is_some()))
}
fn iter_items(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    if canonical(c, &a.value(0)) {
        return rep_items(c, a);
    }
    attr::call(c, &a.value(0), "_eval_iter_items", vec![])
}

/// The storage cursor models dictionary mutation and representation replacement.
fn stored(mut iterator: bela_core::matrix_data::StoredIterator) -> Value {
    // Owning the data cursor through a frame value ensures close()/clear()
    // drops its representation immediately, not only when the generator dies.
    let source = Value::iter(move || {
        crate::iter_ctx(|c| {
            Ok(iterator
                .next_typed_item()?
                .map(|((i, j), (si, sj), value)| {
                    let coordinate = |n: usize, symbolic: bool| {
                        let number = bela_core::Integer::from(num_bigint::BigInt::from(n));
                        if symbolic {
                            Value::Expr(c.core.number(bela_core::Number::Integer(number)))
                        } else {
                            Value::Int(number)
                        }
                    };
                    Value::Tuple(vec![
                        Value::Tuple(vec![coordinate(i, si), coordinate(j, sj)]),
                        Value::Expr(value),
                    ])
                }))
        })
    });
    generator::generator(vec![source], |c, locals| c.host.next_object(&locals[0]))
}
fn rep_items(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let receiver = a.value(0);
    if canonical(c, &receiver) {
        if let Value::Shared(object) = &receiver
            && let Some(state) = object.typed::<MatrixStorage>()
        {
            let state = state
                .lock()
                .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
            return Ok(stored(state.iterator()));
        }
        return Ok(stored(
            MatrixStorage::new(c.host.matrix(&receiver)?, false).iterator(),
        ));
    }
    // The adapter's DomainMatrix projection is a snapshot. Keep iterating
    // the native backing state so writes after iter_items() remain visible.
    if let Some(storage) = c.host.optional_attribute(&receiver, "_entry_storage")?
        && let Some(object) = c.host.shared_object(&c.call_value(&storage, vec![])?)?
        && let Some(state) = object.typed::<MatrixStorage>()
    {
        let state = state
            .lock()
            .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
        return Ok(stored(state.iterator()));
    }
    // Plain immutable matrices have no mutable storage, but still need to
    // retain entries such as an inexact zero in their native traversal.
    if let Some(expression) = c.host.basic_expr(&receiver)?
        && bela_matrices::expressions::is_explicit(&expression)
    {
        return Ok(stored(
            MatrixStorage::new(c.host.matrix(&receiver)?, false).iterator(),
        ));
    }
    // A replacement _rep retains the source's domain/iteration callbacks.
    if let Some(rep) = c.host.optional_attribute(&receiver, "_rep")? {
        if let Some(object) = c.host.shared_object(&rep)?
            && let Some(state) = object.typed::<MatrixStorage>()
        {
            let state = state
                .lock()
                .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
            return Ok(stored(state.iterator()));
        }
        let domain = attr::get(c, &rep, "domain")?;
        let converter = attr::get(c, &domain, "to_sympy")?;
        let items = attr::call(c, &rep, "iter_items", vec![])?;
        if c.truthy(&attr::get(c, &domain, "is_EXRAW")?)? {
            return Ok(items);
        }
        let iterator = iter::of(c, &items)?;
        return Ok(generator::generator(
            vec![iterator, converter],
            |c, locals| {
                let Some(pair) = c.host.next_object(&locals[0])? else {
                    return Ok(None);
                };
                let pair = unpack_pair(c, &pair)?;
                let value = c.call_value(&locals[1], vec![pair[1].clone()])?;
                Ok(Some(Value::Tuple(vec![pair[0].clone(), value])))
            },
        ));
    }
    Ok(stored(
        MatrixStorage::new(c.host.matrix(&receiver)?, false).iterator(),
    ))
}

/// Bounded assignment unpacking, retaining exact-sequence error metadata.
fn unpack_pair(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    if let Some(parts) = c.host.exact_unpack_items(value)? {
        if parts.len() != 2 {
            return Err(bela_core::Error::Unpack {
                expected: 2,
                got: parts.len(),
            }
            .into());
        }
        return Ok(parts);
    }
    let iterator = c.host.unpack_iterator(value)?;
    let mut parts = vec![];
    for count in 0..2 {
        parts.push(
            c.host
                .next_object(&iterator)?
                .ok_or(bela_core::Error::Unpack {
                    expected: 2,
                    got: count,
                })?,
        );
    }
    if c.host.next_object(&iterator)?.is_some() {
        return Err(bela_core::Error::InvalidArgument(
            "too many values to unpack (expected 2)".into(),
        )
        .into());
    }
    Ok(parts)
}

fn base_items(_c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut rows: Option<num_bigint::BigInt> = None;
    let mut cols = num_bigint::BigInt::from(0);
    let mut i = num_bigint::BigInt::from(0);
    let mut j = num_bigint::BigInt::from(0);
    let mut entered = false;
    Ok(generator::generator(vec![a.value(0)], move |c, locals| {
        let receiver = &locals[0];
        let rows = match &rows {
            Some(n) => n.clone(),
            None => {
                let n = c
                    .host
                    .index_integer(&attr::get(c, receiver, "rows")?)?
                    .to_big();
                rows = Some(n.clone());
                n
            }
        };
        loop {
            c.host.check_runtime_signals()?;
            if i >= rows {
                return Ok(None);
            }
            if !entered {
                cols = c
                    .host
                    .index_integer(&attr::get(c, receiver, "cols")?)?
                    .to_big();
                entered = true;
            }
            if j >= cols {
                i += 1;
                j = num_bigint::BigInt::from(0);
                entered = false;
                continue;
            }
            let key = Value::Tuple(vec![
                Value::Int(i.clone().into()),
                Value::Int(j.clone().into()),
            ]);
            j += 1;
            if c.truthy(&slot::get_item(c, receiver, &key)?)? {
                return Ok(Some(Value::Tuple(vec![
                    key.clone(),
                    slot::get_item(c, receiver, &key)?,
                ])));
            }
        }
    }))
}

/// Capture source dictionary-key layout while constructor arguments still
/// exist. Flattening the cells alone cannot retain symbolic callback indices.
pub static CAPTURE_LAYOUT: Op = Op::function(
    "_mat_capture_key_layout",
    "sympy_bela._runtime.mat_capture_key_layout",
    &[pos("matrix", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    capture_layout,
)
.borrow_objects();
fn capture_layout(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let matrix = a.value(0);
    let args = c.host.exact_unpack_items(&a.value(1))?.unwrap_or_default();
    if args.len() != 3 || !c.host.is_callable(&args[2]) {
        return Ok(matrix);
    }
    let sparse = c.host.module_namespace_value(
        "sympy.matrices.sparse",
        "SparseRepMatrix",
        Value::Class("SparseRepMatrix".into()),
    )?;
    if !c.host.instance_of(&matrix, &sparse)? {
        return Ok(matrix);
    }
    let object = if let Some(object) = c.host.shared_object(&matrix)? {
        object
    } else {
        let object = crate::shared::Shared::new(
            "MutableDenseMatrix",
            MatrixStorage::new(c.host.matrix(&matrix)?, true),
        )
        .object();
        let rep = attr::get(c, &Value::Shared(object.clone()), "_storage")?;
        attr::set(c, &matrix, "_entry_state", rep)?;
        object
    };
    if let Some(state) = object.typed::<MatrixStorage>() {
        let mut state = state
            .lock()
            .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
        state.layout.symbolic_keys();
        state.refresh_representation();
    }
    Ok(matrix)
}
