//! Nonzero structure rendering, preserving per-cell equality and str hooks.
use crate::object::{attr, compare, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

pub static MATRIXBASE_PRINT_NONZERO: Op = Op::method(
    "MatrixBase.print_nonzero",
    "sympy.matrices.matrixbase.MatrixBase.print_nonzero",
    "MatrixBase",
    &[pos("self", Ty::Any), opt("symb", Ty::Any, Lit::Str("X"))],
    Ty::Any,
    print_nonzero,
)
.borrow_objects();
crate::register_ops! { MATRIXBASE_PRINT_NONZERO, }

fn print_nonzero(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let symbol = a.value(1);
    let native = !c.host.exports_containers()
        && (matrix_owner::get(&(&this)).is_some()
            || matches!(&this, Value::Expr(e) if bela_matrices::expressions::is_explicit(e))
            || matches!(&this, Value::Shared(o) if o.typed::<bela_core::matrix_data::MatrixStorage>().is_some()));
    let rows = if native {
        c.host.matrix_dimensions(&this)?.0 as i64
    } else {
        c.index(&attr::get(c, &this, "rows")?, "rows")?
    };
    let mut lines = Vec::new();
    for row in 0..rows {
        c.host.check_runtime_signals()?;
        let cols = if native {
            c.host.matrix_dimensions(&this)?.1 as i64
        } else {
            c.index(&attr::get(c, &this, "cols")?, "cols")?
        };
        let mut line = String::from("[");
        for col in 0..cols {
            let cell = if native {
                let matrix = c.host.matrix(&this)?;
                if row as usize >= matrix.rows || col as usize >= matrix.cols {
                    return Err(bela_core::matrix_data::MatrixError::Index(
                        "Index out of range".into(),
                    )
                    .into());
                }
                Value::Expr(matrix.get(row as usize, col as usize).clone())
            } else {
                slot::get_item(
                    c,
                    &this,
                    &Value::Tuple(vec![Value::Int(row.into()), Value::Int(col.into())]),
                )?
            };
            if compare::equal(c, &cell, &Value::Int(0.into()))? {
                line.push(' ');
            } else {
                line.push_str(&c.host.to_str(&symbol)?);
            }
        }
        line.push(']');
        lines.push(line);
    }
    c.host.print_line(&lines.join("\n"))?;
    Ok(Value::None)
}
