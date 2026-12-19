//! `sympy.physics.mechanics.loads.LoadBase` on the generic object model:
//! `class LoadBase(ABC, namedtuple('LoadBase', ['location', 'vector']))`, a
//! namedtuple-backed class (`Layout::TupleSubclass`, contract A7.3c, G17).
//! Its items, fields, `repr`, equality, hash, copies and pickling are the
//! namedtuple's; the table serves its own `__add__` and `__mul__` (the
//! Python class keeps the source's `__radd__ = __add__` aliases).
use crate::object::attr;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { LOAD_BASE_ADD, LOAD_BASE_MUL, }
crate::register_classes! { LOAD_BASE, }
crate::register_shapes! { LOAD_BASE_SHAPE, }

pub static LOAD_BASE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.loads.LoadBase",
    name: "LoadBase",
    module: "sympy.physics.mechanics.loads",
    properties: &[],
    methods: &[&LOAD_BASE_ADD, &LOAD_BASE_MUL],
};
static LOAD_BASE_SHAPE: Shape = Shape {
    class: &LOAD_BASE,
    mro: &[],
    layout: Layout::TupleSubclass {
        dict: true,
        typename: "LoadBase",
        fields: &["location", "vector"],
    },
};

macro_rules! method {
    ($id:ident, $name:literal, $kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("LoadBase.", $name),
            concat!("sympy.physics.mechanics.loads.LoadBase.", $name),
            "LoadBase",
            &[pos("self", Ty::Any), pos("other", Ty::Any)],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
method!(LOAD_BASE_ADD, "__add__", add);
method!(LOAD_BASE_MUL, "__mul__", mul);

/// `x.__class__.__name__`, read as the source reads it.
fn class_name(c: &Ctx<'_>, x: &Value) -> Result<String> {
    let class = attr::get(c, x, "__class__")?;
    let name = attr::get(c, &class, "__name__")?;
    c.host.format_object(&name)
}

/// `raise TypeError(f"unsupported operand type(s) for {op}: "
/// f"'{self.__class__.__name__}' and '{other.__class__.__name__}'")`.
fn unsupported(c: &Ctx<'_>, a: &Args, op: &str) -> Result<Value> {
    let this = class_name(c, &a.value(0))?;
    let other = class_name(c, &a.value(1))?;
    Err(bela_core::Error::Type(format!(
        "unsupported operand type(s) for {op}: '{this}' and '{other}'"
    ))
    .into())
}

fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unsupported(c, a, "+")
}

fn mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    unsupported(c, a, "*")
}
