//! `sympy.assumptions.sathandlers.ClassFactRegistry` on the generic object
//! model, the proof family of the native `defaultdict` layout (contract
//! A7.8): `__init__` makes two `defaultdict(frozenset)`s through the
//! module's live `defaultdict`, and `register`/`multiregister` return local
//! functions (G4) whose bodies do `self.singlefacts[cls] |= {func}` (a
//! missing key runs the factory).
//!
//! `__getitem__` and `__call__` stay in Python (not coverage targets; they
//! read the same `defaultdict`s, which are Python's own with a runtime).
use crate::object::callable::{self, Function};
use crate::object::class::ClassSpec;
use crate::object::{attr, base, init, set, slot};
use crate::op::{Ty, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};

const MODULE: &str = "sympy.assumptions.sathandlers";

crate::register_ops! {
    INIT,
    REGISTER,
    MULTIREGISTER,
    REGISTER_BODY,
    MULTIREGISTER_BODY,
}
crate::register_classes! { CLASS, }

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.assumptions.sathandlers.ClassFactRegistry",
    name: "ClassFactRegistry",
    module: MODULE,
    properties: &[],
    methods: &[&INIT, &REGISTER, &MULTIREGISTER],
};

pub static INIT: Op = Op::method(
    "ClassFactRegistry.__init__",
    "sympy.assumptions.sathandlers.ClassFactRegistry.__init__",
    "ClassFactRegistry",
    &[pos("self", Ty::Any)],
    Ty::Any,
    init_kernel,
)
.borrow_objects();

/// `self.singlefacts = defaultdict(frozenset)`; likewise `multifacts`.
fn init_kernel(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    for name in ["singlefacts", "multifacts"] {
        let frozenset = base::global_value(c, MODULE, "frozenset", Value::Builtin("frozenset"))?;
        let d = base::call_global(
            c,
            MODULE,
            "defaultdict",
            vec![frozenset],
            vec![],
            |c, args| init::default_dict(c, &args, &[]),
        )?;
        attr::set(c, &this, name, d)?;
    }
    Ok(Value::None)
}

pub static REGISTER: Op = Op::method(
    "ClassFactRegistry.register",
    "sympy.assumptions.sathandlers.ClassFactRegistry.register",
    "ClassFactRegistry",
    &[pos("self", Ty::Any), pos("cls", Ty::Any)],
    Ty::Any,
    register,
)
.borrow_objects();

/// `def _(func): self.singlefacts[cls] |= {func}; return func`.
fn register(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(callable::function(Function {
        op: &REGISTER_BODY,
        captures: Value::Tuple(vec![a.value(0), a.value(1)]),
        capture_names: &["self", "cls"],
        defaults: Vec::new(),
        name: "_",
        qualname: "ClassFactRegistry.register.<locals>._",
        module: MODULE,
    }))
}

pub static REGISTER_BODY: Op = Op::function(
    "_class_fact_registry_register",
    "sympy_bela._runtime.class_fact_registry_register",
    &[pos("captures", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    register_body,
)
.borrow_objects();

/// The lexical environment (a tuple natively; the closure cells' values
/// once the function was bound in Python).
fn captures(c: &Ctx<'_>, a: &Args) -> Result<Vec<Value>> {
    crate::object::iter::items(c, &a.value(0))
}

fn register_body(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let env = captures(c, a)?;
    let func = a.value(1);
    add_fact(c, &env[0], "singlefacts", &env[1], &func)?;
    Ok(func)
}

pub static MULTIREGISTER: Op = Op::method(
    "ClassFactRegistry.multiregister",
    "sympy.assumptions.sathandlers.ClassFactRegistry.multiregister",
    "ClassFactRegistry",
    &[pos("self", Ty::Any), varargs("classes", Ty::Any)],
    Ty::Any,
    multiregister,
)
.borrow_objects();

/// `def _(func): for cls in classes: self.multifacts[cls] |= {func};
/// return func`.
fn multiregister(_: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(callable::function(Function {
        op: &MULTIREGISTER_BODY,
        captures: Value::Tuple(vec![a.value(0), Value::Tuple(a.varargs.clone())]),
        capture_names: &["self", "classes"],
        defaults: Vec::new(),
        name: "_",
        qualname: "ClassFactRegistry.multiregister.<locals>._",
        module: MODULE,
    }))
}

pub static MULTIREGISTER_BODY: Op = Op::function(
    "_class_fact_registry_multiregister",
    "sympy_bela._runtime.class_fact_registry_multiregister",
    &[pos("captures", Ty::Any), pos("func", Ty::Any)],
    Ty::Any,
    multiregister_body,
)
.borrow_objects();

fn multiregister_body(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let env = captures(c, a)?;
    let func = a.value(1);
    for cls in crate::object::iter::items(c, &env[1])? {
        add_fact(c, &env[0], "multifacts", &cls, &func)?;
    }
    Ok(func)
}

/// `self.<field>[cls] |= {func}`: the item is read (a missing key runs the
/// `defaultdict`'s factory and stores its result), combined in place
/// (`frozenset |= set` is `frozenset | set`), and stored back.
fn add_fact(c: &Ctx<'_>, this: &Value, field: &str, cls: &Value, func: &Value) -> Result<()> {
    let facts = attr::get(c, this, field)?;
    let current = slot::get_item(c, &facts, cls)?;
    let addition =
        Value::Shared(set::from_items(c, set::Flavor::Set, vec![func.clone()])?.object());
    let mutable = match set::of(&current) {
        Some(s) => set::flavor(&s)? == set::Flavor::Set,
        None => c.host.type_name(&current) == "set",
    };
    let method = if mutable { "__ior__" } else { "__or__" };
    let combined = attr::call(c, &current, method, vec![addition])?;
    slot::set_item(c, &facts, cls.clone(), combined)
}
