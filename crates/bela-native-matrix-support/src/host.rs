//! Matrix-specific native defaults and typed accessors, extracted from Host.
//! The neutral Host transports owner capabilities; it no longer names Matrix.
use super::snapshots::{snapshot, take_snapshot};
use num_traits::ToPrimitive;
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_core::{Context, Error, Expr};
use bela_native_base::payload::{Attempt, CapabilityRequest, CapabilitySpec};
use bela_native_base::{Host, NativeError, Result, Value};

pub type MatrixItems = Vec<((usize, usize), Expr)>;
fn request<H: Host + ?Sized>(
    host: &H,
    core: &Context,
    source: &Value,
    spec: &'static CapabilitySpec,
    arguments: &[Value],
) -> Result<Option<Value>> {
    Ok(
        match host.capability(core, source, CapabilityRequest { spec, arguments })? {
            Attempt::Handled(value) => Some(value),
            Attempt::Declined => None,
        },
    )
}
#[inline]
fn project<T: Default + 'static, H: Host + ?Sized>(
    host: &H,
    source: &Value,
    spec: &'static CapabilitySpec,
) -> Result<Option<T>> {
    let mut output = T::default();
    match host.capability_into(
        Context::global(),
        source,
        CapabilityRequest {
            spec,
            arguments: &[],
        },
        &mut output,
    )? {
        Attempt::Handled(()) => Ok(Some(output)),
        Attempt::Declined => Ok(None),
    }
}
fn boolean(value: Value) -> bool {
    let Value::Bool(b) = value else {
        unreachable!("boolean matrix service")
    };
    b
}
fn dimension(value: &Value) -> usize {
    let Value::Int(i) = value else {
        unreachable!("dimension transport")
    };
    i.to_big().to_usize().expect("usize transport")
}
fn dimensions(value: Value) -> (usize, usize) {
    let Value::Tuple(v) = value else {
        unreachable!("dimensions transport")
    };
    (dimension(&v[0]), dimension(&v[1]))
}
#[inline(always)]
fn cells(value: Value) -> Option<(usize, usize, Vec<Value>)> {
    Arc::unwrap_or_clone(
        super::snapshots::CELLS
            .into_arc(value)
            .expect("matrix cells transport"),
    )
}
fn items(value: Value) -> Option<MatrixItems> {
    if value.is_none() {
        return None;
    }
    let Value::List(values) = value else {
        unreachable!("matrix items transport")
    };
    Some(
        values
            .into_iter()
            .map(|value| {
                let Value::Tuple(mut pair) = value else {
                    unreachable!("matrix item transport")
                };
                let Value::Expr(entry) = pair.pop().unwrap() else {
                    unreachable!("matrix item expression")
                };
                let key = dimensions(pair.pop().unwrap());
                (key, entry)
            })
            .collect(),
    )
}
fn identity(value: Value) -> Value {
    value
}
fn unit(_: Value) {}
fn snapshot_result(value: Value) -> Matrix {
    take_snapshot(value)
}

pub trait MatrixHost: Host {
    fn is_explicit_matrix(&self, v: &Value) -> bool {
        if let Ok(Some(value)) = project::<bool, _>(self, v, &IS_EXPLICIT) {
            return value;
        }
        if let Ok(Some(value)) = request(self, Context::global(), v, &IS_EXPLICIT, &[]) {
            return boolean(value);
        }

        matches!(v, Value::Expr(e) if bela_matrices::is_matrix(e))
            || super::values::get(v).is_some()
            || matches!(v, Value::Shared(owner) if owner.typed::<bela_core::matrix_data::MatrixStorage>().is_some())
    }
    fn matrix_native_getitem(&self, value: &Value) -> bool {
        if let Ok(Some(result)) = project::<bool, _>(self, value, &NATIVE_GETITEM) {
            return result;
        }
        if let Ok(Some(value)) = request(self, Context::global(), value, &NATIVE_GETITEM, &[]) {
            return boolean(value);
        }

        !matches!(value, Value::Foreign(_))
    }
    fn matrix_dimensions(&self, v: &Value) -> Result<(usize, usize)> {
        if let Some(value) = request(self, Context::global(), v, &DIMENSIONS, &[])? {
            return Ok(dimensions(value));
        }

        let m = self.matrix(v)?;
        Ok((m.rows, m.cols))
    }
    fn matrix(&self, v: &Value) -> Result<Matrix> {
        if let Some(value) = project::<Option<Matrix>, _>(self, v, &READ)? {
            return Ok(value.expect("selected matrix read output"));
        }
        if let Some(value) = request(self, Context::global(), v, &READ, &[])? {
            return Ok(snapshot_result(value));
        }

        match v {
            Value::Expr(e) if bela_matrices::is_matrix(e) => {
                Ok(bela_core::matrix_node::to_matrix(e)?)
            }
            Value::Shared(o) => super::storage::matrix(o)?
                .ok_or_else(|| Error::Type("expected a shared matrix".into()).into()),
            Value::Payload(p) if super::values::borrow(p).is_some() => {
                Ok(super::values::borrow(p).unwrap().0.clone())
            }
            other => Err(NativeError::Core(Error::Type(format!(
                "expected a matrix, got {}",
                self.type_name(other)
            )))),
        }
    }
    fn matrix_domain_rep(&self, _v: &Value) -> Result<bool> {
        if let Some(value) = project::<bool, _>(self, _v, &DOMAIN_REP)? {
            return Ok(value);
        }
        if let Some(value) = request(self, Context::global(), _v, &DOMAIN_REP, &[])? {
            return Ok(boolean(value));
        }

        Ok(true)
    }
    fn matrix_is_sparse(&self, _v: &Value) -> bool {
        if let Ok(Some(value)) = project::<bool, _>(self, _v, &IS_SPARSE) {
            return value;
        }
        if let Ok(Some(value)) = request(self, Context::global(), _v, &IS_SPARSE, &[]) {
            return boolean(value);
        }

        false
    }
    fn matrix_like(&self, ctx: &Context, like: &Value, m: Matrix) -> Result<Value> {
        if let Some(value) = request(self, ctx, like, &LIKE, &[snapshot(m.clone())])? {
            return Ok(identity(value));
        }

        match like {
            Value::Expr(_) => Ok(Value::Expr(bela_core::matrix_node::from_matrix(ctx, &m))),
            _ => Ok(super::values::from_arc(std::sync::Arc::new((
                m,
                super::values::MatrixClass::MutableDense,
            )))),
        }
    }
    fn class_matrix(&self, _ctx: &Context, _cls: &Value, m: Matrix) -> Result<Value> {
        if let Some(value) = request(self, _ctx, _cls, &CLASS, &[snapshot(m.clone())])? {
            return Ok(identity(value));
        }

        Ok(super::values::from_arc(std::sync::Arc::new((
            m,
            super::values::MatrixClass::MutableDense,
        ))))
    }
    fn matrix_classof(&self, ctx: &Context, a: &Value, b: &Value, m: Matrix) -> Result<Value> {
        if let Some(value) = request(self, ctx, a, &CLASSOF, &[b.clone(), snapshot(m.clone())])? {
            return Ok(identity(value));
        }

        let like = if matches!(b, Value::Expr(_)) { b } else { a };
        self.matrix_like(ctx, like, m)
    }
    fn matrix_items(&self, _v: &Value) -> Result<Option<MatrixItems>> {
        if let Some(value) = request(self, Context::global(), _v, &ITEMS, &[])? {
            return Ok(items(value));
        }

        Ok(None)
    }
    #[inline(always)]
    fn matrix_cells(&self, _v: &Value) -> Result<Option<(usize, usize, Vec<Value>)>> {
        let mut output: super::snapshots::CellData = None;
        if let Attempt::Handled(()) = self.capability_into(
            Context::global(),
            _v,
            CapabilityRequest {
                spec: &CELLS,
                arguments: &[],
            },
            &mut output,
        )? {
            return Ok(output);
        }
        if let Some(value) = request(self, Context::global(), _v, &CELLS, &[])? {
            return Ok(cells(value));
        }

        Ok(None)
    }
    fn matrix_setitem(&self, _v: &Value, _i: usize, _j: usize, _value: Value) -> Result<()> {
        if let Some(value) = request(
            self,
            Context::global(),
            _v,
            &SETITEM,
            &[Value::int_u64(_i as u64), Value::int_u64(_j as u64), _value],
        )? {
            return Ok(unit(value));
        }

        Err(NativeError::Core(Error::Unsupported(
            "assigning to an entry of an immutable matrix".into(),
        )))
    }
}
impl<H: Host + ?Sized> MatrixHost for H {}
pub static IS_EXPLICIT: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.is_explicit_matrix",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static NATIVE_GETITEM: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_native_getitem",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static DIMENSIONS: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_dimensions",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static READ: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static DOMAIN_REP: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_domain_rep",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static IS_SPARSE: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_is_sparse",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static LIKE: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_like",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static CLASS: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.class_matrix",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static CLASSOF: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_classof",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static ITEMS: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_items",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static CELLS: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_cells",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static SETITEM: CapabilitySpec = CapabilitySpec {
    key: "matrix.host.matrix_setitem",
    native: |_, _, _| Ok(Attempt::Declined),
};
pub static CAPABILITIES: &[&CapabilitySpec] = &[
    &IS_EXPLICIT,
    &NATIVE_GETITEM,
    &DIMENSIONS,
    &READ,
    &DOMAIN_REP,
    &IS_SPARSE,
    &LIKE,
    &CLASS,
    &CLASSOF,
    &ITEMS,
    &CELLS,
    &SETITEM,
    &super::bridge::DATA,
    &super::bridge::RESULT,
    &super::bridge::IS_BASE,
    &super::bridge::RESULT_OF,
    &super::bridge::EXPLICIT,
    &super::bridge::NATIVE_GETITEM,
    &super::bridge::SPARSE,
    &super::bridge::DIMENSIONS,
    &super::bridge::ITEMS,
    &super::bridge::LIKE,
    &super::bridge::CLASS,
    &super::bridge::PARALLEL,
];
