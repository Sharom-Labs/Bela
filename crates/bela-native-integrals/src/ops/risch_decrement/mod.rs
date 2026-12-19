//! `sympy.integrals.risch.DecrementLevel` on the generic object model: a
//! `__slots__ = ('DE',)` class (layout `Slots`, no `__dict__`), each kernel
//! following SymPy's source.
use crate::object::attr;
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Ty, pos};
use crate::{Op, Value};

crate::register_ops! { DECREMENT_INIT, DECREMENT_ENTER, DECREMENT_EXIT, }
crate::register_classes! { DECREMENT_LEVEL, }
crate::register_shapes! { DECREMENT_LEVEL_SHAPE, }

pub static DECREMENT_LEVEL: ClassSpec = ClassSpec {
    key: "sympy.integrals.risch.DecrementLevel",
    name: "DecrementLevel",
    module: "sympy.integrals.risch",
    properties: &[],
    methods: &[&DECREMENT_INIT, &DECREMENT_ENTER, &DECREMENT_EXIT],
};

static DECREMENT_LEVEL_SHAPE: Shape = Shape {
    class: &DECREMENT_LEVEL,
    mro: &[],
    layout: Layout::Slots {
        names: &["DE"],
        dict: false,
    },
};

/// `DecrementLevel.__init__(self, DE)`: `self.DE = DE`.
pub static DECREMENT_INIT: Op = Op::method(
    "DecrementLevel.__init__",
    "sympy.integrals.risch.DecrementLevel.__init__",
    "DecrementLevel",
    &[pos("self", Ty::Any), pos("DE", Ty::Any)],
    Ty::Any,
    |c, a| {
        attr::set(c, &a.value(0), "DE", a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// `__enter__`: `self.DE.decrement_level()`.
pub static DECREMENT_ENTER: Op = Op::method(
    "DecrementLevel.__enter__",
    "sympy.integrals.risch.DecrementLevel.__enter__",
    "DecrementLevel",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let de = attr::get(c, &a.value(0), "DE")?;
        attr::call(c, &de, "decrement_level", vec![])?;
        Ok(Value::None)
    },
)
.borrow_objects();

/// `__exit__(self, exc_type, exc_value, traceback)`: `self.DE.increment_level()`.
pub static DECREMENT_EXIT: Op = Op::method(
    "DecrementLevel.__exit__",
    "sympy.integrals.risch.DecrementLevel.__exit__",
    "DecrementLevel",
    &[
        pos("self", Ty::Any),
        pos("exc_type", Ty::Any),
        pos("exc_value", Ty::Any),
        pos("traceback", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let de = attr::get(c, &a.value(0), "DE")?;
        attr::call(c, &de, "increment_level", vec![])?;
        Ok(Value::None)
    },
)
.borrow_objects();
