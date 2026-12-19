//! In-place matrix operations on shared engine-owned storage.
use crate::op::{Ty, pos};
use crate::shared::Shared;
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
use bela_core::matrix_data::MatrixStorage;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

fn state(ctx: &Ctx<'_>, value: &Value) -> Result<Shared<MatrixStorage>> {
    ctx.host
        .shared_object(value)?
        .and_then(|o| o.typed::<MatrixStorage>())
        .ok_or_else(|| Error::Type("expected a mutable matrix".into()).into())
}
fn swap(ctx: &Ctx<'_>, a: &Args, rows: bool) -> Result<Value> {
    let state = state(ctx, &a.value(0))?;
    let (length, width) = {
        let m = state
            .lock()
            .map_err(|_| Error::Type("shared matrix state poisoned".into()))?;
        if rows {
            (m.rows, m.cols)
        } else {
            (m.cols, m.rows)
        }
    };
    if width != 0 {
        // SymPy validates j before i, and neither index on an empty axis.
        // Index protocol callbacks run with no storage guard held.
        let j = super::index_keys::index(ctx, &a.value(2), length)?;
        let length = {
            let m = state
                .lock()
                .map_err(|_| Error::Type("shared matrix state poisoned".into()))?;
            if rows { m.rows } else { m.cols }
        };
        let i = super::index_keys::index(ctx, &a.value(1), length)?;
        state
            .lock()
            .map_err(|_| Error::Type("shared matrix state poisoned".into()))?
            .swap_checked(i, j, rows)
            .map_err(|e| Error::Index(e.to_string()))?;
    }
    Ok(Value::None)
}
fn fill(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let state = state(ctx, &a.value(0))?;
    let value = ctx.host.sympify_with(
        ctx.core,
        &a.value(1),
        &crate::SympifyOptions {
            strict: true,
            ..Default::default()
        },
    )?;
    let value = ctx.sympify_expr(&value)?;
    state
        .lock()
        .map_err(|_| Error::Type("shared matrix state poisoned".into()))?
        .fill(value);
    Ok(Value::None)
}
macro_rules! operation {
    ($name:ident, $method:literal, $params:expr, $kernel:expr) => {
        pub static $name: Op = Op::method(
            concat!("MutableRepMatrix.", $method),
            concat!("sympy.matrices.repmatrix.MutableRepMatrix.", $method),
            "MutableRepMatrix",
            $params,
            Ty::Any,
            $kernel,
        );
    };
}
operation!(
    MUTABLE_ROW_SWAP,
    "row_swap",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    |ctx, a| swap(ctx, a, true)
);
operation!(
    MUTABLE_COL_SWAP,
    "col_swap",
    &[pos("self", Ty::Any), pos("i", Ty::Any), pos("j", Ty::Any)],
    |ctx, a| swap(ctx, a, false)
);
operation!(
    MUTABLE_FILL,
    "fill",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    fill
);

pub static MUTABLE_MATRIX: Op = Op::function(
    "_mutable_matrix",
    "sympy_bela._runtime.mutable_matrix",
    &[pos("matrix", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        Ok(Value::Shared(
            Shared::new(
                "MutableDenseMatrix",
                MatrixStorage::new(ctx.host.matrix(&a.value(0))?, true),
            )
            .object(),
        ))
    },
);
pub static SHARED_REFERENCE: Op = Op::function(
    "_shared_reference",
    "sympy_bela._runtime.shared_reference",
    &[pos("object", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        ctx.host
            .shared_object(&a.value(0))?
            .map(Value::Shared)
            .ok_or_else(|| Error::Type("expected a shared object".into()).into())
    },
)
.borrow_objects();
pub static SHARED_IS: Op = Op::function(
    "_shared_is",
    "sympy_bela._runtime.shared_is",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let x = ctx.host.shared_object(&a.value(0))?;
        let y = ctx.host.shared_object(&a.value(1))?;
        Ok(Value::Bool(matches!((x,y), (Some(x),Some(y)) if x.is(&y))))
    },
);
