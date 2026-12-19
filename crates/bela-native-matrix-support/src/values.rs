//! Explicit-matrix result storage and nominal result policy. The original
//! Arc<(Matrix, MatrixClass)> is erased without a second allocation or owner.
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_native_base::payload::{
    CopyMode, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueProtocols,
};
use bela_native_base::{Ctx, Result, Value};

/// Which class a matrix result takes, where SymPy's choice depends on the
/// receiver (C has one matrix kind and ignores this).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatrixClass {
    /// The receiver's class (`type(self)._new(...)`).
    Receiver,
    /// `MutableDenseMatrix` (a `DomainMatrix.to_Matrix()` result).
    MutableDense,
    /// `MutableSparseMatrix` (`LUdecompositionFF`'s factors).
    MutableSparse,
    /// `ImmutableDenseMatrix` (an `expand_mul` of the rows).
    ImmutableDense,
    /// `ImmutableSparseMatrix` (an `expand_mul` of a sparse matrix's rows).
    ImmutableSparse,
    /// The receiver's mutable class (`type(self.as_mutable())`).
    ReceiverMutable,
}

pub type Data = (Matrix, MatrixClass);
#[inline]
pub fn get(value: &Value) -> Option<&Data> {
    MATRIX.get(value)
}
#[inline]
pub fn of(matrix: Matrix, class: MatrixClass) -> Value {
    from_arc(Arc::new((matrix, class)))
}
#[inline]
pub fn from_arc(data: Arc<Data>) -> Value {
    MATRIX.value(data)
}
#[inline]
pub fn borrow(payload: &Payload) -> Option<&Data> {
    MATRIX.borrow(payload)
}
fn data(payload: &Payload) -> &Data {
    borrow(payload).expect("explicit matrix descriptor")
}

pub fn mro(matrix: &Data) -> Vec<&'static str> {
    use MatrixClass as M;
    match matrix.1 {
        M::ImmutableDense | M::ImmutableSparse => {
            bela_printing::mro::mro_of_matrix(if matrix.1 == M::ImmutableSparse {
                bela_matrices::MatClass::ImmutableSparseMatrix
            } else {
                bela_matrices::MatClass::ImmutableDenseMatrix
            })
        }
        M::MutableSparse => vec![
            "MutableSparseMatrix",
            "SparseRepMatrix",
            "MutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ],
        _ => vec![
            "MutableDenseMatrix",
            "DenseMatrix",
            "MutableRepMatrix",
            "RepMatrix",
            "MatrixBase",
        ],
    }
}
fn name(payload: &Payload) -> &'static str {
    mro(data(payload))[0]
}
fn sympify(payload: &Payload, c: &Ctx<'_>) -> Result<Option<bela_core::Expr>> {
    let m = data(payload);
    let mut matrix = m.0.clone();
    for cell in &mut matrix.data {
        *cell = c.core.import(cell)?;
    }
    Ok(Some(
        if matches!(
            m.1,
            MatrixClass::ImmutableSparse | MatrixClass::MutableSparse
        ) {
            bela_core::matrix_node::from_matrix_sparse(c.core, &matrix)
        } else {
            bela_core::matrix_node::from_matrix(c.core, &matrix)
        },
    ))
}
fn render(payload: &Payload, mode: Render) -> Result<String> {
    let m = data(payload);
    match mode {
        Render::Str => super::render::matrix_str(&m.0),
        Render::Repr => {
            let ctx = bela_core::Context::global();
            let mut matrix = m.0.clone();
            for cell in &mut matrix.data {
                *cell = ctx.import(cell)?;
            }
            let e = bela_core::matrix_node::from_matrix(ctx, &matrix);
            Ok(bela_core::display::to_str_checked(&e)?)
        }
    }
}
static PROTOCOLS: ValueProtocols = ValueProtocols {
    type_name: name,
    class: |_| None,
    mro: Some(|p| mro(data(p))),
    flags: bela_native_base::payload::ValueFlags::NATIVE_RESULT
        .union(bela_native_base::payload::ValueFlags::ITERABLE)
        .union(bela_native_base::payload::ValueFlags::SEQUENCE),
    identity: |p| Some(data(p) as *const Data as usize),
    c_kind: |_| 5,
    render: |p, _, mode| render(p, mode),
    to_expr: sympify,
    truth: Some(|p, _| Ok(!data(p).0.data.is_empty())),
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: Some(|p, _| Ok(data(p).0.data.len())),
    item: Some(|p, c, key| {
        match super::indexing::retained_item(c, &Value::Payload(p.clone()), key)? {
            bela_native_base::payload::Attempt::Handled(value) => Ok(value),
            _ => unreachable!("matrix item owner"),
        }
    }),
    iter: Some(|p, _| {
        let mut items = data(p).0.data.clone().into_iter();
        Ok(Value::iter(move || Ok(items.next().map(Value::Expr))))
    }),
    get_attr: Some(|p, _, name| {
        if name == "__class__" {
            return Ok(bela_native_base::payload::Attempt::Handled(Value::Class(
                mro(data(p))[0].into(),
            )));
        }
        Ok(super::indexing::attribute(&data(p).0, name))
    }),
    call_method: None,
    copy: |p, _, _mode: CopyMode, _| Ok(Value::Payload(p.clone())),
};
pub static MATRIX: PayloadType<Data> = PayloadType::new(PayloadSpec {
    legacy_mro: Some(|p| mro(data(p))),
    fallible_conversion: true,
    stream: None,
    legacy_type_name: |p| Some(name(p)),
    key: "matrix.explicit-result",
    exposure: Exposure::Public,
    protocols: &PROTOCOLS,
    legacy_render: render,
    debug: |p, f| {
        let m = data(p);
        write!(f, "Matrix({}x{})", m.0.rows, m.0.cols)
    },
    // Value::to_expr historically does not project explicit matrix results.
    legacy_expr: |_| None,
    legacy_truth: Some(|p| Ok(!data(p).0.data.is_empty())),
    context: |_, _| Ok(()),
    runtime_free: |_| true,
    trace_unique: |_, _| true,
    clear_unique: None,
});

pub fn matrix_kind(value: &Value) -> Option<super::MatrixClass> {
    use super::MatrixClass as M;
    let kind = match value {
        Value::Payload(__matrix) if borrow(&__matrix).is_some() => {
            let m = borrow(&__matrix).expect("matrix reader");
            m.1
        }
        Value::Expr(e) if bela_matrices::expressions::is_explicit(e) => {
            if bela_matrices::expressions::class(e)
                == Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix)
            {
                M::ImmutableSparse
            } else {
                M::ImmutableDense
            }
        }
        Value::Shared(o)
            if o.typed::<bela_core::matrix_data::MatrixStorage>()
                .is_some() =>
        {
            match o.kind() {
                "MutableDenseMatrix" => M::MutableDense,
                "MutableSparseMatrix" => M::MutableSparse,
                _ => return None,
            }
        }
        _ => return None,
    };
    Some(kind)
}
