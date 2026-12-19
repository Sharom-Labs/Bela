//! Tuple algorithms. Runtime constructors supply only their representation
//! adapter; standalone callers get fresh, engine-owned Basic-backed tuples.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, NodeKind, Shape},
    instance, iter, slot,
};
use crate::op::{Lit, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{Args, Ctx, Op, Result, Value};
use bela_core::Error;
crate::register_classes! { TUPLE, }
crate::register_shapes! { TUPLE_SHAPE, }
crate::register_node_kinds! { TUPLE_KIND, }
crate::register_ops! { NEW, GETITEM, ADD, EQ, MUL, HASH, STR, LEN, ITER, CONTAINS, COUNT, NE, LT, LE, RADD, RMUL, WRAPPED_CALL, }
// A distinct receiver keeps the existing Python Tuple representation adapters
// (fresh wrapper allocation, foreign raw objects and function-class codecs).
pub static TUPLE: ClassSpec = ClassSpec {
    key: "sympy.core.containers._NativeTupleCarrier",
    name: "_NativeTupleCarrier",
    module: "sympy.core.containers",
    properties: &[],
    methods: &[
        &NEW, &GETITEM, &ADD, &EQ, &MUL, &HASH, &STR, &LEN, &ITER, &CONTAINS, &COUNT, &NE, &LT,
        &LE, &RADD, &RMUL,
    ],
};
pub static TUPLE_SHAPE: Shape = Shape {
    class: &TUPLE,
    mro: &[],
    layout: Layout::Dict,
};
pub static TUPLE_KIND: NodeKind = NodeKind {
    class: &TUPLE,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
macro_rules! method {
    ($id:ident, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            concat!("Tuple.", $name),
            concat!("sympy_bela._runtime.co2.core.containers.Tuple.", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(
    NEW,
    "__new__",
    &[
        pos("cls", Ty::Any),
        varargs("args", Ty::Any),
        kwonly("sympify", Ty::Any, Lit::Bool(true)),
        varkw("kwargs")
    ],
    new
);
method!(
    GETITEM,
    "__getitem__",
    &[
        pos("self", Ty::Any),
        pos("i", Ty::Any),
        kwonly("_build", Ty::Any, Lit::None)
    ],
    |c, a| {
        let args = attr::get(c, &a.value(0), "args")?;
        let slice = c
            .host
            .module_value("builtins", "slice", Value::Builtin("slice"))?;
        let is_slice = c.host.instance_of(&a.value(1), &slice)?;
        let result = slot::get_item(c, &args, &a.value(1))?;
        if is_slice {
            build(c, items(c, &result)?, &a.value(2))
        } else {
            Ok(result)
        }
    }
);
method!(
    ADD,
    "__add__",
    &[
        pos("self", Ty::Any),
        pos("other", Ty::Any),
        opt("reflected", Ty::Any, Lit::Bool(false)),
        kwonly("_build", Ty::Any, Lit::None)
    ],
    |c, a| {
        let other = a.value(1);
        let class = c.host.module_value(
            "sympy.core.containers",
            "Tuple",
            Value::ClassIdentity(TUPLE.identity()),
        )?;
        let theirs = if c.host.instance_of(&other, &class)? {
            attr::get(c, &other, "args")?
        } else if c.host.instance_of(&other, &Value::Class("tuple".into()))? {
            other
        } else {
            return Ok(Value::NotImplemented);
        };
        let ours = attr::get(c, &a.value(0), "args")?;
        let (first, second) = if c.host.strict_bool(&a.value(2), "reflected")? {
            (theirs, ours)
        } else {
            (ours, theirs)
        };
        let mut values = Vec::new();
        for sequence in [first, second] {
            let it = iter::of(c, &sequence)?;
            while let Some(v) = c.host.next_object(&it)? {
                values.push(c.host.sympify(c.core, &v)?);
            }
        }
        build(c, values, &a.value(3))
    }
);
method!(
    EQ,
    "__eq__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    |c, a| {
        let basic =
            c.host
                .module_value("sympy.core.basic", "Basic", Value::Class("Basic".into()))?;
        if c.host.instance_of(&a.value(1), &basic)? {
            if c.host.exports_containers() {
                return base::call_on_class(
                    c,
                    base::Base::Named("sympy_bela._sympy_bela", "Base"),
                    "__eq__",
                    vec![a.value(0), a.value(1)],
                    vec![],
                );
            }
            let (left, right) = (c.convert(&a.value(0))?, c.convert(&a.value(1))?);
            // Raw values are compared by the general tuple protocol, not stand-ins.
            if let Some(state) = instance::of(&a.value(1))
                && instance::spec(&state)?.key == TUPLE.key
            {
                return c.host.rich_compare(
                    "==",
                    &attr::get(c, &a.value(0), "args")?,
                    &attr::get(c, &a.value(1), "args")?,
                );
            }
            return Ok(Value::Bool(left == right));
        }
        c.host
            .rich_compare("==", &attr::get(c, &a.value(0), "args")?, &a.value(1))
    }
);
method!(
    MUL,
    "__mul__",
    &[pos("self", Ty::Any), pos("n", Ty::Any)],
    |c, a| {
        let value = a.value(0);
        let n = a.value(1);
        let as_int = c
            .host
            .module_value("sympy.ntheory", "as_int", Value::Builtin("as_int"))?;
        let converted = if c.host.exports_containers() {
            c.host.call_object(&as_int, vec![n.clone()])
        } else {
            c.index(&n, "n").map(Value::int)
        };
        let count = match converted {
            Ok(count) => count,
            Err(e) if c.host.is_value_error(&e) => {
                let class = c.host.class_of(&n)?;
                return Err(Error::Type(format!(
                    "Can't multiply sequence by non-integer of type '{}'",
                    c.host.to_str(&class)?
                ))
                .into());
            }
            Err(e) => return Err(e),
        };
        let repeated =
            super::slim_co2_assumptions::binary(c, "*", &attr::get(c, &value, "args")?, &count)?;
        if !c.host.exports_containers() {
            return build(c, items(c, &repeated)?, &Value::None);
        }
        c.host
            .call_object(&attr::get(c, &value, "func")?, items(c, &repeated)?)
    }
);
method!(HASH, "__hash__", &[pos("self", Ty::Any)], |c, a| Ok(
    Value::int(c.host.hash_value(&attr::get(c, &a.value(0), "args")?)?)
));
method!(STR, "__str__", &[pos("self", Ty::Any)], |c, a| Ok(
    Value::str(&c.host.to_str(&attr::get(c, &a.value(0), "args")?)?)
));
pub static WRAPPED_CALL: Op = Op::function(
    "_core_wrap_tuples_call",
    "sympy_bela._runtime.co2.core.containers.tuple_wrapper",
    &[
        pos("method", Ty::Any),
        varargs("args", Ty::Any),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let class = c.host.module_value(
            "sympy.core.containers",
            "Tuple",
            Value::ClassIdentity(TUPLE.identity()),
        )?;
        let mut args = Vec::new();
        for value in &a.varargs {
            args.push(
                if c.host.instance_of(value, &Value::Class("tuple".into()))? {
                    c.host.call_object(&class, c.host.tuple_items(value)?)?
                } else {
                    value.clone()
                },
            );
        }
        c.host
            .call_kw_preserving(&a.value(0), args, a.varkw.clone())
    },
)
.borrow_objects();
/// Data-only projection into the retained frontend Tuple constructor. No
/// public Tuple methods or allocation/cache policy are installed or replaced.
pub fn exported_tuple(object: &crate::shared::SharedObject) -> Result<Option<Vec<Value>>> {
    let value = Value::Shared(object.clone());
    let Some(state) = instance::of(&value) else {
        return Ok(None);
    };
    if instance::spec(&state)?.key != TUPLE.key {
        return Ok(None);
    }
    instance::raw_args(&state)
}
pub fn runtime_tuple(c: &Ctx<'_>, values: Vec<Value>) -> Result<Value> {
    let class = c.host.module_value(
        "sympy.core.containers",
        "Tuple",
        Value::ClassIdentity(TUPLE.identity()),
    )?;
    c.host
        .call_kw_preserving(&class, values, vec![("sympify".into(), Value::Bool(false))])
}
fn build(c: &Ctx<'_>, values: Vec<Value>, adapter: &Value) -> Result<Value> {
    if !nil(c, &adapter) {
        return c.host.call_object(adapter, values);
    }
    let exprs = values
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    let node = c.core.tuple(&exprs)?;
    Ok(Value::Shared(
        instance::new_basic_raw(&TUPLE, TUPLE.identity(), node, Some(values)).object(),
    ))
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let class = if !c.host.exports_containers()
        && matches!(a.value(0), Value::Class(ref name) if name.as_ref() == "Tuple")
    {
        TUPLE.identity()
    } else {
        c.host.class_identity(&a.value(0))?
    };
    let keep = !c.truthy(&a.value(2))?;
    let mut values = Vec::new();
    let mut exprs = Vec::new();
    for value in &a.varargs {
        let value = if keep {
            value.clone()
        } else {
            c.host.sympify(c.core, value)?
        };
        let expr = match &value {
            Value::Function(function) => bela_core::raw::function_class(c.core, function),
            Value::Str(text) if keep => bela_core::raw::raw_str(c.core, text),
            _ => match c.host.basic_expr(&value)? {
                Some(expr) => expr,
                None if keep || matches!(&value, Value::List(_)) => {
                    c.core.symbol("_raw_tuple_item")
                }
                None => c.convert(&value)?,
            },
        };
        values.push(value);
        exprs.push(expr);
    }
    Ok(Value::Shared(
        instance::new_basic_raw(&TUPLE, class, c.core.tuple(&exprs)?, Some(values)).object(),
    ))
}
method!(LEN, "__len__", &[pos("self", Ty::Any)], |c, a| Ok(
    Value::int_u64(slot::len(c, &attr::get(c, &a.value(0), "args")?)? as u64)
));
method!(ITER, "__iter__", &[pos("self", Ty::Any)], |c, a| iter::of(
    c,
    &attr::get(c, &a.value(0), "args")?
));
method!(
    CONTAINS,
    "__contains__",
    &[pos("self", Ty::Any), pos("item", Ty::Any)],
    |c, a| Ok(Value::Bool(slot::contains(
        c,
        &attr::get(c, &a.value(0), "args")?,
        &a.value(1)
    )?))
);
method!(
    COUNT,
    "count",
    &[pos("self", Ty::Any), pos("value", Ty::Any)],
    |c, a| {
        let args = attr::get(c, &a.value(0), "args")?;
        if !c.host.exports_containers() {
            let mut count = 0;
            for value in items(c, &args)? {
                if c.host.same_object(&value, &a.value(1)) || c.host.eq(&value, &a.value(1))? {
                    count += 1;
                }
            }
            return Ok(Value::int(count));
        }
        attr::call(c, &args, "count", vec![a.value(1)])
    }
);
method!(
    NE,
    "__ne__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    |c, a| {
        let args = crate::bind(
            &EQ,
            vec![a.value(0), a.value(1)],
            std::iter::empty::<(&str, Value)>(),
        )?;
        Ok(Value::Bool(!c.truthy(&EQ.run(c, &args)?)?))
    }
);
macro_rules! ordered_compare {
    ($id:ident, $name:literal, $op:literal) => {
        method!(
            $id,
            $name,
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            |c, a| {
                let result = c.host.rich_compare(
                    $op,
                    &attr::get(c, &a.value(0), "args")?,
                    &attr::get(c, &a.value(1), "args")?,
                )?;
                c.host.sympify(c.core, &result)
            }
        );
    };
}
ordered_compare!(LT, "__lt__", "<");
ordered_compare!(LE, "__le__", "<=");
method!(
    RADD,
    "__radd__",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    |c, a| {
        let args = crate::bind(
            &ADD,
            vec![a.value(0), a.value(1), Value::Bool(true)],
            std::iter::empty::<(&str, Value)>(),
        )?;
        ADD.run(c, &args)
    }
);
pub static RMUL: Op = Op::function(
    "Tuple.__rmul__",
    "sympy_bela._runtime.co2.core.containers.Tuple.__rmul__",
    MUL.params,
    MUL.result,
    MUL.kernel,
)
.borrow_objects();
