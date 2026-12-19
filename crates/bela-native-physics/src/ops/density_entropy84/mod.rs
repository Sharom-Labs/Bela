//! Density's live entropy composition, using the existing Rust spectral math.
use crate::object::base;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
#[allow(unused_imports)]
use bela_physics::prelude::*;
fn density_entropy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::call_global(
        c,
        "sympy.physics.quantum.density",
        "entropy",
        vec![a.value(0)],
        vec![],
        |c, args| {
            let value = &args[0];
            let expression = if c
                .host
                .instance_of(value, &Value::Class("MutableDenseMatrix".into()))?
            {
                bela_core::matrix_node::from_matrix(c.core, &c.host.matrix(value)?)
            } else if c.host.instance_of(value, &Value::Class("Density".into()))? {
                c.sympify_expr(value)?
            } else {
                return Err(bela_core::Error::InvalidArgument(
                    "numpy.ndarray, scipy.sparse or SymPy matrix expected".into(),
                )
                .into());
            };
            Ok(Value::Expr(c.core.density_entropy(&expression)?))
        },
    )
}
pub static DENSITY_ENTROPY: Op = Op::method(
    "Density.entropy",
    "sympy.physics.quantum.density.Density.entropy",
    "Density",
    &[pos("self", Ty::Any)],
    Ty::Any,
    density_entropy,
)
.borrow_objects();
crate::register_ops! { DENSITY_ENTROPY }
