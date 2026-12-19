//! The function-valued Wigner3j (distinct from quantum.cg.Wigner3j).
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, Result, Value};
const HOME: &str = "sympy.physics.wigner";
fn doit(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let args = attr::get(c, &this, "args")?;
    let iterator = c.host.iterator(&args)?;
    while let Some(obj) = c.host.next_object(&iterator)? {
        if !c.truthy(&attr::get(c, &obj, "is_number")?)? {
            return Ok(this);
        }
    }
    let function = base::global_value(c, HOME, "wigner_3j", Value::Builtin("wigner_3j"))?;
    let args = attr::get(c, &this, "args")?;
    let args = base::star_items(c, &function, &args)?;
    if c.host.is_builtin(&function, "wigner_3j") {
        let op = crate::find("wigner_3j").expect("shared Wigner function");
        return op.run(
            c,
            &crate::bind::bind(op, args, Vec::<(String, Value)>::new())?,
        );
    }
    base::construct(c, &function, args, vec![])
}
// The short Wigner3j name already belongs to quantum.cg. Keep source diagnostics.
static SOURCE_CALL: Op = Op::method(
    "Wigner3j.doit",
    "sympy.physics.wigner.Wigner3j.doit",
    "Wigner3jFn",
    &[pos("self", Ty::Any), varkw("hints")],
    Ty::Any,
    doit,
);
fn source_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let bound = crate::bind::bind(&SOURCE_CALL, a.varargs.clone(), a.varkw.clone())?;
    doit(c, &bound)
}
pub static WIGNER3J_DOIT: Op = Op::method(
    "Wigner3jFn.doit",
    "sympy.physics.wigner.Wigner3j.doit",
    "Wigner3jFn",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    source_call,
)
.published_signature("(self, **hints)")
.borrow_objects();
crate::register_ops! { WIGNER3J_DOIT }
