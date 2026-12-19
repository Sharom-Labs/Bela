//! Mutable assumptions-context set insertion with source superclass dispatch.
use crate::object::{attr, base, class::ClassSpec};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static CONTEXT: ClassSpec = ClassSpec {
    key: "sympy.assumptions.assume.AssumptionsContext",
    name: "AssumptionsContext",
    module: "sympy.assumptions.assume",
    properties: &[],
    methods: &[&ADD],
};
crate::register_classes! { CONTEXT, }
pub static ADD: Op = Op::method(
    "AssumptionsContext.add",
    "sympy.assumptions.assume.AssumptionsContext.add",
    "AssumptionsContext",
    &[pos("self", Ty::Any), varargs("assumptions", Ty::Any)],
    Ty::Any,
    add,
)
.borrow_objects();
crate::register_ops! { ADD, }
fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for assumption in &a.varargs {
        let constructor = base::global_value(c, CONTEXT.module, "super", Value::Builtin("super"))?;
        let builtin = base::global_value(c, "builtins", "super", Value::Builtin("super"))?;
        if !c.host.same_object(&constructor, &builtin) {
            let proxy = base::construct(c, &constructor, vec![], vec![])?;
            attr::call(c, &proxy, "add", vec![assumption.clone()])?;
            continue;
        }
        base::call_super(
            c,
            &a.value(0),
            base::Base::Native(&CONTEXT),
            "add",
            vec![assumption.clone()],
            vec![],
        )?;
    }
    Ok(Value::None)
}
