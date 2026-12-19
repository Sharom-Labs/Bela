//! Scalar norm composition, retaining live source sqrt and receiver dot methods.
use crate::object::{attr, base, callable};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
const HOME: &str = "sympy.physics.vector.vector";
fn magnitude(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    // Source evaluates the outer callable before looking up self.dot.
    let sqrt = base::global_value(c, HOME, "sqrt", Value::Builtin("_physics_vector_sqrt69"))?;
    let this = a.value(0);
    // These are genuine source-compatible dot domains when the method is used
    // unbound; neither requires a nominal physics Vector owner in standalone C.
    let dot = if !c.host.exports_containers() {
        if matches!(&this, Value::Expr(e) if bela_vector::is_vector(e)) {
            callable::bound(this.clone(), &super::vector5::DOT)
        } else if c.host.matrix(&this).is_ok() {
            callable::bound(
                this.clone(),
                crate::find("MatrixBase.dot").expect("registered N17 operation"),
            )
        } else {
            attr::get(c, &this, "dot")?
        }
    } else {
        attr::get(c, &this, "dot")?
    };
    let squared = base::construct(c, &dot, vec![this], vec![])?;
    if matches!(sqrt, Value::Builtin("_physics_vector_sqrt69")) {
        return Ok(Value::Expr(c.core.sqrt(&c.sympify_expr(&squared)?)?));
    }
    base::construct(c, &sqrt, vec![squared], vec![])
}
// The table's Vector.magnitude name already belongs to sympy.vector. Bind
// locally with the source spelling so aliasing does not change TypeError text.
static SOURCE_CALL: Op = Op::method(
    "Vector.magnitude",
    "sympy.physics.vector.vector.Vector.magnitude",
    "PhysicsVector",
    &[pos("self", Ty::Any)],
    Ty::Any,
    magnitude,
);
fn source_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let bound = crate::bind::bind(&SOURCE_CALL, a.varargs.clone(), a.varkw.clone())?;
    magnitude(c, &bound)
}
pub static MAGNITUDE: Op = Op::method(
    "PhysicsVector.magnitude",
    "sympy.physics.vector.vector.Vector.magnitude",
    "PhysicsVector",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    source_call,
)
.published_signature("(self)")
.borrow_objects();
crate::register_ops! {MAGNITUDE}
