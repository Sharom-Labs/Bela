//! Slot-backed support records of the multiset partition family.
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Shape};
use crate::object::{attr, base, instance};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { INIT, REPR, EQ, NE, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }
pub static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__hash__", || Value::None)],
};
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.utilities.enumerative.PartComponent",
    name: "PartComponent",
    module: "sympy.utilities.enumerative",
    properties: &[],
    methods: &[&INIT, &REPR, &EQ, &NE],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::Slots {
        names: &["c", "u", "v"],
        dict: false,
    },
};
pub static INIT: Op = Op::method(
    "PartComponent.__init__",
    "sympy.utilities.enumerative.PartComponent.__init__",
    "PartComponent",
    &[pos("self", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "PartComponent.__repr__",
    "sympy.utilities.enumerative.PartComponent.__repr__",
    "PartComponent",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub static EQ: Op = Op::method(
    "PartComponent.__eq__",
    "sympy.utilities.enumerative.PartComponent.__eq__",
    "PartComponent",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    eq,
)
.borrow_objects();
pub static NE: Op = Op::method(
    "PartComponent.__ne__",
    "sympy.utilities.enumerative.PartComponent.__ne__",
    "PartComponent",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    ne,
)
.borrow_objects();
pub fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    for name in ["c", "u", "v"] {
        attr::set(c, &a.value(0), name, Value::int(0))?;
    }
    Ok(Value::None)
}
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let obj = a.value(0);
    let values = ["c", "u", "v"]
        .into_iter()
        .map(|n| attr::get(c, &obj, n))
        .collect::<Result<Vec<_>>>()?;
    if c.host.exports_containers() {
        return c.host.call_function(
            "operator",
            "mod",
            vec![Value::str("c:%d u:%d v:%d"), Value::Tuple(values)],
            vec![],
        );
    }
    let mut text = vec![];
    for v in values {
        if c.host.instance_of(&v, &Value::Class("str".into()))? || matches!(v, Value::Bytes(_)) {
            return Err(bela_core::Error::Type(format!(
                "%d format: a real number is required, not {}",
                c.host.type_name(&v)
            ))
            .into());
        }
        text.push(c.host.int(&v)?.to_string());
    }
    Ok(Value::str(&format!(
        "c:{} u:{} v:{}",
        text[0], text[1], text[2]
    )))
}
pub fn eq(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = a.value(0);
    let right = a.value(1);
    let class = attr::get(c, &left, "__class__")?;
    let matches = if !c.host.exports_containers()
        && let Value::ClassIdentity(class) = &class
    {
        match instance::of(&right) {
            Some(state) => {
                crate::class_identity::Identity::is_subclass(&instance::class(&state)?, class)?
            }
            None => false,
        }
    } else {
        c.host.instance_of(&right, &class)?
    };
    if !matches {
        return Ok(Value::Bool(false));
    }
    let mut result = Value::Bool(true);
    for name in ["c", "u", "v"] {
        let x = attr::get(c, &left, name)?;
        let y = attr::get(c, &right, name)?;
        result = if c.host.exports_containers() {
            c.host.rich_compare("==", &x, &y)?
        } else {
            crate::object::compare::rich_equal(c, &x, &y)?
        };
        if name != "v" && !c.host.truthy(&result)? {
            return Ok(result);
        }
    }
    Ok(result)
}
pub fn ne(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let equal = crate::object::compare::rich_equal(c, &a.value(0), &a.value(1))?;
    Ok(Value::Bool(!c.host.truthy(&equal)?))
}

pub fn construct(c: &Ctx<'_>) -> Result<Value> {
    base::call_global(
        c,
        CLASS.module,
        "PartComponent",
        vec![],
        vec![],
        |c, args| crate::class_identity::Identity::construct(&CLASS.identity(), c, &args, &[]),
    )
}
