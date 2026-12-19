//! Mechanics' abstract equation-method interface on the general object model.
//!
//! Abstract pass bodies remain directly callable. Python installs their ABC
//! markers and recomputes abstract methods; native construction reads the same
//! class attribute (or the source frozenset before a runtime installs it).

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::{ClassAttrs, ClassSpec};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
use bela_core::Error;

crate::register_ops! {
    METHODS_Q,
    METHODS_U,
    METHODS_BODIES,
    METHODS_LOADS,
    METHODS_MASS_MATRIX,
    METHODS_FORCING,
    METHODS_MASS_MATRIX_FULL,
    METHODS_FORCING_FULL,
    METHODS_FORM_EOMS,
}

/// `q(self)`
pub static METHODS_Q: Op = Op::method(
    "_Methods.q",
    "sympy.physics.mechanics.method._Methods.q",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_q,
)
.borrow_objects();

pub fn methods_q(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `u(self)`
pub static METHODS_U: Op = Op::method(
    "_Methods.u",
    "sympy.physics.mechanics.method._Methods.u",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_u,
)
.borrow_objects();

pub fn methods_u(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `bodies(self)`
pub static METHODS_BODIES: Op = Op::method(
    "_Methods.bodies",
    "sympy.physics.mechanics.method._Methods.bodies",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_bodies,
)
.borrow_objects();

pub fn methods_bodies(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `loads(self)`
pub static METHODS_LOADS: Op = Op::method(
    "_Methods.loads",
    "sympy.physics.mechanics.method._Methods.loads",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_loads,
)
.borrow_objects();

pub fn methods_loads(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `mass_matrix(self)`
pub static METHODS_MASS_MATRIX: Op = Op::method(
    "_Methods.mass_matrix",
    "sympy.physics.mechanics.method._Methods.mass_matrix",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_mass_matrix,
)
.borrow_objects();

pub fn methods_mass_matrix(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `forcing(self)`
pub static METHODS_FORCING: Op = Op::method(
    "_Methods.forcing",
    "sympy.physics.mechanics.method._Methods.forcing",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_forcing,
)
.borrow_objects();

pub fn methods_forcing(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `mass_matrix_full(self)`
pub static METHODS_MASS_MATRIX_FULL: Op = Op::method(
    "_Methods.mass_matrix_full",
    "sympy.physics.mechanics.method._Methods.mass_matrix_full",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_mass_matrix_full,
)
.borrow_objects();

pub fn methods_mass_matrix_full(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `forcing_full(self)`
pub static METHODS_FORCING_FULL: Op = Op::method(
    "_Methods.forcing_full",
    "sympy.physics.mechanics.method._Methods.forcing_full",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_forcing_full,
)
.borrow_objects();

pub fn methods_forcing_full(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Ok(Value::None)
}

/// `_form_eoms(self)`
pub static METHODS_FORM_EOMS: Op = Op::method(
    "_Methods._form_eoms",
    "sympy.physics.mechanics.method._Methods._form_eoms",
    "_Methods",
    &[pos("self", Ty::Any)],
    Ty::Any,
    methods_form_eoms,
)
.borrow_objects();

pub fn methods_form_eoms(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let _ = (c, a);
    Err(Error::NotImplemented("Subclasses must implement this.".into()).into())
}

pub static METHODS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.method._Methods",
    name: "_Methods",
    module: "sympy.physics.mechanics.method",
    properties: &[],
    methods: &[
        &METHODS_Q,
        &METHODS_U,
        &METHODS_BODIES,
        &METHODS_LOADS,
        &METHODS_MASS_MATRIX,
        &METHODS_FORCING,
        &METHODS_MASS_MATRIX_FULL,
        &METHODS_FORCING_FULL,
        &METHODS_FORM_EOMS,
    ],
};
pub static METHODS_ATTRS: ClassAttrs = ClassAttrs {
    class: &METHODS,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(vec![
            Value::str("q"),
            Value::str("u"),
            Value::str("bodies"),
            Value::str("loads"),
            Value::str("mass_matrix"),
            Value::str("forcing"),
            Value::str("mass_matrix_full"),
            Value::str("forcing_full"),
        ])
    })],
};
crate::register_classes! { METHODS, }
crate::register_class_attrs! { METHODS_ATTRS, }
