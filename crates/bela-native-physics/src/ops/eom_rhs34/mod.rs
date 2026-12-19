//! EOM right-hand-side compositions over existing matrix and object protocols.
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
#[allow(unused_imports)]
use bela_matrix::prelude::*;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;

fn lagrange(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let inverse_method = a.value(1);
    let matrix = attr::get(c, &this, "mass_matrix_full")?;
    let result = if inverse_method.is_none() || c.host.same_object(&inverse_method, &Value::None) {
        // LOAD_METHOD before reading the forcing property.
        let function = attr::get(c, &matrix, "LUsolve")?;
        let forcing = attr::get(c, &this, "forcing_full")?;
        base::construct(c, &function, vec![forcing], vec![])?
    } else {
        let function = attr::get(c, &matrix, "inv")?;
        let inverse = base::construct(
            c,
            &function,
            vec![inverse_method],
            vec![("try_block_diag".into(), Value::Bool(true))],
        )?;
        let forcing = attr::get(c, &this, "forcing_full")?;
        // Native primitive matrices reuse the existing mathematical builders;
        // custom numeric slots still precede that default representation.
        if !c.host.exports_containers() && c.host.matrix(&inverse).is_ok() {
            if let Some(value) = c.host.binary_object("*", &inverse, &forcing)? {
                value
            } else {
                let left = c.host.matrix(&inverse)?;
                if let Ok(right) = c.host.matrix(&forcing) {
                    if left.cols != right.rows {
                        return Err(crate::error::transport(
                            bela_core::matrix_data::MatrixError::Shape(format!(
                                "Matrix size mismatch: ({}, {}) * ({}, {}).",
                                left.rows, left.cols, right.rows, right.cols
                            )),
                        ));
                    }
                    let result = c.core.matrix_multiply(&left, &right, None);
                    c.host.matrix_classof(c.core, &inverse, &forcing, result)?
                } else {
                    let scalar = c.convert(&forcing)?;
                    let result = c.core.matrix_scalar_mul(&left, &scalar, false);
                    c.host.matrix_classof(c.core, &inverse, &inverse, result)?
                }
            }
        } else {
            raw_ops::binary(c, Arith::Mul, &inverse, &forcing)?
        }
    };
    attr::set(c, &this, "_rhs", result)?;
    attr::get(c, &this, "_rhs")
}
fn joints(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let method = attr::get(c, &a.value(0), "method")?;
    let function = attr::get(c, &method, "rhs")?;
    base::construct(
        c,
        &function,
        vec![],
        vec![("inv_method".into(), a.value(1))],
    )
}
pub static LAGRANGE: Op = Op::method(
    "LagrangesMethod.rhs",
    "sympy.physics.mechanics.lagrange.LagrangesMethod.rhs",
    "LagrangesMethod",
    &[
        pos("self", Ty::Any),
        opt("inv_method", Ty::Any, Lit::None),
        varkw("kwargs"),
    ],
    Ty::Any,
    lagrange,
)
.borrow_objects();
pub static JOINTS: Op = Op::method(
    "JointsMethod.rhs",
    "sympy.physics.mechanics.jointsmethod.JointsMethod.rhs",
    "JointsMethod",
    &[pos("self", Ty::Any), opt("inv_method", Ty::Any, Lit::None)],
    Ty::Any,
    joints,
)
.borrow_objects();
crate::register_ops! {LAGRANGE,JOINTS}
