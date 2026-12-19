//! Protocol contribution for the existing Shared<MatrixStorage> owner. No
//! storage, lock, version or iterator owner is replaced by this contribution.
use bela_core::Error;
use bela_core::matrix_data::{Matrix, MatrixStorage};
use bela_native_base::payload::{SharedFacts, ValueFlags, ValueProtocols};
use bela_native_base::protocols::{Protocols, SHARED_KIND};
use bela_native_base::shared::SharedObject;
use bela_native_base::{Result, Value};

/// A shared mutable matrix's current entries (the GIL-free engine state).
pub fn matrix(object: &SharedObject) -> Result<Option<Matrix>> {
    let Some(state) = object.typed::<MatrixStorage>() else {
        return Ok(None);
    };
    let guard = state
        .lock()
        .map_err(|_| Error::Type("shared matrix state poisoned".into()))?;
    Ok(Some(guard.matrix.clone()))
}
pub fn mro(owner: &SharedObject) -> Vec<&'static str> {
    if owner.kind() == "MutableSparseMatrix" {
        vec![
            "MutableSparseMatrix",
            "SparseRepMatrix",
            "MutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ]
    } else {
        vec![
            "MutableDenseMatrix",
            "DenseMatrix",
            "MutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ]
    }
}
fn iterator(object: &SharedObject) -> Result<Value> {
    let state = object
        .typed::<MatrixStorage>()
        .expect("shared matrix descriptor");
    let mut state = Some(state);
    let mut index = 0;
    Ok(Value::iter(move || {
        let Some(owner) = &state else {
            return Ok(None);
        };
        let value = owner
            .lock()
            .map_err(|_| Error::Type("shared matrix state poisoned".into()))?
            .matrix
            .data
            .get(index)
            .cloned();
        if value.is_some() {
            index += 1;
        } else {
            state = None;
        }
        Ok(value.map(Value::Expr))
    }))
}
static FULL: ValueProtocols<SharedObject> = ValueProtocols {
    type_name: SharedObject::kind,
    class: |_| None,
    mro: Some(mro),
    flags: ValueFlags::ITERABLE.union(ValueFlags::SUPPORTS_ITERATION),
    identity: |o| Some(o.identity()),
    c_kind: |_| SHARED_KIND,
    render: |o, _, _| super::render::matrix_str(&matrix(o)?.expect("matrix storage")),
    to_expr: |o, _| {
        Ok(matrix(o)?
            .map(|m| bela_core::matrix_node::from_matrix(bela_core::Context::global(), &m)))
    },
    truth: Some(|o, _| Ok(matrix(o)?.is_none_or(|m| m.rows * m.cols != 0))),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: Some(|o, _| Ok(matrix(o)?.expect("matrix storage").data.len())),
    item: Some(|o, c, key| {
        match super::indexing::retained_item(c, &Value::Shared(o.clone()), key)? {
            bela_native_base::payload::Attempt::Handled(value) => Ok(value),
            _ => unreachable!("matrix item owner"),
        }
    }),
    iter: Some(|o, _| iterator(o)),
    get_attr: Some(|o, _, name| {
        if name == "__class__" {
            return Ok(bela_native_base::payload::Attempt::Handled(Value::Class(
                o.kind().into(),
            )));
        }
        if !matches!(name, "rows" | "cols" | "shape") {
            return Ok(bela_native_base::payload::Attempt::Declined);
        }
        // Keep the original field-classification read followed by the snapshot.
        let _ = matrix(o)?;
        Ok(super::indexing::attribute(
            &matrix(o)?.expect("matrix storage"),
            name,
        ))
    }),
    call_method: None,
    copy: |o, c, _, _| {
        if !c.host.exports_containers()
            && let Some(copy) = copy_native(&Value::Shared(o.clone()))?
        {
            return Ok(copy);
        }
        Err(Error::Unsupported(format!("copying an engine '{}' object natively", o.kind())).into())
    },
};
static FACTS: SharedFacts = SharedFacts {
    protocols: &FULL,
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
};
/// A shared mutable matrix: prints as its `str`, projects to an immutable
/// matrix. Kept with the original legacy protocol name and C tag.
pub static MATRIX: Protocols = Protocols {
    full: Some(&FACTS),
    name: "matrix",
    c_kind: SHARED_KIND,
    repr: Some(|o, _| super::render::matrix_str(&matrix(o)?.expect("matrix storage"))),
    to_expr: Some(|o, _| {
        Ok(matrix(o)?
            .map(|m| bela_core::matrix_node::from_matrix(bela_core::Context::global(), &m)))
    }),
    len: Some(|o, _| Ok(matrix(o)?.expect("matrix storage").data.len())),
    iter: Some(|o, _| iterator(o)),
    ..Protocols::EMPTY
};

fn copy_native(value: &Value) -> Result<Option<Value>> {
    let Value::Shared(owner) = value else {
        return Ok(None);
    };
    let Some(storage) = owner.typed::<bela_core::matrix_data::MatrixStorage>() else {
        return Ok(None);
    };
    let (matrix, layout, mutable) = {
        let storage = storage
            .lock()
            .map_err(bela_native_base::object::poisoned)?;
        if storage.representation.is_none() {
            return Ok(None);
        }
        (storage.matrix.clone(), storage.layout.clone(), true)
    };
    Ok(Some(Value::Shared(
        bela_native_base::shared::Shared::new(
            owner.kind(),
            bela_core::matrix_data::MatrixStorage::with_layout(matrix, layout, mutable),
        )
        .object(),
    )))
}
