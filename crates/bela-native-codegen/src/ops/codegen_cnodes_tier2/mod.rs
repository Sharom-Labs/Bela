//! C size/alignment expressions use the existing checked AST constructors.
use crate::object::base;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static SIZEOF: Op = Op::function(
    "sizeof",
    "sympy.codegen.cnodes.sizeof",
    &[pos("arg", Ty::Any)],
    Ty::Any,
    size_call,
)
.borrow_objects();
pub static ALIGNOF: Op = Op::function(
    "alignof",
    "sympy.codegen.cnodes.alignof",
    &[pos("arg", Ty::Any)],
    Ty::Any,
    size_call,
)
.borrow_objects();

fn construct(c: &Ctx<'_>, class: &'static str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let constructor =
            base::global_value(c, "sympy.codegen.cnodes", class, Value::Class(class.into()))?;
        c.host.call_kw_preserving(&constructor, args, vec![])
    } else {
        c.host.call_kw_preserving(
            &Value::Builtin("_codegen_new"),
            vec![Value::str(class), Value::List(args)],
            vec![],
        )
    }
}

fn size_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let arg = a.value(0);
    let arg = if c.host.instance_of(&arg, &Value::Class("str".into()))? {
        construct(c, "String", vec![arg])?
    } else {
        arg
    };
    construct(
        c,
        "FunctionCall",
        vec![Value::str(a.op.name), Value::List(vec![arg])],
    )
}

crate::register_ops! { SIZEOF, ALIGNOF, }
