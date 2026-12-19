//! Explicit data/factory capabilities used by transitional kernel-only callers.
use super::{MatrixClass, MatrixHost};
use bela_native_base::payload::{Attempt, CapabilitySpec};
use bela_native_base::{Ctx, Result, Value};
fn data(c: &Ctx<'_>, value: &Value, _: &[Value]) -> Result<Attempt<Value>> {
    Ok(Attempt::Handled(super::snapshots::snapshot(
        c.host.matrix(value)?,
    )))
}
fn result(_: &Ctx<'_>, value: &Value, arguments: &[Value]) -> Result<Attempt<Value>> {
    let matrix = super::snapshots::take_snapshot(value.clone());
    let Value::Str(class) = &arguments[0] else {
        unreachable!("matrix result class transport")
    };
    let class = match class.as_ref() {
        "Receiver" => MatrixClass::Receiver,
        "MutableDense" => MatrixClass::MutableDense,
        "MutableSparse" => MatrixClass::MutableSparse,
        "ImmutableDense" => MatrixClass::ImmutableDense,
        "ImmutableSparse" => MatrixClass::ImmutableSparse,
        "ReceiverMutable" => MatrixClass::ReceiverMutable,
        _ => unreachable!("matrix result class transport"),
    };
    Ok(Attempt::Handled(super::values::of(matrix, class)))
}
fn is_base(c: &Ctx<'_>, value: &Value, _: &[Value]) -> Result<Attempt<Value>> {
    Ok(Attempt::Handled(Value::Bool(
        super::matrix_support::is_matrix_base(c, value),
    )))
}
pub static DATA: CapabilitySpec = CapabilitySpec {
    key: "matrix.data",
    native: data,
};
pub static RESULT: CapabilitySpec = CapabilitySpec {
    key: "matrix.result",
    native: result,
};
pub static IS_BASE: CapabilitySpec = CapabilitySpec {
    key: "matrix.is-base",
    native: is_base,
};
fn result_of(_: &Ctx<'_>, value: &Value, arguments: &[Value]) -> Result<Attempt<Value>> {
    let class = super::values::get(value).expect("matrix result source").1;
    Ok(Attempt::Handled(super::values::of(
        super::snapshots::take_snapshot(arguments[0].clone()),
        class,
    )))
}
pub static RESULT_OF: CapabilitySpec = CapabilitySpec {
    key: "matrix.result-of",
    native: result_of,
};
pub static EXPLICIT: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.is_explicit_matrix",
    native: |c, v, _| Ok(Attempt::Handled(Value::Bool(c.host.is_explicit_matrix(v)))),
};
pub static NATIVE_GETITEM: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.matrix_native_getitem",
    native: |c, v, _| {
        Ok(Attempt::Handled(Value::Bool(
            c.host.matrix_native_getitem(v),
        )))
    },
};
pub static SPARSE: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.matrix_is_sparse",
    native: |c, v, _| Ok(Attempt::Handled(Value::Bool(c.host.matrix_is_sparse(v)))),
};
pub static DIMENSIONS: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.matrix_dimensions",
    native: |c, v, _| {
        Ok(Attempt::Handled(
            super::snapshots::DIMENSIONS.value(std::sync::Arc::new(c.host.matrix_dimensions(v)?)),
        ))
    },
};
pub static ITEMS: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.matrix_items",
    native: |c, v, _| {
        Ok(Attempt::Handled(
            super::snapshots::ITEMS.value(std::sync::Arc::new(c.host.matrix_items(v)?)),
        ))
    },
};
pub static LIKE: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.matrix_like",
    native: |c, v, a| {
        Ok(Attempt::Handled(c.host.matrix_like(
            c.core,
            v,
            super::snapshots::take_snapshot(a[0].clone()),
        )?))
    },
};
pub static CLASS: CapabilitySpec = CapabilitySpec {
    key: "matrix.call.class_matrix",
    native: |c, v, a| {
        Ok(Attempt::Handled(c.host.class_matrix(
            c.core,
            v,
            super::snapshots::take_snapshot(a[0].clone()),
        )?))
    },
};
pub static PARALLEL: CapabilitySpec = CapabilitySpec {
    key: "matrix.parallel.simplify",
    native: |c, v, a| {
        let Value::List(entries) = v else {
            unreachable!("entry transport")
        };
        let entries = entries
            .iter()
            .map(|v| {
                let Value::Expr(e) = v else {
                    unreachable!("entry transport")
                };
                e.clone()
            })
            .collect::<Vec<_>>();
        Ok(Attempt::Handled(
            super::parallel::simplify_entries(c, &entries, &a[0], &a[1], &a[2], &a[3])?
                .map_or(Value::None, |v| {
                    Value::List(v.into_iter().map(Value::Expr).collect())
                }),
        ))
    },
};
pub const LEGACY: bela_native_base::registry::LegacyRoute =
    bela_native_base::registry::LegacyRoute {
        key: "matrix.result-projection",
        decode: |_, _, _, _| Ok(Attempt::Declined),
        project: |c, value| {
            Ok(match super::values::get(value) {
                Some(m) => Attempt::Handled(bela_core::matrix_node::from_matrix(c.core, &m.0)),
                None => Attempt::Declined,
            })
        },
    };
