//! Python-ground-types DFM placeholder, the DomainMatrix constructor dependency.
//! Scaffolded with just new-op --class DFM.
use crate::object::class::ClassSpec;
use crate::op::{Op, Ty, pos, varargs, varkw};
use crate::{Args, Ctx, NativeError, Result, Value};
const MODULE: &str = "sympy.polys.matrices.dfm";
pub static INIT: Op = Op::method(
    "DFM_dummy.__init__",
    "sympy.polys.matrices.dfm.DFM.__init__",
    "DFM_dummy",
    &[varargs("args", Ty::Any), varkw("kwargs")],
    Ty::Any,
    unavailable,
)
.borrow_objects();
pub static SUPPORTS: Op = Op::method(
    "DFM_dummy._supports_domain",
    "sympy.polys.matrices.dfm.DFM._supports_domain",
    "DFM_dummy",
    &[pos("cls", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    |_, _| Ok(Value::Bool(false)),
)
.classmethod()
.borrow_objects();
pub static GET_FUNC: Op = Op::method(
    "DFM_dummy._get_flint_func",
    "sympy.polys.matrices.dfm.DFM._get_flint_func",
    "DFM_dummy",
    &[pos("cls", Ty::Any), pos("domain", Ty::Any)],
    Ty::Any,
    unavailable,
)
.classmethod()
.borrow_objects();
fn unavailable(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    let message = "DFM requires GROUND_TYPES=flint.";
    Err(NativeError::Raised {
        module: MODULE,
        class: "NotImplementedError",
        args: vec![Value::str(message)],
        message: message.into(),
    })
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.matrices.dfm.DFM_dummy",
    name: "DFM_dummy",
    module: MODULE,
    properties: &[],
    methods: &[&INIT, &SUPPORTS, &GET_FUNC],
};
crate::register_classes! { CLASS, }
crate::register_ops! { INIT, SUPPORTS, GET_FUNC, }
