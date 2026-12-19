//! Extension-element read protocols over ordinary live attributes.
//! Scaffolded with just new-op --class ExtensionElement.
use crate::object::{attr, base, compare};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
pub const MODULE: &str = "sympy.polys.agca.extensions";
macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::method(
            concat!("ExtensionElement.", $name),
            concat!("sympy.polys.agca.extensions.ExtensionElement.", $name),
            "ExtensionElement",
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(BOOL, "__bool__", &[pos("f", Ty::Any)], truth);
method!(POS, "__pos__", &[pos("f", Ty::Any)], |_, a| Ok(a.value(0)));
method!(EQ, "__eq__", &[pos("f", Ty::Any), pos("g", Ty::Any)], eq);
method!(
    NE,
    "__ne__",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    |c, a| {
        Ok(Value::Bool(!c.truthy(&rich_eq(
            c,
            &a.value(0),
            &a.value(1),
        )?)?))
    }
);
method!(STR, "__str__", &[pos("f", Ty::Any)], show);
method!(REPR, "__repr__", &[pos("f", Ty::Any)], show);
method!(
    GET_REP,
    "_get_rep",
    &[pos("f", Ty::Any), pos("g", Ty::Any)],
    get_rep
);
pub fn rich_eq(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.rich_compare("==", left, right)
    } else {
        compare::rich_equal(c, left, right)
    }
}
pub fn truth(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, MODULE, "bool", Value::Builtin("bool"))?;
    let rep = attr::get(c, &a.value(0), "rep")?;
    if matches!(function, Value::Builtin("bool")) {
        Ok(Value::Bool(c.truthy(&rep)?))
    } else {
        base::construct(c, &function, vec![rep], vec![])
    }
}
pub fn is_element(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    let function = base::global_value(c, MODULE, "isinstance", Value::Builtin("isinstance"))?;
    let class = base::global_value(
        c,
        MODULE,
        "ExtElem",
        Value::Class("ExtensionElement".into()),
    )?;
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &class)
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), class],
            vec![],
        )?)
    }
}
pub fn eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g) = (a.value(0), a.value(1));
    if !is_element(c, &g)? {
        return Ok(Value::NotImplemented);
    }
    let left = attr::get(c, &f, "rep")?;
    let right = attr::get(c, &g, "rep")?;
    let result = rich_eq(c, &left, &right)?;
    if !c.truthy(&result)? {
        return Ok(result);
    }
    let left = attr::get(c, &f, "ext")?;
    let right = attr::get(c, &g, "ext")?;
    rich_eq(c, &left, &right)
}
pub fn get_rep(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (f, g) = (a.value(0), a.value(1));
    if is_element(c, &g)? {
        let left = attr::get(c, &g, "ext")?;
        let right = attr::get(c, &f, "ext")?;
        return if c.truthy(&rich_eq(c, &left, &right)?)? {
            attr::get(c, &g, "rep")
        } else {
            Ok(Value::None)
        };
    }
    let converted = (|| {
        let extension = attr::get(c, &f, "ext")?;
        let converted = attr::call(c, &extension, "convert", vec![g])?;
        attr::get(c, &converted, "rep")
    })();
    match converted {
        Ok(value) => Ok(value),
        Err(error) => {
            let class = base::global_value(
                c,
                MODULE,
                "CoercionFailed",
                Value::Class("CoercionFailed".into()),
            )?;
            if c.host.exception_matches(&error, &class)? {
                Ok(Value::None)
            } else {
                Err(error)
            }
        }
    }
}
pub fn show(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(c, "sympy.printing.str", "sstr", Value::Builtin("sstr"))?;
    let expression = attr::call(c, &a.value(0), "as_expr", vec![])?;
    if !matches!(function, Value::Builtin("sstr")) {
        return base::construct(c, &function, vec![expression], vec![]);
    }
    let op = crate::find("sstr").expect("shared sstr operation");
    op.run(
        c,
        &crate::bind(op, vec![expression], Vec::<(String, Value)>::new())?,
    )
}
crate::register_ops! { BOOL, POS, EQ, NE, STR, REPR, GET_REP, }
