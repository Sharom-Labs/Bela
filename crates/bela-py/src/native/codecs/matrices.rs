//! Consuming explicit-matrix view reader. Constructor/receiver policy is the
//! same publication path as the legacy typed Value arm; no arithmetic here.
use super::PyCodec;
use pyo3::prelude::*;
use std::sync::Arc;
use bela_native::matrix_owner::{MatrixClass, values::MATRIX};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: MATRIX.descriptor(),
    encode: |host, _, value| {
        let py = host.python();
        let receiver = host.receiver();
        let m = MATRIX.into_arc(value).expect("matrix result codec");
        let (m, class) = Arc::unwrap_or_clone(m);
        let flat = crate::matrices::dense::out(m);
        let cls = match (class, receiver) {
            (MatrixClass::Receiver, Some(r)) => r.get_type().into_any(),
            (MatrixClass::ReceiverMutable, Some(r)) => r
                .call_method0(pyo3::intern!(py, "as_mutable"))?
                .get_type()
                .into_any(),
            (MatrixClass::MutableSparse, _) => py
                .import("sympy_bela.matrices.sparse")?
                .getattr("MutableSparseMatrix")?,
            (MatrixClass::ImmutableDense, _) => py
                .import("sympy_bela.matrices.immutable")?
                .getattr("ImmutableDenseMatrix")?,
            (MatrixClass::ImmutableSparse, _) => py
                .import("sympy_bela.matrices.immutable")?
                .getattr("ImmutableSparseMatrix")?,
            _ => py
                .import("sympy_bela.matrices.dense")?
                .getattr("MutableDenseMatrix")?,
        };
        cls.call_method1(pyo3::intern!(py, "_fromrs"), (flat,))
            .map(Bound::unbind)
    },
};

/// Preserve the original Value and borrowed receiver for runtime views. Unlike
/// object codecs these services must not publish then decode a temporary shell.
pub(crate) fn capability(
    host: &super::super::PyHost<'_>,
    core: &bela_core::Context,
    source: &bela_native::Value,
    request: &bela_native::payload::CapabilityRequest<'_>,
) -> Option<bela_native::Result<bela_native::payload::Attempt<bela_native::Value>>> {
    use num_traits::ToPrimitive;
    use bela_native::matrix_owner::{host as specs, snapshots};
    use bela_native::{Value, payload::Attempt};
    let args = request.arguments;
    let is =
        |spec: &'static bela_native::payload::CapabilitySpec| std::ptr::eq(spec, request.spec);
    let dims = |(r, c): (usize, usize)| {
        Value::Tuple(vec![Value::int_u64(r as u64), Value::int_u64(c as u64)])
    };
    let index = |i: &Value| {
        let Value::Int(i) = i else {
            unreachable!("matrix index transport")
        };
        i.to_big().to_usize().expect("usize transport")
    };
    let result = if is(&specs::CELLS) {
        host.matrix_cells(source)
            .map(|cells| snapshots::CELLS.value(std::sync::Arc::new(cells)))
    } else if is(&specs::IS_EXPLICIT) {
        Ok(Value::Bool(host.is_explicit_matrix(source)))
    } else if is(&specs::NATIVE_GETITEM) {
        Ok(Value::Bool(host.matrix_native_getitem(source)))
    } else if is(&specs::DIMENSIONS) {
        host.matrix_dimensions(source).map(dims)
    } else if is(&specs::READ) {
        host.matrix(source).map(snapshots::snapshot)
    } else if is(&specs::DOMAIN_REP) {
        host.matrix_domain_rep(source).map(Value::Bool)
    } else if is(&specs::IS_SPARSE) {
        Ok(Value::Bool(host.matrix_is_sparse(source)))
    } else if is(&specs::LIKE) {
        host.matrix_like(core, source, snapshots::take_snapshot(args[0].clone()))
    } else if is(&specs::CLASS) {
        host.class_matrix(core, source, snapshots::take_snapshot(args[0].clone()))
    } else if is(&specs::CLASSOF) {
        host.matrix_classof(
            core,
            source,
            &args[0],
            snapshots::take_snapshot(args[1].clone()),
        )
    } else if is(&specs::ITEMS) {
        host.matrix_items(source).map(|items| {
            items.map_or(Value::None, |items| {
                Value::List(
                    items
                        .into_iter()
                        .map(|(key, entry)| Value::Tuple(vec![dims(key), Value::Expr(entry)]))
                        .collect(),
                )
            })
        })
    } else if is(&specs::SETITEM) {
        host.matrix_setitem(source, index(&args[0]), index(&args[1]), args[2].clone())
            .map(|()| Value::None)
    } else {
        return None;
    };
    Some(result.map(Attempt::Handled))
}

/// The selected owner writes a borrowed output slot without an extra carrier
/// allocation. The original adapter reader and cell vector are unchanged.
pub(crate) fn capability_into(
    host: &super::super::PyHost<'_>,
    source: &bela_native::Value,
    request: &bela_native::payload::CapabilityRequest<'_>,
    output: &mut dyn std::any::Any,
) -> bela_native::Result<bela_native::payload::Attempt<()>> {
    use bela_native::matrix_owner::{host as specs, snapshots};
    use bela_native::payload::Attempt;
    let is =
        |spec: &'static bela_native::payload::CapabilitySpec| std::ptr::eq(request.spec, spec);
    if is(&specs::CELLS) {
        *output
            .downcast_mut::<snapshots::CellData>()
            .expect("selected matrix cells output schema") = host.matrix_cells(source)?;
    } else if is(&specs::IS_EXPLICIT) {
        *output
            .downcast_mut::<bool>()
            .expect("selected matrix flag output schema") = host.is_explicit_matrix(source);
    } else if is(&specs::NATIVE_GETITEM) {
        *output
            .downcast_mut::<bool>()
            .expect("selected matrix flag output schema") = host.matrix_native_getitem(source);
    } else if is(&specs::IS_SPARSE) {
        *output
            .downcast_mut::<bool>()
            .expect("selected matrix flag output schema") = host.matrix_is_sparse(source);
    } else if is(&specs::DOMAIN_REP) {
        *output
            .downcast_mut::<bool>()
            .expect("selected matrix flag output schema") = host.matrix_domain_rep(source)?;
    } else if is(&specs::READ) {
        *output
            .downcast_mut::<Option<bela_core::matrix_data::Matrix>>()
            .expect("selected matrix read output schema") = Some(host.matrix(source)?);
    } else {
        return Ok(Attempt::Declined);
    }
    Ok(Attempt::Handled(()))
}
