//! Shared-table operations of `sympy.combinatorics.rewritingsystem_fsm` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::class::ClassSpec;
use crate::object::{attr, dict, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::value::Value;

/// `__init__(self, name, state_machine, state_type=None, rh_rule=None)`
pub static STATE_INIT: Op = Op::method(
    "State.__init__",
    "sympy.combinatorics.rewritingsystem_fsm.State.__init__",
    "State",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("state_machine", Ty::Any),
        opt("state_type", Ty::Any, Lit::None),
        opt("rh_rule", Ty::Any, Lit::None),
    ],
    Ty::Any,
    state_init,
)
.borrow_objects();

fn state_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "name", a.value(1))?;
    attr::set(
        c,
        &this,
        "transitions",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )?;
    attr::set(c, &this, "state_machine", a.value(2))?;
    let state_type = slot::get_item(c, &a.value(3), &Value::int(0))?;
    attr::set(c, &this, "state_type", state_type)?;
    attr::set(c, &this, "rh_rule", a.value(4))?;
    Ok(Value::None)
}

/// `add_transition(self, letter, state)`
pub static STATE_ADD_TRANSITION: Op = Op::method(
    "State.add_transition",
    "sympy.combinatorics.rewritingsystem_fsm.State.add_transition",
    "State",
    &[
        pos("self", Ty::Any),
        pos("letter", Ty::Any),
        pos("state", Ty::Any),
    ],
    Ty::Any,
    state_add_transition,
)
.borrow_objects();

fn state_add_transition(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let transitions = attr::get(c, &a.value(0), "transitions")?;
    slot::set_item(c, &transitions, a.value(1), a.value(2))?;
    Ok(Value::None)
}

crate::register_ops! {
    STATE_INIT,
    STATE_ADD_TRANSITION,
    STATEMACHINE_INIT,
    STATEMACHINE_REPR,
    STATEMACHINE_ADD_STATE,
}

/// `__init__(self, name, automaton_alphabet)`
pub static STATEMACHINE_INIT: Op = Op::method(
    "StateMachine.__init__",
    "sympy.combinatorics.rewritingsystem_fsm.StateMachine.__init__",
    "StateMachine",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("automaton_alphabet", Ty::Any),
    ],
    Ty::Any,
    statemachine_init,
)
.borrow_objects();

fn statemachine_init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    attr::set(c, &this, "name", a.value(1))?;
    attr::set(c, &this, "automaton_alphabet", a.value(2))?;
    attr::set(
        c,
        &this,
        "states",
        Value::Shared(dict::new(dict::Flavor::Dict).object()),
    )?;
    attr::call_kw(
        c,
        &this,
        "add_state",
        vec![Value::str("start")],
        vec![("state_type".into(), Value::str("s"))],
    )?;
    Ok(Value::None)
}

/// `__repr__(self)`
pub static STATEMACHINE_REPR: Op = Op::method(
    "StateMachine.__repr__",
    "sympy.combinatorics.rewritingsystem_fsm.StateMachine.__repr__",
    "StateMachine",
    &[pos("self", Ty::Any)],
    Ty::Any,
    statemachine_repr,
)
.borrow_objects();

fn statemachine_repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let name = attr::get(c, &a.value(0), "name")?;
    Ok(Value::str(&c.host.format_object(&name)?))
}

/// `add_state(self, state_name, state_type=None, rh_rule=None)`
pub static STATEMACHINE_ADD_STATE: Op = Op::method(
    "StateMachine.add_state",
    "sympy.combinatorics.rewritingsystem_fsm.StateMachine.add_state",
    "StateMachine",
    &[
        pos("self", Ty::Any),
        pos("state_name", Ty::Any),
        opt("state_type", Ty::Any, Lit::None),
        opt("rh_rule", Ty::Any, Lit::None),
    ],
    Ty::Any,
    statemachine_add_state,
)
.borrow_objects();

fn statemachine_add_state(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let new_state = c.host.call_function(
        "sympy_bela.combinatorics.rewritingsystem_fsm",
        "State",
        vec![a.value(1), a.value(0), a.value(2), a.value(3)],
        vec![],
    )?;
    let states = attr::get(c, &a.value(0), "states")?;
    slot::set_item(c, &states, a.value(1), new_state)?;
    Ok(Value::None)
}

pub static STATE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.combinatorics.rewritingsystem_fsm.State",
    name: "State",
    module: "sympy.combinatorics.rewritingsystem_fsm",
    properties: &[],
    methods: &[&STATE_INIT, &STATE_ADD_TRANSITION],
};
pub static MACHINE_CLASS: ClassSpec = ClassSpec {
    key: "sympy.combinatorics.rewritingsystem_fsm.StateMachine",
    name: "StateMachine",
    module: "sympy.combinatorics.rewritingsystem_fsm",
    properties: &[],
    methods: &[
        &STATEMACHINE_INIT,
        &STATEMACHINE_REPR,
        &STATEMACHINE_ADD_STATE,
    ],
};
