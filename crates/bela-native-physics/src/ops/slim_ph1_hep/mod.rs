//! Compatibility transport for the remaining HEP helper caller. Public matrix
//! functions already use physics_closed; do not duplicate their mathematics.
use super::slim_ph1_protocol::*;
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
pub static HEP: Op = Op::function(
    "_slim_ph1_hep",
    "sympy_bela._runtime._slim_ph1_hep",
    &[pos("name", Ty::Any), pos("args", Ty::Any)],
    Ty::Any,
    run,
)
.borrow_objects();
crate::register_ops! {HEP}
fn run(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = text(c, &a.value(0))?;
    let args = list(c, &a.value(1))?;
    if name == "_simplify_single_line" {
        use bela_physics::hep::{Dirac, Gamma};
        use bela_physics::prelude::*;
        let argument = |i| {
            args.get(i)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))
        };
        let expression = c.basic(argument(0)?)?;
        let gamma = c.basic(argument(1)?)?;
        let lorentz = c.basic(argument(2)?)?;
        let result = c.core.hep_simplify_single_line(
            &expression,
            Dirac {
                gamma: &gamma,
                lorentz: &lorentz,
            },
        )?;
        return Ok(match result {
            Gamma::Expr(e) => Value::Expr(e),
            Gamma::Matrix(m) => matrix_owner::values::from_arc(std::sync::Arc::new((
                m,
                crate::MatrixClass::MutableDense,
            ))),
        });
    }
    if name == "minkowski_tensor" {
        return Ok(Value::Expr(bela_core::matrix_node::from_matrix(
            c.core,
            &bela_physics::hep::physical_matrices::minkowski(c.core),
        )));
    }
    if matches!(name.as_str(), "msigma" | "mgamma" | "pat_matrix") {
        let result = table(c, &name, args, vec![])?;
        return Ok(Value::Expr(c.convert(&result)?));
    }
    Err(Error::InvalidArgument(name).into())
}
