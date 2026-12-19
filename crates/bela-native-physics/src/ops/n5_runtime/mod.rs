//! Physics decisions contributed through indexed runtime metadata, not backedges.
use bela_native_matrix_support::MatrixHost as _;
mod attributes;
mod import;
mod worker;

use crate::payload::{Attempt, Render, ValueProtocols};
use crate::registry::{ExprSelector, ExpressionRoute, RuntimeExtensions};
use crate::{Result, Value};
use bela_core::{Expr, Node};
use bela_physics::prelude::*;

fn text(e: &Expr, mode: Render) -> Result<Option<String>> {
    if matches!(mode, Render::Str)
        && bela_physics::quantum::is(e, bela_physics::quantum::QRole::GateIdentity)
    {
        let circuit = e.context().circuit_mul(e.args().to_vec());
        return Ok(Some(bela_core::display::to_str_checked(&circuit)?));
    }
    Ok(e.context().sq_text(e, matches!(mode, Render::Repr))?)
}
static PROTOCOLS: ValueProtocols<Expr> = ValueProtocols {
    mro: None,
    flags: crate::payload::ValueFlags::EMPTY,
    type_name: |_| "Expr",
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 5,
    render: |e, _, mode| match text(e, mode)? {
        Some(text) => Ok(text),
        None => Ok(bela_core::display::to_str_checked(e)?),
    },
    to_expr: |e, _| Ok(Some(e.clone())),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(|e, c, name| {
        Ok(match attributes::get(e, name, &|value| Ok(c.host.matrix(value)?.rows))? {
            Some(value) => Attempt::Handled(value),
            None => Attempt::Declined,
        })
    }),
    call_method: None,
    copy: |e, _, _, _| Ok(Value::Expr(e.clone())),
};
static QUANTUM_EXPAND: crate::runtime_services::QuantumExpand =
    <bela_core::Context as QuantumTensorproductContext>::q_expand;
static QUANTUM_EXPAND_SERVICE: crate::registry::Service = crate::registry::Service {
    key: crate::runtime_services::QUANTUM_EXPAND,
    value: &QUANTUM_EXPAND,
};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    services: &[&QUANTUM_EXPAND_SERVICE],
    expression_routes: &[
        ExpressionRoute {
            selector: ExprSelector::CompoundFamily(bela_core::ext::families::UNITS),
            priority: 100,
            protocols: &PROTOCOLS,
            worker_safe: |_| true,
            import: Some(import::unit),
            legacy_render: None,
            legacy_get_attr: Some(attributes::get),
        },
        ExpressionRoute {
            selector: ExprSelector::CompoundFamily(bela_core::ext::families::CONTROL),
            priority: 100,
            protocols: &PROTOCOLS,
            worker_safe: |e| !matches!(e.node(), Node::Compound(
                bela_physics::control::head::TRANSFER_FUNCTION_MATRIX, _
            )),
            import: None,
            legacy_render: None,
            legacy_get_attr: Some(attributes::get),
        },
        ExpressionRoute {
            selector: ExprSelector::CompoundFamily(bela_core::ext::families::SECOND_QUANT),
            priority: 100,
            protocols: &PROTOCOLS,
            worker_safe: |_| true,
            import: None,
            legacy_render: Some(text),
            legacy_get_attr: Some(attributes::get),
        },
        ExpressionRoute {
            selector: ExprSelector::Opaque,
            priority: 100,
            protocols: &PROTOCOLS,
            worker_safe: |_| true,
            import: None,
            legacy_render: Some(text),
            legacy_get_attr: Some(attributes::get),
        },
    ],
    simplify_guards: &[worker::safe],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }
