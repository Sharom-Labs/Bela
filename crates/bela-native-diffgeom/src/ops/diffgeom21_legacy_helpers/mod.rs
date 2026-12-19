//! PRIVATE_FUNCTIONS: source CoordSystem._inv_transf and
//! CoordSystem._fill_gaps_in_transformations, retained as live call targets.
#[allow(unused_imports)]
use bela_vector::prelude::*;
use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use bela_core::Error;

pub static COORDSYSTEM_INV_TRANSF: Op = Op::method(
    "CoordSystem._inv_transf",
    "sympy.diffgeom.diffgeom.CoordSystem._inv_transf",
    "CoordSystem",
    &[pos("from_coords", Ty::Any), pos("to_exprs", Ty::Any)],
    Ty::Any,
    inverse,
)
.staticmethod()
.borrow_objects();

fn inverse(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let from = model::matrix_input(c, &a.value(0))?;
    let to = model::matrix_input(c, &a.value(1))?;
    let classes = model::classes();
    let (from, to) =
        bela_diffgeom::Dg::new(c.core, &classes).legacy_inverse(&from.data, &to.data)?;
    Ok(Value::Tuple(vec![column(c, from), column(c, to)]))
}

pub fn column(c: &Ctx<'_>, data: Vec<bela_core::Expr>) -> Value {
    Value::Expr(c.core.matrix_arg(&bela_core::matrix_data::Matrix::new(
        data.len(),
        usize::from(!data.is_empty()),
        data,
    )))
}

pub static COORDSYSTEM_FILL_GAPS_IN_TRANSFORMATIONS: Op = Op::method(
    "CoordSystem._fill_gaps_in_transformations",
    "sympy.diffgeom.diffgeom.CoordSystem._fill_gaps_in_transformations",
    "CoordSystem",
    &[],
    Ty::Any,
    fill,
)
.staticmethod()
.borrow_objects();
fn fill(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Err(Error::NotImplemented(String::new()).into())
}
crate::register_ops! { COORDSYSTEM_INV_TRANSF, COORDSYSTEM_FILL_GAPS_IN_TRANSFORMATIONS }
