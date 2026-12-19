//! DomainMatrix construction through live representation constructors.
//! Scaffolded with just new-op --class DomainMatrix.
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Args, Ctx, NativeError, Result, Value};
pub const MODULE: &str = "sympy.polys.matrices.domainmatrix";
pub static NEW: Op = Op::method(
    "DomainMatrix.__new__",
    "sympy.polys.matrices.domainmatrix.DomainMatrix.__new__",
    "DomainMatrix",
    &[
        pos("cls", Ty::Any),
        pos("rows", Ty::Any),
        pos("shape", Ty::Any),
        pos("domain", Ty::Any),
        kwonly("fmt", Ty::Any, Lit::None),
    ],
    Ty::Any,
    construct,
)
.staticmethod()
.borrow_objects();
pub fn global(c: &Ctx<'_>, name: &str, fallback: Value) -> Result<Value> {
    base::global_value(c, MODULE, name, fallback)
}
pub fn instance_builtin(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let function = global(c, "isinstance", Value::Builtin("isinstance"))?;
    let classes = builtin(c, name)?;
    if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(value, &classes)
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![value.clone(), classes],
            vec![],
        )?)
    }
}
pub fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    match global(c, name, Value::Builtin(name))? {
        Value::Builtin(name) => Ok(Value::Class(name.into())),
        value => Ok(value),
    }
}
pub fn error(class: &'static str, message: &str) -> NativeError {
    NativeError::Raised {
        module: MODULE,
        class,
        args: vec![Value::str(message)],
        message: message.into(),
    }
}
pub fn equal(c: &Ctx<'_>, left: &Value, right: &str) -> Result<bool> {
    let value = if c.host.exports_containers() {
        c.host.rich_compare("==", left, &Value::str(right))?
    } else {
        crate::object::compare::rich_equal(c, left, &Value::str(right))?
    };
    c.truthy(&value)
}
pub fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let rows = a.value(1);
    // LOAD_GLOBAL isinstance precedes the evaluation of its class tuple.
    let function = global(c, "isinstance", Value::Builtin("isinstance"))?;
    let classes = Value::Tuple(vec![
        global(c, "DDM", Value::Class("DDM".into()))?,
        global(c, "SDM", Value::Class("SDM".into()))?,
        global(
            c,
            "DFM",
            Value::ClassIdentity(crate::ops::polys_dfm_protocol76::CLASS.identity()),
        )?,
    ]);
    let is_rep = if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(&rows, &classes)?
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![rows.clone(), classes],
            vec![],
        )?)?
    };
    if is_rep {
        return Err(error(
            "TypeError",
            "Use from_rep to initialise from SDM/DDM",
        ));
    }
    let function = global(c, "isinstance", Value::Builtin("isinstance"))?;
    let list = builtin(c, "list")?;
    let is_list = if matches!(function, Value::Builtin("isinstance")) {
        c.host.instance_of(&rows, &list)?
    } else {
        c.truthy(&base::construct(
            c,
            &function,
            vec![rows.clone(), list],
            vec![],
        )?)?
    };
    let name = if is_list {
        "DDM"
    } else if instance_builtin(c, &rows, "dict")? {
        "SDM"
    } else {
        return Err(error(
            "TypeError",
            "Input should be list-of-lists or dict-of-dicts",
        ));
    };
    let class = global(c, name, Value::Class(name.into()))?;
    let mut rep = base::construct(c, &class, vec![rows, a.value(2), a.value(3)], vec![])?;
    let fmt = a.value(4);
    if !(fmt.is_none() || c.host.same_object(&fmt, &Value::None)) {
        rep = if equal(c, &fmt, "sparse")? {
            attr::call(c, &rep, "to_sdm", vec![])?
        } else if equal(c, &fmt, "dense")? {
            attr::call(c, &rep, "to_ddm", vec![])?
        } else {
            return Err(error("ValueError", "fmt should be 'sparse' or 'dense'"));
        };
    }
    if equal(c, &attr::get(c, &rep, "fmt")?, "dense")? {
        let dfm = global(
            c,
            "DFM",
            Value::ClassIdentity(crate::ops::polys_dfm_protocol76::CLASS.identity()),
        )?;
        if c.truthy(&attr::call(c, &dfm, "_supports_domain", vec![a.value(3)])?)? {
            rep = attr::call(c, &rep, "to_dfm", vec![])?;
        }
    }
    let cls = match a.value(0) {
        Value::Str(name) if !c.host.exports_containers() => Value::Class(name),
        value => value,
    };
    attr::call(c, &cls, "from_rep", vec![rep])
}
crate::register_ops! { NEW, }
