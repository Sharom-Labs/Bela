//! Native physics attribute policies, with explicit decline.
use crate::{Result, Value};
use bela_core::{Expr, Node};
use bela_physics::prelude::*;
use bela_physics::quantum::{QRole, registry};

pub fn get(
    e: &Expr,
    name: &str,
    rows: &dyn Fn(&Value) -> Result<usize>,
) -> Result<Option<Value>> {
    // Generic args precedes nominal quantum MRO binding in the old host.
    if name == "args" {
        return Ok(None);
    }
    if name == "gate" && registry::is(e, QRole::CGate) {
        return e.context().gate_gate(e).map(Value::Expr).map(Some).map_err(Into::into);
    }
    match (e.node(), name) {
        (
            Node::Compound(
                bela_physics::units::head::QUANTITY
                | bela_physics::units::head::PHYSICAL_CONSTANT
                | bela_physics::units::head::DIMENSION,
                storage,
            ),
            "name",
        ) => return Ok(Some(Value::Expr(storage[0].clone()))),
        _ => {}
    }
    // Retained methods own the genuine receiver; overrides remain host-owned.
    if let Some(info) = registry::info(e)
        && !info.defines(name)
        && !info.defines("__getattribute__")
    {
        for role in &info.roles {
            if let Some(operation) = crate::methods_of(role.name()).find(|operation| {
                !operation.classmethod && !operation.staticmethod
                    && operation.name.rsplit('.').next() == Some(name)
            }) {
                return Ok(Some(crate::object::callable::bound(Value::Expr(e.clone()), operation)));
            }
        }
    }
    let fields: Option<&[&str]> = match registry::role(e) {
        Some(QRole::CG | QRole::Wigner3j) => Some(&["j1", "m1", "j2", "m2", "j3", "m3"]),
        Some(QRole::Wigner6j) => Some(&["j1", "j2", "j12", "j3", "j", "j23"]),
        Some(QRole::RkGate) => Some(&["targets", "k"]),
        Some(QRole::Wigner9j) => {
            Some(&["j1", "j2", "j12", "j3", "j4", "j34", "j13", "j24", "j"])
        }
        _ => None,
    };
    if let Some(fields) = fields {
        if name == "is_symbolic" {
            return Ok(Some(Value::Bool(!e.args().iter().all(bela_core::assume::is_number))));
        }
        if let Some(i) = fields.iter().position(|s| *s == name) {
            return Ok(Some(Value::Expr(e.args()[i].clone())));
        }
    }
    if name == "var"
        && matches!(e.node(), Node::Compound(bela_core::Compound::Ext(
            bela_core::ext::ExtHead { family: bela_core::ext::families::CONTROL, .. }
        ), _))
    {
        return Ok(Some(Value::Expr(e.context().control_var(e)?.clone())));
    }
    // Standalone C owns these fields; runtime wrappers still use real fields.
    if matches!(e.node(), Node::Compound(bela_physics::control::head::STATE_SPACE, _)) {
        if let Some(i) = ["_A", "_B", "_C", "_D"].iter().position(|n| *n == name) {
            return Ok(Some(Value::Expr(e.args()[i].clone())));
        }
        if name == "num_states" {
            return Ok(Some(Value::int(rows(&Value::Expr(e.args()[0].clone()))? as i64)));
        }
    }
    Ok(None)
}
