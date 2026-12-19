//! Concrete zeroth-order activation on ActivationBase's ordinary object graph.
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;

const MODULE: &str = "sympy.physics.biomechanics.activation";
fn matrix(_c: &Ctx<'_>, rows: usize, cols: usize, data: Vec<bela_core::Expr>) -> Value {
    matrix_owner::values::from_arc(Arc::new((
        Matrix::new(rows, cols, data),
        crate::MatrixClass::MutableDense,
    )))
}
fn empty_column(c: &Ctx<'_>) -> Result<Value> {
    base::call_global(
        c,
        MODULE,
        "zeros",
        vec![Value::int(0), Value::int(1)],
        vec![],
        |c, _| Ok(matrix(c, 0, 1, vec![])),
    )
}
fn zero(_: &Ctx<'_>, _: &Value) -> Result<Value> {
    Ok(Value::int(0))
}
fn states(c: &Ctx<'_>, _: &Value) -> Result<Value> {
    empty_column(c)
}
fn inputs(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    // LOAD_GLOBAL Matrix precedes reading _e; retain a genuine replacement.
    let function = base::global_value(c, MODULE, "Matrix", Value::Builtin("_activation_matrix32"))?;
    let e = attr::get(c, this, "_e")?;
    if matches!(function, Value::Builtin("_activation_matrix32")) {
        Ok(matrix(c, 1, 1, vec![c.sympify_expr(&e)?]))
    } else {
        let items = Value::Shared(crate::object::list::new(vec![e]).object());
        base::construct(c, &function, vec![items], vec![])
    }
}
fn mass(c: &Ctx<'_>, _: &Value) -> Result<Value> {
    let function = base::global_value(c, MODULE, "Matrix", Value::Builtin("_activation_matrix32"))?;
    if matches!(function, Value::Builtin("_activation_matrix32")) {
        Ok(matrix(c, 0, 0, vec![]))
    } else {
        base::construct(
            c,
            &function,
            vec![Value::Shared(crate::object::list::new(vec![]).object())],
            vec![],
        )
    }
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![a.value(1)],
        vec![],
    )?;
    let e = attr::get(c, &this, "_e")?;
    attr::set(c, &this, "_a", e)?;
    Ok(Value::None)
}
fn defaults(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    base::construct(c, &a.value(0), vec![a.value(1)], vec![])
}
fn rhs(c: &Ctx<'_>, _: &Args) -> Result<Value> {
    empty_column(c)
}

pub static INIT: Op = Op::method(
    "ZerothOrderActivation.__init__",
    "sympy.physics.biomechanics.activation.ZerothOrderActivation.__init__",
    "ZerothOrderActivation",
    &[pos("self", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    init,
)
.borrow_objects();
pub static DEFAULTS: Op = Op::method(
    "ZerothOrderActivation.with_defaults",
    "sympy.physics.biomechanics.activation.ZerothOrderActivation.with_defaults",
    "ZerothOrderActivation",
    &[pos("cls", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod()
.borrow_objects();
pub static RHS: Op = Op::method(
    "ZerothOrderActivation.rhs",
    "sympy.physics.biomechanics.activation.ZerothOrderActivation.rhs",
    "ZerothOrderActivation",
    &[pos("self", Ty::Any)],
    Ty::Any,
    rhs,
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics.activation.ZerothOrderActivation",
    name: "ZerothOrderActivation",
    module: MODULE,
    properties: &[
        Property {
            name: "order",
            get: zero,
            set: None,
        },
        Property {
            name: "state_vars",
            get: states,
            set: None,
        },
        Property {
            name: "x",
            get: states,
            set: None,
        },
        Property {
            name: "input_vars",
            get: inputs,
            set: None,
        },
        Property {
            name: "r",
            get: inputs,
            set: None,
        },
        Property {
            name: "constants",
            get: states,
            set: None,
        },
        Property {
            name: "p",
            get: states,
            set: None,
        },
        Property {
            name: "M",
            get: mass,
            set: None,
        },
        Property {
            name: "F",
            get: states,
            set: None,
        },
    ],
    methods: &[&INIT, &DEFAULTS, &RHS],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[
        &crate::ops::activation_object12::CLASS,
        &crate::ops::named_mixin9::CLASS,
    ],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_ops! {INIT,DEFAULTS,RHS}
crate::register_classes! {CLASS}
crate::register_shapes! {SHAPE}
crate::register_class_attrs! {ATTRS}
