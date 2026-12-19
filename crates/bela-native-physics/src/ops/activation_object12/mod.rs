//! Source abstract activation interface using generic objects and dynamicsymbols.
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub static INIT: Op = Op::method(
    "ActivationBase.__init__",
    "sympy.physics.biomechanics.activation.ActivationBase.__init__",
    "ActivationBase",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
pub static DEFAULTS: Op = Op::method(
    "ActivationBase.with_defaults",
    "sympy.physics.biomechanics.activation.ActivationBase.with_defaults",
    "ActivationBase",
    &[pos("cls", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    pass,
)
.classmethod()
.borrow_objects();
pub static RHS: Op = Op::method(
    "ActivationBase.rhs",
    "sympy.physics.biomechanics.activation.ActivationBase.rhs",
    "ActivationBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    pass,
)
.borrow_objects();
pub static EQ: Op = Op::method(
    "ActivationBase.__eq__",
    "sympy.physics.biomechanics.activation.ActivationBase.__eq__",
    "ActivationBase",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    equal,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "ActivationBase.__repr__",
    "sympy.physics.biomechanics.activation.ActivationBase.__repr__",
    "ActivationBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub fn pass(_: &Ctx<'_>, _: &Args) -> Result<Value> {
    Ok(Value::None)
}
pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = a.value(1);
    let function = module_builtin(c, "str")?;
    let text = if c.host.exports_containers() {
        c.host.call_object(&function, vec![name.clone()])?
    } else {
        Value::str(&name.py_str()?)
    };
    attr::set(c, &a.value(0), "name", text)?;
    for (field, prefix) in [("_e", "e"), ("_a", "a")] {
        let function = base::global_value(
            c,
            CLASS.module,
            "dynamicsymbols",
            Value::Builtin("dynamicsymbols"),
        )?;
        let label = Value::str(&format!("{prefix}_{}", c.host.format_object(&name)?));
        let value = if c.host.exports_containers() {
            c.host.call_object(&function, vec![label])?
        } else {
            let bound = crate::bind(
                &crate::ops::physics_vector::DYNAMICSYMBOLS,
                vec![label],
                Vec::<(String, Value)>::new(),
            )?;
            crate::ops::physics_vector::DYNAMICSYMBOLS.run(c, &bound)?
        };
        attr::set(c, &a.value(0), field, value)?;
    }
    Ok(Value::None)
}
// LOAD_GLOBAL searches the calling module before Python's builtin namespace.
pub fn module_builtin(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let native = Value::Class(name.into());
    if !c.host.exports_containers() {
        return Ok(native);
    }
    let namespace = c.host.module_value(CLASS.module, "__dict__", Value::None)?;
    let marker = crate::object::list::new(vec![]);
    let missing = Value::Shared(marker.object());
    let value = attr::call(
        c,
        &namespace,
        "get",
        vec![Value::str(name), missing.clone()],
    )?;
    // Runtime calls return the canonical Python object rather than its engine
    // handle. Compare that object, not two different representations of it.
    let missing = match crate::object::list::host(&marker)? {
        Some(host) => host.object()?,
        None => missing,
    };
    let absent = match (&value, &missing) {
        (Value::Shared(value), Value::Shared(missing)) => value.is(missing),
        _ => c.host.same_object(&value, &missing),
    };
    if absent {
        c.host.module_value("builtins", name, native)
    } else {
        Ok(value)
    }
}
pub fn actual_type(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    let function = module_builtin(c, "type")?;
    if c.host.exports_containers() {
        return c.host.call_object(&function, vec![v.clone()]);
    }
    if crate::object::instance::of(v).is_some() {
        base::type_of(c, v)
    } else {
        c.host.class_of(v)
    }
}
pub fn not_equal(c: &Ctx<'_>, left: &Value, right: &Value) -> Result<Value> {
    if c.host.exports_containers() {
        c.host.rich_compare("!=", left, right)
    } else {
        crate::object::compare::rich_not_equal(c, left, right)
    }
}
pub fn equal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = actual_type(c, &a.value(0))?;
    let right = actual_type(c, &a.value(1))?;
    if c.host.truthy(&not_equal(c, &left, &right)?)? {
        return Ok(Value::Bool(false));
    }
    let left = attr::get(c, &a.value(0), "name")?;
    let right = attr::get(c, &a.value(1), "name")?;
    Ok(Value::Bool(!c.host.truthy(&not_equal(c, &left, &right)?)?))
}
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let cls = attr::get(c, &a.value(0), "__class__")?;
    let name = attr::get(c, &cls, "__name__")?;
    let label = attr::get(c, &a.value(0), "name")?;
    Ok(Value::str(&format!(
        "{}({})",
        c.host.format_object(&name)?,
        c.host.repr(&label)?
    )))
}
pub fn e(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    attr::get(c, v, "_e")
}
pub fn a(c: &Ctx<'_>, v: &Value) -> Result<Value> {
    attr::get(c, v, "_a")
}
pub fn none(_: &Ctx<'_>, _: &Value) -> Result<Value> {
    Ok(Value::None)
}
pub const ABSTRACT: &[&str] = &[
    "with_defaults",
    "order",
    "state_vars",
    "x",
    "input_vars",
    "r",
    "constants",
    "p",
    "M",
    "F",
    "rhs",
];
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics.activation.ActivationBase",
    name: "ActivationBase",
    module: "sympy.physics.biomechanics.activation",
    properties: &[
        Property {
            name: "excitation",
            get: e,
            set: None,
        },
        Property {
            name: "e",
            get: e,
            set: None,
        },
        Property {
            name: "activation",
            get: a,
            set: None,
        },
        Property {
            name: "a",
            get: a,
            set: None,
        },
        Property {
            name: "order",
            get: none,
            set: None,
        },
        Property {
            name: "state_vars",
            get: none,
            set: None,
        },
        Property {
            name: "x",
            get: none,
            set: None,
        },
        Property {
            name: "input_vars",
            get: none,
            set: None,
        },
        Property {
            name: "r",
            get: none,
            set: None,
        },
        Property {
            name: "constants",
            get: none,
            set: None,
        },
        Property {
            name: "p",
            get: none,
            set: None,
        },
        Property {
            name: "M",
            get: none,
            set: None,
        },
        Property {
            name: "F",
            get: none,
            set: None,
        },
    ],
    methods: &[&INIT, &DEFAULTS, &RHS, &EQ, &REPR],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&crate::ops::named_mixin9::CLASS],
    layout: Layout::Dict,
};
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("__hash__", || Value::None),
        ("__abstractmethods__", || {
            Value::FrozenSet(ABSTRACT.iter().map(|s| Value::str(s)).collect())
        }),
    ],
};
crate::register_ops! { INIT, DEFAULTS, RHS, EQ, REPR, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
