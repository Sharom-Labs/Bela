//! Private probe classes of the tuple-subclass layout (contract A7.3c,
//! G17): a plain `tuple` subclass and a `LoadBase` subclass whose own
//! `__new__` calls `super().__new__(cls, ...)`, as `Force`/`Torque` do.
//! Not SymPy classes: keys under `sympy_bela._probes`.
use crate::object::base::{self, Base};
use crate::object::class::{ClassSpec, Layout, Shape};
use crate::op::{Lit, Ty, opt, pos};
use crate::ops::load_base_object::LOAD_BASE;
use crate::{Args, Ctx, Op, Result, Value};

crate::register_ops! { LOAD_CHILD_NEW, OBJ_LAYOUT_FIXTURE, }
crate::register_classes! { TUPLE_PROBE, LOAD_CHILD, }
crate::register_shapes! { TUPLE_PROBE_SHAPE, LOAD_CHILD_SHAPE, }

pub static TUPLE_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.TupleProbe",
    name: "TupleProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};
static TUPLE_PROBE_SHAPE: Shape = Shape {
    class: &TUPLE_PROBE,
    mro: &[],
    layout: Layout::TupleSubclass {
        dict: true,
        typename: "",
        fields: &[],
    },
};

pub static LOAD_CHILD: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.LoadChildProbe",
    name: "LoadChildProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[&LOAD_CHILD_NEW],
};
static LOAD_CHILD_SHAPE: Shape = Shape {
    class: &LOAD_CHILD,
    mro: &[&LOAD_BASE],
    layout: Layout::TupleSubclass {
        dict: true,
        typename: "LoadBase",
        fields: &["location", "vector"],
    },
};

pub static LOAD_CHILD_NEW: Op = Op::method(
    "LoadChildProbe.__new__",
    "sympy_bela._probes.LoadChildProbe.__new__",
    "LoadChildProbe",
    &[
        pos("cls", Ty::Any),
        pos("point", Ty::Any),
        pos("force", Ty::Any),
    ],
    Ty::Any,
    load_child_new,
)
.borrow_objects()
.staticmethod();

/// `return super().__new__(cls, point, force)`.
fn load_child_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::call_super(
        c,
        &a.value(0),
        Base::Native(&LOAD_CHILD),
        "__new__",
        vec![a.value(1), a.value(2)],
        vec![],
    )
}

/// `_obj_layout_fixture(name, arg=None)`: native-born object graphs for the
/// layout tests (as a C caller builds them; the result is exported):
///
/// - `tuple_layout_shared_item`: `(LoadBase('m', items), items)` with
///   `items` a native list `[1, 2]`;
/// - `basic_shared_raw_argument`: `(BasicKindProbe('m', items), items)`;
/// - `object_new_of`: `object.__new__(cls)` for the class key `arg`;
/// - `class_name_of`: `arg.__class__.__name__`, natively.
pub static OBJ_LAYOUT_FIXTURE: Op = Op::function(
    "_obj_layout_fixture",
    "sympy_bela._runtime.obj_layout_fixture",
    &[pos("name", Ty::Str), opt("arg", Ty::Any, Lit::None)],
    Ty::Any,
    layout_fixture,
)
.borrow_objects();

fn layout_fixture(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use crate::object::{attr, class, list};
    let name = c.host.to_str(&a.value(0))?;
    let items = || Value::Shared(list::new(vec![Value::int(1), Value::int(2)]).object());
    let class_of = |key: &str| -> Result<Value> {
        let spec = class::spec(key)
            .ok_or_else(|| bela_core::Error::Type(format!("unknown native class {key}")))?;
        Ok(Value::ClassIdentity(spec.identity()))
    };
    match name.as_str() {
        "tuple_layout_shared_item" => {
            let items = items();
            let cls = class_of("sympy.physics.mechanics.loads.LoadBase")?;
            let p = base::construct(c, &cls, vec![Value::str("m"), items.clone()], vec![])?;
            Ok(Value::Tuple(vec![p, items]))
        }
        "basic_shared_raw_argument" => {
            let items = items();
            let cls = class_of("sympy_bela._probes.BasicKindProbe")?;
            let b = base::construct(c, &cls, vec![Value::str("m"), items.clone()], vec![])?;
            Ok(Value::Tuple(vec![b, items]))
        }
        "object_new_of" => {
            let key = c.host.to_str(&a.value(1))?;
            base::call_on_class(
                c,
                Base::Named("builtins", "object"),
                "__new__",
                vec![class_of(&key)?],
                vec![],
            )
        }
        "class_name_of" => {
            let cls = attr::get(c, &a.value(1), "__class__")?;
            attr::get(c, &cls, "__name__")
        }
        // G23: `attrgetter(arg)` made natively (exported as the runtime's).
        "attrgetter" => crate::object::attrgetter::attrgetter(c, &[a.value(1)]),
        // `attrgetter('__class__.__name__', '__class__')(arg)`, natively.
        "attrgetter_apply" => {
            let g = crate::object::attrgetter::attrgetter(
                c,
                &[Value::str("__class__.__name__"), Value::str("__class__")],
            )?;
            let copied = crate::object::copy::shallow(c, &g)?;
            crate::object::callable::call(c, &copied, &[a.value(1)], &[])
                .expect("an attrgetter is callable")
        }
        // G20: `sin(*arg, evaluate=False)` natively.
        "star_call_sin" => crate::object::base::call_star(
            c,
            &Value::Function(bela_core::raw::FunctionRef::Builtin(bela_core::Func::Sin)),
            &a.value(1),
            vec![("evaluate".into(), Value::Bool(false))],
        ),
        other => Err(bela_core::Error::Type(format!("unknown layout fixture {other}")).into()),
    }
}
