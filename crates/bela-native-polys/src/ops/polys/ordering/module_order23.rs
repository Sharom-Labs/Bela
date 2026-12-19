//! Module monomial ordering on ordinary ProductOrder state.

use super::order_object15::PRODUCT_CLASS;
use crate::object::{
    base,
    class::{ClassSpec, Layout, Shape},
    slot,
};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub const MODULE: &str = "sympy.polys.agca.modules";

/// `__init__(self, o1, o2, TOP)`
pub static MODULEORDER_DUNDER_INIT: Op = Op::method(
    "ModuleOrder.__init__",
    "sympy.polys.agca.modules.ModuleOrder.__init__",
    "ModuleOrder",
    &[
        pos("self", Ty::Any),
        pos("o1", Ty::Any),
        pos("o2", Ty::Any),
        pos("TOP", Ty::Any),
    ],
    Ty::Any,
    moduleorder_dunder_init,
)
.borrow_objects();

pub fn moduleorder_dunder_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let top = c.truthy(&a.value(3))?;
    let runtime_init = if c.host.exports_containers() {
        let product = base::global_value(
            c,
            MODULE,
            "ProductOrder",
            Value::ClassIdentity(PRODUCT_CLASS.identity()),
        )?;
        Some(c.host.borrow_attr(&product, "__init__")?)
    } else {
        None
    };
    let (first, second, first_name, second_name) = if top {
        (a.value(2), a.value(1), "_subs1", "_subs0")
    } else {
        (a.value(1), a.value(2), "_subs0", "_subs1")
    };
    let first = Value::Tuple(vec![
        first,
        base::global_value(c, MODULE, first_name, selector(first_name))?,
    ]);
    let second = Value::Tuple(vec![
        second,
        base::global_value(c, MODULE, second_name, selector(second_name))?,
    ]);
    let args = vec![a.value(0), first, second];
    if let Some(init) = runtime_init {
        base::construct(c, &init, args, vec![])?;
    } else {
        base::call_on_class(
            c,
            base::Base::Imported(MODULE, "ProductOrder", &PRODUCT_CLASS),
            "__init__",
            args,
            vec![],
        )?;
    }
    Ok(Value::None)
}

// Source module lambdas are real function values, not named builtin aliases:
// their <lambda> qualname (including ordinary pickle failure) is observable.
pub fn selector(name: &str) -> Value {
    static VALUES: std::sync::OnceLock<[Value; 2]> = std::sync::OnceLock::new();
    VALUES.get_or_init(|| {
        [false, true].map(|tail| {
            crate::object::callable::function(crate::object::callable::Function {
                op: if tail { &SELECT_TAIL } else { &SELECT_HEAD },
                captures: Value::Tuple(vec![]),
                capture_names: &[],
                defaults: vec![],
                name: "<lambda>",
                qualname: "<lambda>",
                module: MODULE,
            })
        })
    })[usize::from(name == "_subs1")]
    .clone()
}
pub static SELECT_HEAD: Op = Op::function(
    "_module_order_index",
    "sympy_bela._runtime.module_order_index",
    &[pos("_captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| slot::get_item(c, &a.value(1), &Value::int(0)),
)
.borrow_objects();
pub static SELECT_TAIL: Op = Op::function(
    "_module_order_exponents",
    "sympy_bela._runtime.module_order_exponents",
    &[pos("_captures", Ty::Any), pos("x", Ty::Any)],
    Ty::Any,
    |c, a| {
        slot::get_item(
            c,
            &a.value(1),
            &Value::Slice(std::sync::Arc::new(crate::slice::Slice {
                start: Value::int(1),
                stop: Value::None,
                step: Value::None,
                original: None,
            })),
        )
    },
)
.borrow_objects();
pub static SELECTORS: Op = Op::function(
    "_module_order_selectors",
    "sympy_bela._runtime.module_order_selectors",
    &[],
    Ty::Any,
    |_, _| Ok(Value::Tuple(vec![selector("_subs0"), selector("_subs1")])),
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.polys.agca.modules.ModuleOrder",
    name: "ModuleOrder",
    module: MODULE,
    properties: &[],
    methods: &[&MODULEORDER_DUNDER_INIT],
};
pub static SHAPE: Shape = Shape {
    class: &CLASS,
    layout: Layout::Dict,
    mro: &[&PRODUCT_CLASS],
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_ops! { MODULEORDER_DUNDER_INIT, SELECT_HEAD, SELECT_TAIL, SELECTORS, }
