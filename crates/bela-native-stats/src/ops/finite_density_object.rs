//! `sympy.stats.frv.FiniteDensity(dict)` on the generic object model: a
//! `dict` subclass (`Layout::DictSubclass`) that inherits `dict.__init__`
//! (the constructor protocol, contract A7.6). Each kernel follows SymPy's
//! source: `sympify` is the module's live binding, `item in self` and
//! `self[item]` are the instance's own slots, and `dict(self)` is the
//! builtin `dict` constructor.
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{base, dict, init, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { FINITE_DENSITY_CALL, }
crate::register_classes! { FINITE_DENSITY, }
crate::register_shapes! { FINITE_DENSITY_SHAPE, }

pub static FINITE_DENSITY: ClassSpec = ClassSpec {
    key: "sympy.stats.frv.FiniteDensity",
    name: "FiniteDensity",
    module: "sympy.stats.frv",
    properties: &[Property {
        name: "dict",
        get: prop_dict,
        set: None,
    }],
    methods: &[&FINITE_DENSITY_CALL],
};

static FINITE_DENSITY_SHAPE: Shape = Shape {
    class: &FINITE_DENSITY,
    mro: &[],
    layout: Layout::DictSubclass,
};

/// `item = sympify(item); return self[item] if item in self else 0`.
fn call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (this, item) = (a.value(0), a.value(1));
    let item = base::call_global(
        c,
        FINITE_DENSITY.module,
        "sympify",
        vec![item],
        vec![],
        |c, args| c.sympify(&args[0]),
    )?;
    if slot::contains(c, &this, &item)? {
        return slot::get_item(c, &this, &item);
    }
    Ok(Value::int(0))
}

/// `dict(self)`: the builtin constructor (the module has no `dict` global),
/// a new plain dict.
fn prop_dict(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    base::call_global(
        c,
        "builtins",
        "dict",
        vec![this.clone()],
        vec![],
        |c, args| {
            let d = dict::new(dict::Flavor::Dict);
            init::dict_merge(c, &d, &args[0])?;
            Ok(Value::Shared(d.object()))
        },
    )
}

pub static FINITE_DENSITY_CALL: Op = Op::method(
    "FiniteDensity.__call__",
    "sympy.stats.frv.FiniteDensity.__call__",
    "FiniteDensity",
    &[pos("self", Ty::Any), pos("item", Ty::Any)],
    Ty::Any,
    call,
)
.borrow_objects();
