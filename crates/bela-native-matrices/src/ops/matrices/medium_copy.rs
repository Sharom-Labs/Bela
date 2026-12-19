//! Matrix copying through the source's retained construction hooks.
use crate::object::{attr, base, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use num_traits::ToPrimitive;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

pub static MATRIXBASE_COPY: Op = Op::method(
    "MatrixBase.copy",
    "sympy.matrices.matrixbase.MatrixBase.copy",
    "MatrixBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    matrixbase_copy,
)
.borrow_objects();
crate::register_ops! {
    MATRIXBASE_COPY,
    MUTABLEREPMATRIX_COPY,
    REPMATRIX_COPY,
}

/// Canonical native matrices have storage/value models rather than runtime
/// construction hooks. A mutable copy owns fresh storage; immutable values
/// retain their concrete class metadata and exact coefficients.
fn native_copy(c: &Ctx<'_>, value: &Value, preserve_rep: bool) -> Result<Option<Value>> {
    if c.host.exports_containers() {
        return Ok(None);
    }
    match value {
        Value::Shared(object) => {
            if let Some(state) = object.typed::<bela_core::matrix_data::MatrixStorage>() {
                let state = state
                    .lock()
                    .map_err(|_| bela_core::Error::Type("shared matrix state poisoned".into()))?;
                let copied = if preserve_rep {
                    state.copied()
                } else {
                    state.reclassified()
                };
                drop(state);
                return Ok(Some(Value::Shared(
                    crate::shared::Shared::new(object.kind(), copied).object(),
                )));
            }
        }
        Value::Payload(__matrix) if matrix_owner::values::borrow(&__matrix).is_some() => {
            let matrix = matrix_owner::values::borrow(&__matrix).expect("matrix reader");
            if matches!(matrix.1, crate::MatrixClass::MutableDense) {
                let state = bela_core::matrix_data::MatrixStorage::new(matrix.0.clone(), true);
                return Ok(Some(Value::Shared(
                    crate::shared::Shared::new("MutableDenseMatrix", state).object(),
                )));
            }
            return Ok(Some(matrix_owner::values::from_arc(std::sync::Arc::new((
                matrix.0.clone(),
                matrix.1.clone(),
            )))));
        }
        Value::Expr(e) if bela_matrices::is_matrix(e) => return Ok(Some(value.clone())),
        _ => {}
    }
    Ok(None)
}
fn matrixbase_copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    if let Some(copy) = native_copy(c, &this, false)? {
        return Ok(copy);
    }
    // Python captures _new before evaluating rows, cols, and then flat().
    let constructor = attr::get(c, &this, "_new")?;
    let rows = attr::get(c, &this, "rows")?;
    let cols = attr::get(c, &this, "cols")?;
    let entries = attr::call(c, &this, "flat", vec![])?;
    base::construct(c, &constructor, vec![rows, cols, entries], vec![])
}

/// `copy(self)`
pub static MUTABLEREPMATRIX_COPY: Op = Op::method(
    "MutableRepMatrix.copy",
    "sympy.matrices.repmatrix.MutableRepMatrix.copy",
    "MutableRepMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    mutablerepmatrix_copy,
)
.borrow_objects();

/// Both representation-backed copy definitions call the captured constructor
/// with the actual representation's copy, retaining all genuine overrides.
fn rep_copy(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    if let Some(copy) = native_copy(c, this, true)? {
        return Ok(copy);
    }
    // Immutable expression-backed matrices carry their representation in the
    // engine node. Project that data, but retain real replacement hooks.
    if let Some(expression) = c.host.basic_expr(this)?
        && bela_matrices::expressions::is_explicit(&expression)
    {
        let constructor = c.host.optional_attribute(this, "_fromrep")?;
        let rep = super::medium_normalforms::representation(c, this)?;
        let copied = attr::call(c, &rep, "copy", vec![])?;
        if let Some(constructor) = constructor {
            return base::construct(c, &constructor, vec![copied], vec![]);
        }
        return immutable_fromrep(c, this, &expression, copied);
    }
    let constructor = attr::get(c, this, "_fromrep")?;
    // Keep retained domain and entry order when copying ordinary native
    // storage; an explicitly supplied DomainMatrix has its own format.
    let rep = match c.host.optional_attribute(this, "_storage")? {
        Some(storage) if c.host.optional_attribute(this, "_rep_source")?.is_none() => storage,
        _ => attr::get(c, this, "_rep")?,
    };
    let copied = attr::call(c, &rep, "copy", vec![])?;
    base::construct(c, &constructor, vec![copied], vec![])
}

/// Default immutable _fromrep bodies, expressed against the genuine copied
/// DomainMatrix protocol. Runtime subclasses with constructors use theirs.
fn immutable_fromrep(
    c: &Ctx<'_>,
    this: &Value,
    like: &bela_core::Expr,
    rep: Value,
) -> Result<Value> {
    fn dimension(c: &Ctx<'_>, value: &Value) -> Result<usize> {
        c.host.int(value)?.to_big().to_usize().ok_or_else(|| {
            bela_core::Error::InvalidArgument("invalid matrix dimension".into()).into()
        })
    }
    let shape = iter::items(c, &attr::get(c, &rep, "shape")?)?;
    if shape.len() != 2 {
        return Err(bela_core::Error::InvalidArgument(
            "matrix shape must contain two dimensions".into(),
        )
        .into());
    }
    let rows = dimension(c, &shape[0])?;
    let cols = dimension(c, &shape[1])?;
    let symbolic = attr::call(c, &rep, "to_sympy", vec![])?;
    let sparse = bela_matrices::expressions::class(like)
        == Some(bela_matrices::expressions::MatClass::ImmutableSparseMatrix);
    let matrix = if sparse {
        let dictionary = attr::call(c, &symbolic, "to_dok", vec![])?;
        let mut matrix = bela_core::matrix_data::Matrix::zeros(c.core, rows, cols);
        let items = attr::call(c, &dictionary, "items", vec![])?;
        for pair in iter::items(c, &items)? {
            let pair = iter::items(c, &pair)?;
            if pair.len() != 2 {
                return Err(
                    bela_core::Error::InvalidArgument("invalid matrix item".into()).into(),
                );
            }
            let key = iter::items(c, &pair[0])?;
            if key.len() != 2 {
                return Err(
                    bela_core::Error::InvalidArgument("invalid matrix index".into()).into(),
                );
            }
            let row = dimension(c, &key[0])?;
            let col = dimension(c, &key[1])?;
            if row >= rows || col >= cols {
                return Err(bela_core::Error::InvalidArgument(
                    "matrix index out of bounds".into(),
                )
                .into());
            }
            matrix.data[row * cols + col] = c.basic(&pair[1])?;
        }
        matrix
    } else {
        let flat = attr::call(c, &symbolic, "to_list_flat", vec![])?;
        let data = iter::items(c, &flat)?
            .iter()
            .map(|v| c.basic(v))
            .collect::<Result<Vec<_>>>()?;
        bela_core::matrix_data::Matrix::new(rows, cols, data)
    };
    let expression = bela_core::matrix_node::from_matrix_like(like, &matrix);
    let class = c.host.class_of(this)?;
    let object = c.host.allocate_expression_class(&class, &expression)?;
    attr::set(c, &object, "_rows", shape[0].clone())?;
    attr::set(c, &object, "_cols", shape[1].clone())?;
    attr::set(c, &object, "_rep", rep)?;
    Ok(object)
}

fn mutablerepmatrix_copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    rep_copy(c, &a.value(0))
}

/// `copy(self)`
pub static REPMATRIX_COPY: Op = Op::method(
    "RepMatrix.copy",
    "sympy.matrices.repmatrix.RepMatrix.copy",
    "RepMatrix",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repmatrix_copy,
)
.borrow_objects();

fn repmatrix_copy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    rep_copy(c, &a.value(0))
}
