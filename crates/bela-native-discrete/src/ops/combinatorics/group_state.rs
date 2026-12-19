//! Permutation groups as table values.
//!
//! A `PermutationGroup` is an opaque node over its generators (permutation
//! nodes). Its engine state (the base and strong generating set, SymPy's
//! cached properties, the random generators) is kept beside the node in a
//! registry keyed by the node's identity, so every adapter reaches the same
//! state from the node alone. Equal groups are one node and share it.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock, RwLock};
use std::sync::{RwLockReadGuard, RwLockWriteGuard};

use bela_combinatorics::group::PermGroup;
use bela_combinatorics::perm::Af;
use bela_matrices::expressions::permutation as node;
use bela_core::opaque::{ClassSpec, OpaqueClass, OpaqueDef, OpaqueKind, hooks};
use bela_core::{Context, Expr, Node, WeakExpr};

/// The engine state of one group.
pub struct GroupCell {
    pub g: PermGroup,
    revision: u64,
}

/// A shared handle on a group's state.
#[derive(Clone)]
pub struct GroupRef(Arc<RwLock<GroupCell>>);

impl GroupRef {
    fn new(g: PermGroup) -> GroupRef {
        GroupRef(Arc::new(RwLock::new(GroupCell { g, revision: 0 })))
    }

    // No host callbacks with a guard held. Use `with_callbacks` for algorithms
    // that call the runtime (including overridable random draws), and
    // `with_two` whenever an algorithm needs two guards at once.
    pub fn borrow(&self) -> RwLockReadGuard<'_, GroupCell> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    pub fn borrow_mut(&self) -> RwLockWriteGuard<'_, GroupCell> {
        let mut cell = self.0.write().unwrap_or_else(|e| e.into_inner());
        cell.revision = cell.revision.wrapping_add(1);
        cell
    }

    /// A copy of the state.
    pub fn snapshot(&self) -> PermGroup {
        self.borrow().g.clone()
    }

    /// Acquire both guards in a consistent order, regardless of operand order.
    pub fn with_two<T>(&self, other: &Self, f: impl FnOnce(&mut PermGroup, &mut PermGroup) -> T) -> T {
        let a = Arc::as_ptr(&self.0);
        let b = Arc::as_ptr(&other.0);
        if a == b {
            let mut left = self.borrow_mut();
            let mut right = left.g.clone();
            f(&mut left.g, &mut right)
        } else if a < b {
            let mut left = self.borrow_mut();
            let mut right = other.borrow_mut();
            f(&mut left.g, &mut right.g)
        } else {
            let mut right = other.borrow_mut();
            let mut left = self.borrow_mut();
            f(&mut left.g, &mut right.g)
        }
    }

    /// Run a callback-capable algorithm on an owned snapshot. Callbacks may
    /// reenter this very group or run on a different thread. Never replay a
    /// callback to resolve a conflict: it can have arbitrary side effects.
    pub fn with_callbacks<T>(&self, f: impl FnOnce(&mut PermGroup) -> T) -> T {
        let (mut working, revision, initial_pool) = {
            let current = self.borrow();
            (current.g.clone(), current.revision, current.g.random_gens.clone())
        };
        let result = f(&mut working);
        let mut current = self.0.write().unwrap_or_else(|e| e.into_inner());
        if current.revision == revision {
            current.g = working;
            current.revision = current.revision.wrapping_add(1);
        } else if working.random_gens != initial_pool
            && current.g.random_gens == initial_pool
            && current.g.degree == working.degree
            && current.g.gens == working.gens
        {
            // A callback (e.g. an order query) may have populated other caches.
            // Keep those writes, without restarting the product-replacement
            // stream on every such callback. A competing pool update wins.
            current.g.random_gens = working.random_gens;
            current.revision = current.revision.wrapping_add(1);
        }
        result
    }
}

struct Entry {
    node: WeakExpr,
    state: GroupRef,
}

struct Registry {
    map: HashMap<usize, Entry>,
    sweep_at: usize,
}

static REGISTRY: LazyLock<Mutex<Registry>> = LazyLock::new(|| {
    Mutex::new(Registry {
        map: HashMap::new(),
        sweep_at: 64,
    })
});

fn registry() -> MutexGuard<'static, Registry> {
    REGISTRY.lock().unwrap_or_else(|e| e.into_inner())
}

fn insert(r: &mut Registry, e: &Expr, state: GroupRef) {
    if r.map.len() >= r.sweep_at {
        r.map.retain(|_, entry| entry.node.is_alive());
        r.sweep_at = (2 * r.map.len()).max(64);
    }
    r.map.insert(
        e.id(),
        Entry {
            node: e.downgrade(),
            state,
        },
    );
}

fn lookup(r: &Registry, e: &Expr) -> Option<GroupRef> {
    r.map
        .get(&e.id())
        .filter(|entry| entry.node.is_alive())
        .map(|entry| entry.state.clone())
}

/// The generators of a group node, if `e` is one.
pub fn generators(e: &Expr) -> Option<Vec<Af>> {
    let Node::Opaque(class, args) = e.node() else {
        return None;
    };
    if class.name() != "PermutationGroup" || args.is_empty() {
        return None;
    }
    args.iter().map(node::array_form).collect()
}

/// The state of the group node `e` (built from its generators when it has
/// none yet); `None` when `e` is not a group.
pub fn state(e: &Expr) -> Option<GroupRef> {
    if let Some(st) = lookup(&registry(), e) {
        return Some(st);
    }
    let gens = generators(e)?;
    let st = GroupRef::new(PermGroup::from_gens(gens));
    let mut r = registry();
    if let Some(found) = lookup(&r, e) {
        return Some(found);
    }
    insert(&mut r, e, st.clone());
    Some(st)
}

/// Give the group node `e` the state `g`, replacing what it had.
pub fn attach(e: &Expr, g: PermGroup) -> GroupRef {
    let st = GroupRef::new(g);
    insert(&mut registry(), e, st.clone());
    st
}

/// Give the group node `e` the state `g` unless it has one.
pub fn attach_new(e: &Expr, g: PermGroup) -> GroupRef {
    let mut r = registry();
    if let Some(found) = lookup(&r, e) {
        return found;
    }
    let st = GroupRef::new(g);
    insert(&mut r, e, st.clone());
    st
}

static HOST_CLASS: OnceLock<OpaqueClass> = OnceLock::new();

/// The host's `PermutationGroup` class, which group nodes are built with.
pub fn set_group_class(c: OpaqueClass) {
    let _ = HOST_CLASS.set(c);
}

struct NativeGroup;

impl OpaqueDef for NativeGroup {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn free_symbols(&self, _: &Expr) -> Option<Vec<Expr>> {
        Some(vec![])
    }
    fn str(&self, e: &Expr) -> Option<String> {
        let gens: Vec<String> = e
            .args()
            .iter()
            .map(|g| format!("    {}", bela_core::display::to_str(g)))
            .collect();
        Some(format!("PermutationGroup([\n{}])", gens.join(",\n")))
    }
}

/// The class of group nodes: the host's, or a native one for clients
/// that load no host classes.
pub fn group_class() -> &'static OpaqueClass {
    static NATIVE: OnceLock<OpaqueClass> = OnceLock::new();
    HOST_CLASS.get().unwrap_or_else(|| {
        NATIVE.get_or_init(|| {
            OpaqueClass::new(
                ClassSpec {
                    name: "PermutationGroup".into(),
                    class_key: (5, 0),
                    kind: OpaqueKind::Basic,
                    precedence: None,
                    given: vec![],
                    fact_hooks: 0,
                    hooks: hooks::STR | hooks::FREE_SYMBOLS,
                },
                Box::new(NativeGroup),
            )
            .expect("native permutation group has no assumptions")
        })
    })
}

/// The node of the group of class `cls` (default: [`group_class`]) on
/// `gens`.
pub fn group_node(
    ctx: &Context,
    cls: Option<&OpaqueClass>,
    gens: &[Af],
) -> bela_core::Result<Expr> {
    let args = gens
        .iter()
        .map(|g| node::permutation_node(ctx, g))
        .collect::<bela_core::Result<Vec<_>>>()?;
    ctx.opaque(cls.unwrap_or_else(|| group_class()), &args)
}

/// The group node holding the computed group `g`.
pub fn group_expr(ctx: &Context, g: PermGroup) -> bela_core::Result<Expr> {
    let e = group_node(ctx, None, &g.gens)?;
    attach(&e, g);
    Ok(e)
}
