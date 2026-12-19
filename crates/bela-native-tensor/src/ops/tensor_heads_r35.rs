//! Source tensor-head factory protocol over the existing canonical producers.
use super::slim_te1_protocol::{call_table, instance};
use crate::context::readers::value_error;
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};

const MODULE: &str = "sympy.tensor.tensor";

pub static HEADS: Op = Op::function(
    "tensor_heads",
    "sympy.tensor.tensor.tensor_heads",
    &[
        pos("s", Ty::Any),
        pos("index_types", Ty::Any),
        opt("symmetry", Ty::Any, Lit::None),
        opt("comm", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    heads,
)
.borrow_objects();
crate::register_ops! { HEADS }

fn heads(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let source = a.value(0);
    if !instance(c, &source, "builtins", "str")? {
        return Err(value_error("expecting a string"));
    }
    let symbols = base::call_global(
        c,
        MODULE,
        "symbols",
        vec![source],
        vec![("seq".into(), Value::Bool(true))],
        |c, args| call_table(c, "symbols", args, vec![("seq".into(), Value::Bool(true))]),
    )?;
    // Source collects all `.name` attributes before constructing any head.
    let iterator = c.host.iterator(&symbols)?;
    let mut names = vec![];
    while let Some(symbol) = c.host.iter_next_object(&iterator)? {
        names.push(attr::get(c, &symbol, "name")?);
    }
    let mut result = vec![];
    for name in names {
        let value = base::call_global(
            c,
            MODULE,
            "TensorHead",
            vec![name, a.value(1), a.value(2), a.value(3)],
            vec![],
            |c, args| {
                let mut positional = vec![Value::str("TensorHead")];
                positional.extend(args);
                call_table(c, "_slim_te1_tens_new", positional, vec![])
            },
        )?;
        result.push(value);
    }
    Ok(if result.len() == 1 {
        result.pop().unwrap()
    } else {
        Value::List(result)
    })
}
