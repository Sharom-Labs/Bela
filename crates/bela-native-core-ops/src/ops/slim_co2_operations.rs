//! Associative/lattice construction over the general object protocol.
use super::slim_co2_assumptions::items;
use super::slim_co2_assumptions::nil;
use crate::object::{
    attr, base, callable,
    class::{ClassAttrs, ClassSpec, Layout, NodeKind, Shape},
    generator, iter, set, slot,
};
use crate::op::{Lit, Ty, kwonly, opt, pos, varargs, varkw};
use crate::{Args, Ctx, NativeError, Op, Result, Value};
use bela_core::{Error, Expr};
use bela_logic::sat::encoded::SatEncodedContext;

crate::register_ops! { ASSOC_NEW, FROM_ARGS, RAWARGS, FLATTEN, FILTER, LATTICE_NEW, ARGSET, PRETTY, }
crate::register_classes! { ASSOC, LATTICE, }
crate::register_shapes! { ASSOC_SHAPE, LATTICE_SHAPE, }
crate::register_class_attrs! { ASSOC_ATTRS, LATTICE_ATTRS, }
crate::register_node_kinds! { ASSOC_KIND, }
pub static ASSOC_KIND: NodeKind = NodeKind {
    class: &ASSOC,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
pub static ASSOC: ClassSpec = ClassSpec {
    key: "sympy.core.operations._NativeAssocOpCarrier",
    name: "_NativeAssocOpCarrier",
    module: "sympy.core.operations",
    properties: &[],
    methods: &[&ASSOC_NEW, &FROM_ARGS, &RAWARGS, &FLATTEN],
};
pub static LATTICE: ClassSpec = ClassSpec {
    key: "sympy.core.operations._NativeLatticeOpCarrier",
    name: "_NativeLatticeOpCarrier",
    module: "sympy.core.operations",
    properties: &[],
    methods: &[&LATTICE_NEW, &FILTER, &ARGSET, &PRETTY],
};
pub static ASSOC_SHAPE: Shape = Shape {
    class: &ASSOC,
    mro: &[],
    layout: Layout::Dict,
};
pub static LATTICE_SHAPE: Shape = Shape {
    class: &LATTICE,
    mro: &[&ASSOC],
    layout: Layout::Dict,
};
pub static ASSOC_ATTRS: ClassAttrs = ClassAttrs {
    class: &ASSOC,
    attrs: &[("_args_type", || Value::None)],
};
pub static LATTICE_ATTRS: ClassAttrs = ClassAttrs {
    class: &LATTICE,
    attrs: &[("is_commutative", || Value::Bool(true))],
};
macro_rules! method {
    ($id:ident, $owner:literal, $name:literal, $params:expr, $body:expr) => {
        pub static $id: Op = Op::function(
            concat!($owner, ".", $name),
            concat!("sympy_bela._runtime.co2.core.operations.", $owner, ".", $name),
            $params,
            Ty::Any,
            $body,
        )
        .borrow_objects();
    };
}
method!(
    ASSOC_NEW,
    "AssocOp",
    "__new__",
    &[
        pos("cls", Ty::Any),
        varargs("args", Ty::Any),
        kwonly("evaluate", Ty::Any, Lit::None),
        kwonly("_sympify", Ty::Any, Lit::Bool(true))
    ],
    assoc_new
);
pub static FROM_ARGS: Op = Op::function(
    "AssocOp._from_args",
    "sympy_bela._runtime.co2.core.operations.AssocOp._from_args",
    &[
        pos("cls", Ty::Any),
        pos("args", Ty::Any),
        opt("is_commutative", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| from_args(c, &a.value(0), &a.value(1)),
)
.classmethod()
.borrow_objects();
method!(
    RAWARGS,
    "AssocOp",
    "_new_rawargs",
    &[
        pos("self", Ty::Any),
        varargs("args", Ty::Any),
        kwonly("reeval", Ty::Any, Lit::Bool(true)),
        varkw("kwargs")
    ],
    |c, a| {
        let class = attr::get(c, &a.value(0), "func")?;
        if !c.host.exports_containers() {
            return from_args(c, &class, &Value::Tuple(a.varargs.clone()));
        }
        attr::call(
            c,
            &class,
            "_from_args",
            vec![Value::Tuple(a.varargs.clone())],
        )
    }
);
pub static FLATTEN: Op = Op::function(
    "AssocOp.flatten",
    "sympy_bela._runtime.co2.core.operations.AssocOp.flatten",
    &[pos("cls", Ty::Any), pos("seq", Ty::Any)],
    Ty::Any,
    |c, a| flatten(c, &a.value(0), &a.value(1)),
)
.classmethod()
.borrow_objects();
pub static FILTER: Op = Op::function(
    "LatticeOp._new_args_filter",
    "sympy_bela._runtime.co2.core.operations.LatticeOp._new_args_filter",
    &[pos("cls", Ty::Any), pos("arg_sequence", Ty::Any)],
    Ty::Any,
    |c, a| filter(c, &a.value(0), &a.value(1)),
)
.classmethod()
.borrow_objects();
method!(
    LATTICE_NEW,
    "LatticeOp",
    "__new__",
    &[
        pos("cls", Ty::Any),
        varargs("args", Ty::Any),
        varkw("options")
    ],
    lattice_new
);
method!(
    ARGSET,
    "LatticeOp",
    "_argset",
    &[pos("self", Ty::Any)],
    |c, a| {
        let value = a.value(0);
        let args = if let Value::Expr(e) = &value {
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::And | bela_core::Compound::Or, _)
            ) {
                Value::List(
                    e.context()
                        .boolean_argset(e)
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                )
            } else {
                attr::get(c, &value, "args")?
            }
        } else {
            attr::get(c, &value, "args")?
        };
        Ok(Value::Shared(
            set::from_iterable(c, set::Flavor::FrozenSet, &args)?.object(),
        ))
    }
);
pub static PRETTY: Op = Op::function(
    "LatticeOp._compare_pretty",
    "sympy_bela._runtime.co2.core.operations.LatticeOp._compare_pretty",
    &[pos("a", Ty::Any), pos("b", Ty::Any)],
    Ty::Any,
    |c, a| {
        Ok(Value::int(
            match c
                .host
                .to_str(&a.value(0))?
                .cmp(&c.host.to_str(&a.value(1))?)
            {
                std::cmp::Ordering::Less => -1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Greater => 1,
            },
        ))
    },
)
.staticmethod()
.borrow_objects();
fn fresh(values: Vec<Value>) -> Value {
    Value::Shared(crate::object::list::new(values).object())
}
fn strict(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    c.host
        .try_sympify(c.core, value, true)?
        .ok_or_else(|| NativeError::Sympify {
            value: value.clone(),
            message: c.host.repr(value).unwrap_or_default(),
        })
}
fn evaluating(c: &Ctx<'_>, flag: &Value) -> Result<bool> {
    if nil(c, &flag) {
        Ok(bela_core::parameters::evaluate())
    } else {
        c.truthy(flag)
    }
}
fn basic_new(c: &Ctx<'_>, class: &Value, values: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        let args = std::iter::once(class.clone()).chain(values).collect();
        return base::call_on_class(
            c,
            base::Base::Named("sympy.core.basic", "Basic"),
            "__new__",
            args,
            vec![],
        );
    }
    if let Value::Class(name) = class {
        let args = values
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        match name.as_ref() {
            "Add" => return Ok(Value::Expr(c.core.raw_add(args))),
            "Mul" => return Ok(Value::Expr(c.core.raw_mul(args))),
            _ => {}
        }
    }
    let identity = c.host.class_identity(class)?;
    let spec = if crate::class_identity::Identity::is_subclass(&identity, &LATTICE.identity())? {
        &LATTICE
    } else {
        &ASSOC
    };
    crate::object::class::basic_new(c, spec, &identity, &values)
}
pub fn from_args(c: &Ctx<'_>, class: &Value, args: &Value) -> Result<Value> {
    let mut args = items(c, args)?;
    match args.len() {
        0 => {
            if !c.host.exports_containers()
                && let Value::Class(name) = class
            {
                match name.as_ref() {
                    "Add" => return Ok(Value::Expr(c.core.int(0))),
                    "Mul" => return Ok(Value::Expr(c.core.int(1))),
                    _ => {}
                }
            }
            attr::get(c, class, "identity")
        }
        1 => Ok(args.remove(0)),
        _ => basic_new(c, class, args),
    }
}
fn assoc_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    assoc_new_values(
        c,
        a.value(0),
        &a.varargs,
        &a.value(2),
        c.host.strict_bool(&a.value(3), "_sympify")?,
    )
}

/// The host still unpacks its own flatten result with its exact tuple codec.
pub enum AssocAction {
    Return(Value),
    Flatten { class: Value, values: Vec<Value> },
}
pub fn assoc_prepare_values(
    c: &Ctx<'_>,
    class: Value,
    arguments: &[Value],
    evaluate: &Value,
    sympify: bool,
) -> Result<AssocAction> {
    let mut values = arguments
        .iter()
        .map(|v| if sympify { strict(c, v) } else { Ok(v.clone()) })
        .collect::<Result<Vec<_>>>()?;
    if !c.host.exports_containers()
        && let Value::Class(name) = &class
        && matches!(name.as_ref(), "Add" | "Mul")
    {
        if !evaluating(c, evaluate)? {
            return Ok(AssocAction::Return(from_args(
                c,
                &class,
                &Value::Tuple(values),
            )?));
        }
        let args = values
            .iter()
            .map(|v| c.convert(v))
            .collect::<Result<Vec<_>>>()?;
        let node = if name.as_ref() == "Add" {
            c.core.add(args)?
        } else {
            c.core.mul(args)?
        };
        return Ok(AssocAction::Return(Value::Expr(node)));
    }
    let typ = attr::get(c, &class, "_args_type")?;
    if !nil(c, &typ) {
        for v in &values {
            if !c.host.instance_of(v, &typ)? {
                return Err(
                    Error::Type(format!("Invalid argument types: {}", c.host.to_str(v)?)).into(),
                );
            }
        }
    }
    let identity = attr::get(c, &class, "identity").ok();
    if let Some(identity) = &identity {
        values.retain(|v| !c.host.same_object(v, identity));
    }
    if !evaluating(c, evaluate)? {
        return attr::call(c, &class, "_from_args", vec![fresh(values)]).map(AssocAction::Return);
    }
    match values.len() {
        0 => return Ok(AssocAction::Return(identity.unwrap_or(Value::None))),
        1 => return Ok(AssocAction::Return(values.remove(0))),
        _ => {}
    }
    Ok(AssocAction::Flatten { class, values })
}
pub fn assoc_new_values(
    c: &Ctx<'_>,
    class: Value,
    arguments: &[Value],
    evaluate: &Value,
    sympify: bool,
) -> Result<Value> {
    let (class, values) = match assoc_prepare_values(c, class, arguments, evaluate, sympify)? {
        AssocAction::Return(value) => return Ok(value),
        AssocAction::Flatten { class, values } => (class, values),
    };
    let result = attr::call(c, &class, "flatten", vec![fresh(values)])?;
    let values = items(c, &result)?;
    if values.len() != 3 {
        return Err(Error::Type("expected a three-item flatten result".into()).into());
    }
    let all = super::slim_co2_assumptions::binary(c, "+", &values[0], &values[1])?;
    attr::call(c, &class, "_from_args", vec![all])
}

#[inline]
pub fn mul_flatten(core: &bela_core::Context, values: Vec<Expr>) -> bela_core::Result<Vec<Expr>> {
    core.mul_flatten_commutative(values)
}
pub fn flatten(c: &Ctx<'_>, class: &Value, sequence: &Value) -> Result<Value> {
    let mul = c
        .host
        .module_value("sympy.core.mul", "Mul", Value::Class("Mul".into()))?;
    if c.host.same_object(class, &mul) {
        let it = iter::of(c, sequence)?;
        let mut values = Vec::new();
        while let Some(v) = c.host.next_object(&it)? {
            values.push(c.sympify_expr(&v)?);
        }
        if values.iter().all(bela_core::assume::commutes) {
            return Ok(Value::Tuple(vec![
                Value::List(
                    mul_flatten(c.core, values)?
                        .into_iter()
                        .map(Value::Expr)
                        .collect(),
                ),
                fresh(vec![]),
                Value::None,
            ]));
        }
    }
    flatten_plain(c, class, sequence)
}
pub fn flatten_plain(c: &Ctx<'_>, class: &Value, sequence: &Value) -> Result<Value> {
    fn walk(c: &Ctx<'_>, class: &Value, value: Value, out: &mut Vec<Value>) -> Result<()> {
        if c.host.same_object(&c.host.class_of(&value)?, class) {
            let it = iter::of(c, &attr::get(c, &value, "args")?)?;
            while let Some(v) = c.host.next_object(&it)? {
                walk(c, class, v, out)?;
            }
        } else {
            out.push(value);
        }
        Ok(())
    }
    let it = iter::of(c, sequence)?;
    let mut out = Vec::new();
    while let Some(v) = c.host.next_object(&it)? {
        walk(c, class, v, &mut out)?;
    }
    Ok(Value::Tuple(vec![fresh(vec![]), fresh(out), Value::None]))
}
fn short_circuit(c: &Ctx<'_>) -> Result<Value> {
    c.host.module_value(
        "sympy.core.operations",
        "ShortCircuit",
        Value::Class("ShortCircuit".into()),
    )
}

pub enum FilterAction {
    Zero(Value),
    Items(Vec<Value>),
}
pub fn filter_action(c: &Ctx<'_>, class: &Value, sequence: &Value) -> Result<FilterAction> {
    let constants = if !c.host.exports_containers()
        && let Value::Class(name) = class
        && matches!(name.as_ref(), "And" | "Or")
    {
        let is_and = name.as_ref() == "And";
        Some((
            Value::Expr(c.core.boolean(!is_and)),
            Value::Expr(c.core.boolean(is_and)),
        ))
    } else {
        None
    };
    let (zero, identity) = match constants {
        Some(values) => values,
        None => (
            attr::get(c, class, "zero")?,
            attr::get(c, class, "identity")?,
        ),
    };
    let it = iter::of(c, sequence)?;
    let mut out = Vec::new();
    while let Some(value) = c.host.next_object(&it)? {
        if c.host.eq(&value, &zero)? {
            return Ok(FilterAction::Zero(value));
        }
        if c.host.eq(&value, &identity)? {
            continue;
        }
        if c.host.eq(&attr::get(c, &value, "func")?, class)? {
            out.extend(items(c, &attr::get(c, &value, "args")?)?);
        } else {
            out.push(value);
        }
    }
    Ok(FilterAction::Items(out))
}
pub fn filter(c: &Ctx<'_>, class: &Value, sequence: &Value) -> Result<Value> {
    match filter_action(c, class, sequence)? {
        FilterAction::Zero(value) => Err(NativeError::raised(
            c,
            "sympy.core.operations",
            "ShortCircuit",
            vec![value],
        )),
        FilterAction::Items(values) => Ok(fresh(values)),
    }
}

static STRICT: Op = Op::function(
    "_slim_co2_strict",
    "sympy_bela._runtime.co2.core.sympify._sympify",
    &[pos("a", Ty::Any)],
    Ty::Any,
    |c, a| strict(c, &a.value(0)),
)
.borrow_objects();
fn lattice_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    lattice_new_values(c, a.value(0), &a.varargs)
}
pub fn lattice_new_values(c: &Ctx<'_>, class: Value, arguments: &[Value]) -> Result<Value> {
    if !c.host.exports_containers()
        && let Value::Class(name) = &class
        && matches!(name.as_ref(), "And" | "Or")
    {
        let args = arguments
            .iter()
            .map(|v| c.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.logic_new(name, args, true)?));
    }
    let source = Value::Tuple(arguments.to_vec());
    let values = if c.host.exports_containers() {
        let function = callable::function(callable::Function {
            op: &STRICT,
            captures: Value::None,
            capture_names: &[],
            defaults: vec![],
            name: "sympify_strict",
            qualname: "sympify_strict",
            module: "sympy_bela._sympy_bela.core.sympify",
        });
        c.host
            .call_function("builtins", "map", vec![function, source], vec![])?
    } else {
        let iterator = iter::of(c, &source)?;
        generator::generator(vec![iterator], |c, locals| {
            c.host
                .next_object(&locals[0])?
                .map(|v| strict(c, &v))
                .transpose()
        })
    };
    let filtered = match attr::call(c, &class, "_new_args_filter", vec![values]) {
        Ok(values) => values,
        Err(error) if c.host.exception_matches(&error, &short_circuit(c)?)? => {
            return c.host.sympify(c.core, &attr::get(c, &class, "zero")?);
        }
        Err(error) => return Err(error),
    };
    let state = set::from_iterable(c, set::Flavor::FrozenSet, &filtered)?;
    let values = Value::Shared(state.object());
    match slot::len(c, &values)? {
        0 => c.host.sympify(c.core, &attr::get(c, &class, "identity")?),
        1 => Ok(items(c, &values)?.remove(0)),
        _ => {
            let ordered = crate::ops::find("ordered").expect("ordered table entry");
            let bound = crate::bind(
                ordered,
                vec![values, Value::None, Value::Bool(true), Value::Bool(false)],
                std::iter::empty::<(&str, Value)>(),
            )?;
            basic_new(c, &class, items(c, &ordered.run(c, &bound)?)?)
        }
    }
}
