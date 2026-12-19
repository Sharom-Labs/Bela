//! CSE's ordinary, caller-owned unevaluated call wrapper.
use crate::object::class::{ClassSpec, Property};
use crate::object::{attr, base, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

crate::register_ops! {
    UNEVALUATED_DUNDER_INIT, UNEVALUATED_DUNDER_STR,
    UNEVALUATED_DUNDER_REPR, UNEVALUATED_AS_UNEVALUATED_BASIC,
}
crate::register_classes! { UNEVALUATED, }

pub static UNEVALUATED: ClassSpec = ClassSpec {
    key: "sympy.simplify.cse_main.Unevaluated",
    name: "Unevaluated",
    module: "sympy.simplify.cse_main",
    methods: &[
        &UNEVALUATED_DUNDER_INIT,
        &UNEVALUATED_DUNDER_STR,
        &UNEVALUATED_DUNDER_REPR,
        &UNEVALUATED_AS_UNEVALUATED_BASIC,
    ],
    properties: &[Property {
        name: "free_symbols",
        get: free_symbols,
        set: None,
    }],
};

pub static UNEVALUATED_DUNDER_INIT: Op = Op::method(
    "Unevaluated.__init__",
    "sympy.simplify.cse_main.Unevaluated.__init__",
    "Unevaluated",
    &[
        pos("self", Ty::Any),
        pos("func", Ty::Any),
        pos("args", Ty::Any),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
pub static UNEVALUATED_DUNDER_STR: Op = Op::method(
    "Unevaluated.__str__",
    "sympy.simplify.cse_main.Unevaluated.__str__",
    "Unevaluated",
    &[pos("self", Ty::Any)],
    Ty::Any,
    display,
)
.borrow_objects();
pub static UNEVALUATED_DUNDER_REPR: Op = Op::method(
    "Unevaluated.__repr__",
    "sympy.simplify.cse_main.Unevaluated.__repr__",
    "Unevaluated",
    &[pos("self", Ty::Any)],
    Ty::Any,
    display,
)
.borrow_objects();
pub static UNEVALUATED_AS_UNEVALUATED_BASIC: Op = Op::method(
    "Unevaluated.as_unevaluated_basic",
    "sympy.simplify.cse_main.Unevaluated.as_unevaluated_basic",
    "Unevaluated",
    &[pos("self", Ty::Any)],
    Ty::Any,
    as_basic,
)
.borrow_objects();

pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(c, &a.value(0), "func", a.value(1))?;
    attr::set(c, &a.value(0), "args", a.value(2))?;
    Ok(Value::None)
}

pub fn display(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let func = attr::get(c, &this, "func")?;
    let args = iter::of(c, &attr::get(c, &this, "args")?)?;
    let mut strings = vec![];
    while let Some(arg) = c.host.next_object(&args)? {
        strings.push(c.host.to_str(&arg)?);
    }
    Ok(Value::str(&format!(
        "Uneval<{}>({})",
        c.host.format_object(&func)?,
        strings.join(", ")
    )))
}

pub fn as_basic(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let func = attr::get(c, &this, "func")?;
    let args = attr::get(c, &this, "args")?;
    let kwargs = Value::Dict(vec![(Value::str("evaluate"), Value::Bool(false))]);
    if let Some(result) = c.host.call_expanded(&func, vec![], &args, &kwargs)? {
        return Ok(result);
    }
    let func = c
        .host
        .function_reference(&func)?
        .map(Value::Function)
        .unwrap_or(func);
    let mut values = vec![func.clone()];
    values.extend(base::star_items(c, &func, &args)?);
    let invoke = &super::class_identity7::INVOKE;
    invoke.run(
        c,
        &crate::bind(invoke, values, [("evaluate", Value::Bool(false))])?,
    )
}

pub fn free_symbols(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let empty = Value::Shared(set::new(c, set::Flavor::Set)?.object());
    let args = iter::of(c, &attr::get(c, this, "args")?)?;
    let mut symbols = vec![];
    while let Some(arg) = c.host.next_object(&args)? {
        symbols.push(attr::get(c, &arg, "free_symbols")?);
    }
    attr::call(c, &empty, "union", symbols)
}
