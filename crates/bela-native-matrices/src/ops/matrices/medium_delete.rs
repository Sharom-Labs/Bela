//! Axis deletion and source-local shaping hooks over shared storage.
use crate::object::attr;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use num_traits::ToPrimitive;
use bela_core::Error;
use bela_core::matrix_data::MatrixStorage;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static MATRIXBASE_COL_DEL: Op = Op::method(
    "MatrixBase.col_del",
    "sympy.matrices.matrixbase.MatrixBase.col_del",
    "MatrixBase",
    &[pos("self", Ty::Any), pos("col", Ty::Any)],
    Ty::Any,
    |c, a| delete(c, a, false),
)
.borrow_objects();
pub static MATRIXBASE_ROW_DEL: Op = Op::method(
    "MatrixBase.row_del",
    "sympy.matrices.matrixbase.MatrixBase.row_del",
    "MatrixBase",
    &[pos("self", Ty::Any), pos("row", Ty::Any)],
    Ty::Any,
    |c, a| delete(c, a, true),
)
.borrow_objects();

fn dimension(c: &Ctx<'_>, value: &Value, row: bool) -> Result<Value> {
    let (rows, cols) = c.host.matrix_dimensions(value)?;
    Ok(Value::int_u64(if row { rows } else { cols } as u64))
}
fn compare(c: &Ctx<'_>, op: &str, left: &Value, right: &Value) -> Result<bool> {
    c.truthy(&c.host.rich_compare(op, left, right)?)
}
fn delete(c: &Ctx<'_>, a: &Args, row: bool) -> Result<Value> {
    let receiver = a.value(0);
    let mut index = a.value(1);
    let zero = Value::int(0);
    if compare(c, "<", &index, &zero)? {
        let size = dimension(c, &receiver, row)?;
        index = match c.host.inplace_operator("+", &index, &size)? {
            Some(value) => value,
            None => crate::raw_ops::binary(c, crate::Arith::Add, &index, &size)?,
        };
    }
    if !compare(c, "<=", &zero, &index)?
        || !compare(c, "<", &index, &dimension(c, &receiver, row)?)?
    {
        let axis = if row { "Row" } else { "Column" };
        return Err(Error::Index(format!(
            "{axis} {} is out of range.",
            c.host.to_str(&index)?
        ))
        .into());
    }
    let slot = if row {
        "_eval_row_del"
    } else {
        "_eval_col_del"
    };
    if c.host.overrides(&receiver, slot) {
        return attr::call(c, &receiver, slot, vec![index]);
    }
    // SDK/Python descriptor identity selects the native default hook. Only
    // genuine user overrides invoke a runtime callable, never default math.
    if let Some(method) = c.host.optional_attribute(&receiver, slot)? {
        let name = if let Some((_, operation)) = crate::object::callable::of(&method) {
            operation.name.to_owned()
        } else {
            c.host.to_str(&c.host.get_attr(&method, "__qualname__")?)?
        };
        match (row, name.as_str()) {
            (false, "MatrixBase._eval_col_del" | "MatrixRequired._eval_col_del")
            | (true, "MatrixBase._eval_row_del" | "MatrixRequired._eval_row_del") => {
                return erase(c, &receiver, &index, false, row);
            }
            (false, "MutableRepMatrix._eval_col_del")
            | (true, "MutableRepMatrix._eval_row_del") => {
                return erase(c, &receiver, &index, true, row);
            }
            _ => return c.host.call(&method, vec![index]),
        }
    }
    let mutable = c
        .host
        .shared_object(&receiver)?
        .and_then(|s| s.typed::<MatrixStorage>())
        .is_some();
    erase(c, &receiver, &index, mutable, row)
}

fn erase(c: &Ctx<'_>, receiver: &Value, index: &Value, mutable: bool, row: bool) -> Result<Value> {
    if !mutable {
        let matrix = c.host.matrix(receiver)?;
        let size = if row { matrix.rows } else { matrix.cols };
        let new_size = size.checked_sub(1).ok_or_else(|| {
            Error::InvalidArgument("matrix dimensions must be nonnegative".into())
        })?;
        let (rows, cols) = if row {
            (new_size, matrix.cols)
        } else {
            (matrix.rows, new_size)
        };
        let mut data = Vec::with_capacity(rows * cols);
        // _new's entry callback receives symbolic Integer indices. It compares
        // rather than indexing by the selector, so numeric fractions work too.
        for i in 0..rows {
            for j in 0..cols {
                let coordinate = if row { i } else { j };
                let symbolic = Value::Expr(c.core.integer(coordinate as i64));
                let source = if compare(c, "<", &symbolic, index)? {
                    coordinate
                } else {
                    coordinate + 1
                };
                data.push(
                    if row {
                        matrix.get(source, j)
                    } else {
                        matrix.get(i, source)
                    }
                    .clone(),
                );
            }
        }
        return Ok(super::same(bela_core::matrix_data::Matrix::new(
            rows, cols, data,
        )));
    }
    if !c.host.supports_index(index)? {
        return Err(Error::Type(
            "slice indices must be integers or None or have an __index__ method".into(),
        )
        .into());
    }
    let integer = c.host.index_integer(index)?;
    let index = integer.to_big().to_usize().ok_or_else(|| {
        Error::Overflow(
            if integer < 0.into() {
                "can't convert negative int to unsigned"
            } else {
                "int too big to convert"
            }
            .into(),
        )
    })?;
    let state = c
        .host
        .shared_object(receiver)?
        .and_then(|s| s.typed::<MatrixStorage>())
        .ok_or_else(|| Error::Type("expected a mutable matrix".into()))?;
    let mut matrix = state
        .lock()
        .map_err(|_| Error::Runtime("shared matrix state poisoned".into()))?;
    if index >= if row { matrix.rows } else { matrix.cols } {
        return Err(Error::Index(format!(
            "{} index out of range",
            if row { "row" } else { "column" }
        ))
        .into());
    }
    matrix.delete(index, row)?;
    Ok(Value::None)
}

macro_rules! hook {
    ($id:ident, $owner:literal, $home:literal, $parameter:literal, $mutable:literal) => {
        pub static $id: Op = Op::method(
            concat!($owner, "._eval_", $parameter, "_del"),
            $home,
            $owner,
            &[pos("self", Ty::Any), pos($parameter, Ty::Any)],
            Ty::Any,
            |c, a| erase(c, &a.value(0), &a.value(1), $mutable, $parameter == "row"),
        )
        .borrow_objects();
    };
}
hook!(
    BASE_EVAL_COL_DEL,
    "MatrixBase",
    "sympy.matrices.matrixbase.MatrixBase._eval_col_del",
    "col",
    false
);
hook!(
    MUTABLE_EVAL_COL_DEL,
    "MutableRepMatrix",
    "sympy.matrices.repmatrix.MutableRepMatrix._eval_col_del",
    "col",
    true
);
hook!(
    COMMON_EVAL_COL_DEL,
    "MatrixRequired",
    "sympy.matrices.common.MatrixShaping._eval_col_del",
    "col",
    false
);
hook!(
    BASE_EVAL_ROW_DEL,
    "MatrixBase",
    "sympy.matrices.matrixbase.MatrixBase._eval_row_del",
    "row",
    false
);
hook!(
    MUTABLE_EVAL_ROW_DEL,
    "MutableRepMatrix",
    "sympy.matrices.repmatrix.MutableRepMatrix._eval_row_del",
    "row",
    true
);
hook!(
    COMMON_EVAL_ROW_DEL,
    "MatrixRequired",
    "sympy.matrices.common.MatrixShaping._eval_row_del",
    "row",
    false
);

crate::register_ops! {
    MATRIXBASE_COL_DEL, BASE_EVAL_COL_DEL, MUTABLE_EVAL_COL_DEL, COMMON_EVAL_COL_DEL,
    MATRIXBASE_ROW_DEL, BASE_EVAL_ROW_DEL, MUTABLE_EVAL_ROW_DEL, COMMON_EVAL_ROW_DEL,
}
