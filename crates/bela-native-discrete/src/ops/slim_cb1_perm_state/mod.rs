//! CB1 canonical permutation payloads and runtime-view metadata.
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use crate::{Ctx, Result, Value, shared::Shared};
use crate::object::{attr, poisoned};
use bela_combinatorics::{perm::Af, slim_cb1_perm::State};
use bela_core::{Error, Expr, Node, WeakExpr};

pub type Handle = Shared<State>;
static PROTOCOLS: crate::protocols::Protocols = crate::protocols::Protocols { name: "slim_cb1_perm", ..crate::protocols::Protocols::EMPTY };
struct Entry { node: WeakExpr, state: Handle, view_attached: bool }
struct Registry { entries: HashMap<usize, Entry>, sweep_at: usize }
static REGISTRY: LazyLock<Mutex<Registry>> = LazyLock::new(|| Mutex::new(Registry { entries: HashMap::new(), sweep_at: 64 }));
pub fn node(c: &Ctx<'_>, cls: &Value, af: &[usize]) -> Result<Value> {
    let node = match c.host.expression_node_class(cls)? {
        Some(class) => c.core.opaque(&class, &[c.core.str_atom(&bela_combinatorics::slim_cb1_perm::key(af))])?,
        None => bela_matrices::expressions::permutation::permutation_node(c.core, af)?,
    };
    Ok(Value::Expr(node))
}
pub fn new(af: Af) -> Handle { Shared::with_protocols("_PermState", &PROTOCOLS, State::new(af)) }
pub fn attach(node: &Expr, state: Handle, view_attached: bool) -> Result<()> {
    let mut r = REGISTRY.lock().map_err(poisoned)?;
    if r.entries.len() >= r.sweep_at { r.entries.retain(|_, entry| entry.node.is_alive()); r.sweep_at = (2 * r.entries.len()).max(64); }
    r.entries.insert(node.id(), Entry { node: node.downgrade(), state, view_attached });
    Ok(())
}
fn lookup(node: &Expr) -> Result<Option<(Handle, bool)>> {
    Ok(REGISTRY.lock().map_err(poisoned)?.entries.get(&node.id()).filter(|entry| entry.node.is_alive()).map(|e| (e.state.clone(), e.view_attached)))
}
pub fn node_af(node: &Expr) -> Option<Af> {
    let Node::Opaque(_, args) = node.node() else { return None; };
    let Node::Str(s) = args.first()?.node() else { return None; };
    Some(if s.is_empty() { Vec::new() } else { s.split(',').map(|x| x.parse().unwrap_or(0)).collect() })
}
pub fn expression(c: &Ctx<'_>, obj: &Value) -> Result<Expr> {
    if let Value::Expr(e) = obj { return Ok(e.clone()); }
    c.host.convert(c.core, obj)
}
pub fn handle(c: &Ctx<'_>, obj: &Value) -> Result<Handle> {
    let shared = if let Value::Shared(object) = obj { Some(object.clone()) } else { c.host.shared_object(obj)? };
    shared.and_then(|s| s.typed::<State>()).ok_or_else(|| Error::Type(format!("'{}' object cannot be converted to '_PermState'", c.host.type_name(obj))).into())
}
pub fn state(c: &Ctx<'_>, obj: &Value) -> Result<Handle> {
    if c.host.exports_containers() {
        match attr::get(c, obj, "_p") {
            Ok(value) => {
                let state = handle(c, &value)?;
                attach(&expression(c, obj)?, state.clone(), true)?;
                return Ok(state);
            }
            Err(error) if c.host.is_attribute_error(&error) => (),
            Err(error) => return Err(error),
        }
    }
    let node = expression(c, obj)?;
    let existing = lookup(&node)?;
    // A deleted Python _p starts fresh, just as the old lazy view did. A
    // C-created record, however, is adopted by its first runtime view.
    let state = match existing {
        Some((state, attached)) if !c.host.exports_containers() || !attached => state,
        _ => new(node_af(&node).ok_or_else(|| Error::Type("not a Permutation".into()))?),
    };
    if c.host.exports_containers() { attr::set(c, obj, "_p", Value::Shared(state.object()))?; }
    attach(&node, state.clone(), c.host.exports_containers())?;
    Ok(state)
}
pub fn constructed(c: &Ctx<'_>, value: Value, af: Af) -> Result<Value> {
    let node = expression(c, &value)?;
    let state = new(af);
    attach(&node, state.clone(), c.host.exports_containers())?;
    if c.host.exports_containers() { attr::set(c, &value, "_p", Value::Shared(state.object()))?; }
    Ok(value)
}
