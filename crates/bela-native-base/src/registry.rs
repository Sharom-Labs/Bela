//! Immutable owner contributions, composed by the facade's existing link hook.
//! This module contains metadata/transport only, never engine installation.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::payload::{Attempt, CapabilitySpec, PayloadDescriptor, ValueProtocols};
use crate::{Ctx, NativeError, Op, Result, Value};

pub struct NativeRegistry {
    pub operations: &'static [&'static Op],
    pub extensions: &'static [&'static RuntimeExtensions],
    /// N0's formatter group travels through the existing hook, not a new
    /// dynamically visible bela_* symbol.
    pub runtime_object_repr_groups: &'static [&'static [&'static crate::runtime_object::Repr]],
}
/// Immutable, typed helper metadata supplied by an owner. No runtime values,
/// context state, host callbacks or newly boxed payloads are stored here.
pub struct Service {
    pub key: &'static str,
    pub value: &'static (dyn std::any::Any + Send + Sync),
}

/// Immutable legacy storage-protocol contribution. The runtime indexes
/// TypeIds but never names or downcasts the owner's concrete storage.
pub struct SharedProtocolRoute {
    pub storage_type: fn() -> std::any::TypeId,
    pub protocols: &'static crate::protocols::Protocols,
}
pub struct ItemRoute {
    pub key: &'static str,
    pub native: fn(&Ctx<'_>, &Value, &Value) -> Result<Attempt<Value>>,
}
pub struct RuntimeExtensions {
    /// Generic readers preserve the original caller context and leases.
    pub context_readers: &'static [&'static crate::context_bridge::Reader],
    pub item_routes: &'static [ItemRoute],
    pub shared_protocols: &'static [SharedProtocolRoute],
    // prep-N14: result-policy callbacks use kernel values only.
    pub power_result_none: &'static [fn(
        &bela_core::Result<bela_core::Expr>,
        &bela_core::Expr,
        &bela_core::Expr,
    ) -> bool],
    // prep-N4: compatibility renderers keyed by immutable kernel tags.
    pub legacy_expression_reprs: &'static [(
        bela_core::Compound,
        fn(&bela_core::Expr) -> Result<String>,
    )],
    // prep-N14: owner-selected receivers for the existing host simplify callback.
    pub simplify_receivers: &'static [bela_core::Compound],
    pub payloads: &'static [&'static PayloadDescriptor],
    pub capabilities: &'static [&'static CapabilitySpec],
    pub expression_routes: &'static [ExpressionRoute],
    pub record_schemas: &'static [&'static crate::record::RecordSchema],
    pub function_providers: &'static [FunctionProvider],
    pub legacy_routes: &'static [LegacyRoute],
    pub error_rules: &'static [ErrorRule],
    /// The old explicit class prefix, independent of module discovery order.
    pub legacy_classes: &'static [LegacyClass],
    // prep-N7: selected once; no engine type in the runtime callback contract.
    pub stream_services: Option<&'static crate::stream::Services>,
    // prep-N10: aliases retain canonical engine classes after host publication.
    pub node_class_aliases: &'static [NodeClassAlias],
    // prep-N6: native construction and bound opaque receivers are owner policy.
    pub native_constructors: &'static [NativeConstructor],
    pub opaque_attributes: &'static [fn(&bela_core::Expr, &str) -> Option<Value>],
    // prep-N8: optional owner callback, no new Host methods.
    pub printing: Option<crate::printing_service::PrintProvider>,
    // prep-N12: immutable owner behavior; no new Host method or math dispatcher.
    pub derivative_services: Option<&'static crate::derivative_policy::Services>,
    pub entry_planners: &'static [&'static EntryPlanner],
    // prep-N13: closed legacy snapshot formatters move without adding public groups.
    pub snapshot_reprs: &'static [&'static crate::runtime_object::Repr],
    // prep-N13: legacy C text can differ from the canonical exception message.
    pub legacy_error_messages: &'static [fn(&bela_core::Error) -> Option<String>],
    // prep-N5: legacy builtin-container layout, with neutral runtime storage.
    pub owned_containers: &'static [&'static crate::owned_data::Policy],
    // prep-N5: host-sensitive batch certification, only at worker entry.
    pub simplify_guards: &'static [fn(&Ctx<'_>, &[bela_core::Expr]) -> bool],
    // prep-n3: neutral owner helpers; no operation-crate dependency in base.
    pub services: &'static [&'static Service],
}
impl RuntimeExtensions {
    pub const EMPTY: Self = Self {
        context_readers: &[],
        item_routes: &[],
        shared_protocols: &[],
        power_result_none: &[],
        legacy_expression_reprs: &[],
        simplify_receivers: &[],
        payloads: &[],
        capabilities: &[],
        expression_routes: &[],
        record_schemas: &[],
        function_providers: &[],
        legacy_routes: &[],
        error_rules: &[],
        legacy_classes: &[],
        // prep-N7
        stream_services: None,
        // prep-N10
        node_class_aliases: &[],
        // prep-N6
        native_constructors: &[],
        opaque_attributes: &[],
        // prep-N8
        printing: None,
        // prep-N12
        derivative_services: None,
        entry_planners: &[],
        snapshot_reprs: &[],
        legacy_error_messages: &[],
        owned_containers: &[],
        simplify_guards: &[],
        services: &[],
    };
}
pub enum ExprSelector {
    Fallback {
        key: &'static str,
        accepts: fn(&bela_core::Expr) -> bool,
    },
    // prep-N4: immutable kernel opaque metadata (no tensor names/types here).
    OpaqueShape {
        name: &'static str,
        arity: usize,
    },
    Compound(bela_core::Compound),
    // prep-N5: open kernel families and dynamic opaque-class owners.
    CompoundFamily(bela_core::ext::FamilyId),
    Opaque,
    Function(fn() -> bela_core::raw::FunctionRef),
}
pub struct ExpressionRoute {
    pub selector: ExprSelector,
    pub priority: u16,
    pub protocols: &'static ValueProtocols<bela_core::Expr>,
    pub worker_safe: fn(&bela_core::Expr) -> bool,
    pub import: Option<fn(&bela_core::Context, &bela_core::Expr) -> Result<bela_core::Expr>>,
    // prep-N5: the legacy Value renderer uses the expression's retained context.
    pub legacy_render:
        Option<fn(&bela_core::Expr, crate::payload::Render) -> Result<Option<String>>>,
    // Context-free Host entry: preserve its actual host's existing size service,
    // rather than silently substituting NativeHost for an overriding adapter.
    pub legacy_get_attr: Option<
        fn(&bela_core::Expr, &str, &dyn Fn(&Value) -> Result<usize>) -> Result<Option<Value>>,
    >,
}
pub struct FunctionProvider {
    pub key: &'static str,
    pub lookup: fn(&str) -> Option<bela_core::raw::FunctionRef>,
}
pub struct LegacyRoute {
    pub key: &'static str,
    pub decode: fn(&Ctx<'_>, &Op, usize, &bela_core::Expr) -> Result<Attempt<Value>>,
    pub project: fn(&Ctx<'_>, &Value) -> Result<Attempt<bela_core::Expr>>,
}
pub struct ErrorRule {
    pub key: &'static str,
    pub classify: fn(&bela_core::Error) -> Option<NativeError>,
}
// prep-N10: neutral metadata; no engine installation or Host method.
// prep-N6: select before moving arguments, preserving ownership/drop order.
pub struct NativeConstructor {
    pub accepts: fn(&Value) -> bool,
    pub construct: fn(&Ctx<'_>, &Value, Vec<Value>) -> Result<Value>,
}
/// A service converting a symbol given for a `domain` parameter of a
/// by-name call (`domain=QQ`) to the domain value it names.
pub struct SymbolValue(pub fn(&bela_core::Expr) -> Option<Value>);
pub struct NodeClassAlias {
    pub canonical: fn() -> bela_core::opaque::OpaqueClass,
    pub class: &'static crate::object::class::ClassSpec,
}
pub struct LegacyClass {
    pub order: u16,
    pub class: &'static crate::object::class::ClassSpec,
}

unsafe extern "Rust" {
    #[link_name = "bela_native_op_table"]
    pub safe static REGISTRY: &'static NativeRegistry;
}

/// Validate keys once, while metadata indexes are first constructed. No mutable
/// domain state or import-side-effect registration is stored here.
pub fn extensions() -> &'static [&'static RuntimeExtensions] {
    static VALID: OnceLock<()> = OnceLock::new();
    VALID.get_or_init(|| {
        let (
            mut payloads,
            mut capabilities,
            mut records,
            mut functions,
            mut legacy,
            mut errors,
            mut classes,
        ) = (
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
            HashSet::new(),
        );
        let mut services = HashSet::new();
        let mut items = HashSet::new();
        for bundle in REGISTRY.extensions {
            for route in bundle.item_routes {
                assert!(
                    items.insert(route.key),
                    "duplicate retained item route {}",
                    route.key
                );
            }
            for service in bundle.services {
                assert!(
                    services.insert(service.key),
                    "duplicate native service {}",
                    service.key
                );
            }
            for p in bundle.payloads {
                assert!(
                    payloads.insert(p.spec().key),
                    "duplicate native payload {}",
                    p.spec().key
                );
            }
            for p in bundle.capabilities {
                assert!(
                    capabilities.insert(p.key),
                    "duplicate native capability {}",
                    p.key
                );
            }
            for p in bundle.record_schemas {
                assert!(records.insert(p.key), "duplicate native record {}", p.key);
            }
            for p in bundle.function_providers {
                assert!(
                    functions.insert(p.key),
                    "duplicate native function provider {}",
                    p.key
                );
            }
            for p in bundle.legacy_routes {
                assert!(
                    legacy.insert(p.key),
                    "duplicate native legacy route {}",
                    p.key
                );
            }
            for p in bundle.error_rules {
                assert!(
                    errors.insert(p.key),
                    "duplicate native error rule {}",
                    p.key
                );
            }
            for p in bundle.legacy_classes {
                assert!(
                    classes.insert(p.order),
                    "duplicate legacy class order {}",
                    p.order
                );
            }
        }
    });
    REGISTRY.extensions
}

/// Typed immutable services in deterministic extension-discovery order.
pub fn services<T: std::any::Any + Send + Sync>() -> impl Iterator<Item = &'static T> {
    extensions()
        .iter()
        .flat_map(|bundle| bundle.services.iter())
        .filter_map(|service| service.value.downcast_ref::<T>())
}

/// A uniquely keyed helper; the requesting runtime caches only its metadata.
pub fn service<T: std::any::Any + Send + Sync>(key: &str) -> Option<&'static T> {
    extensions()
        .iter()
        .flat_map(|bundle| bundle.services.iter())
        .find(|service| service.key == key)
        .and_then(|service| service.value.downcast_ref::<T>())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum ExprKey {
    Compound(bela_core::Compound),
    Family(bela_core::ext::FamilyId),
    Opaque,
    Builtin(bela_core::Func),
    Head(u64),
}
fn function_key(function: &bela_core::raw::FunctionRef) -> ExprKey {
    match function {
        bela_core::raw::FunctionRef::Builtin(function) => ExprKey::Builtin(*function),
        bela_core::raw::FunctionRef::Head(head) => ExprKey::Head(head.id()),
    }
}
type OpaqueByName = HashMap<&'static str, HashMap<usize, Vec<&'static ExpressionRoute>>>;
struct OpaqueIndex {
    by_name: OpaqueByName,
    fallback: Vec<&'static ExpressionRoute>,
}
impl OpaqueIndex {
    fn new(routes: impl IntoIterator<Item = &'static ExpressionRoute>) -> Self {
        let mut by_name = OpaqueByName::new();
        let mut fallback = Vec::new();
        for route in routes {
            match route.selector {
                ExprSelector::OpaqueShape { name, arity } => {
                    by_name
                        .entry(name)
                        .or_default()
                        .entry(arity)
                        .or_default()
                        .push(route);
                }
                ExprSelector::Opaque => fallback.push(route),
                _ => {}
            }
        }
        fn order(routes: &mut [&'static ExpressionRoute]) {
            routes.sort_by_key(|route| route.priority);
            assert!(
                routes
                    .windows(2)
                    .all(|pair| pair[0].priority != pair[1].priority),
                "ambiguous native opaque route priority"
            );
        }
        order(&mut fallback);
        for arities in by_name.values_mut() {
            for routes in arities.values_mut() {
                routes.extend(fallback.iter().copied());
                order(routes);
            }
        }
        Self { by_name, fallback }
    }
    fn get(&self, name: &str, arity: usize) -> &[&'static ExpressionRoute] {
        self.by_name
            .get(name)
            .and_then(|arities| arities.get(&arity))
            .map_or(self.fallback.as_slice(), Vec::as_slice)
    }
}
/// Indexed by kernel tag/head. Integers, symbols and the other static scalar
/// kinds return before initializing or consulting an owner index.
pub fn expression_routes(expression: &bela_core::Expr) -> &'static [&'static ExpressionRoute] {
    // Exact-shape and generic opaque contributions compose in priority order.
    // A shape miss must retain the existing generic owner policies.
    if let bela_core::Node::Opaque(class, args) = expression.node() {
        let fallback = fallback_routes(expression);
        if !fallback.is_empty() {
            return fallback;
        }
        static OPAQUE: OnceLock<OpaqueIndex> = OnceLock::new();
        return OPAQUE
            .get_or_init(|| {
                OpaqueIndex::new(
                    extensions()
                        .iter()
                        .flat_map(|bundle| bundle.expression_routes),
                )
            })
            .get(class.name(), args.len());
    }
    let key = match expression.node() {
        bela_core::Node::Compound(kind, _) => ExprKey::Compound(*kind),
        bela_core::Node::Func(function, _) => ExprKey::Builtin(*function),
        bela_core::Node::Apply(head, _) => ExprKey::Head(head.id()),
        bela_core::Node::Opaque(..) => ExprKey::Opaque,
        _ => return &[],
    };
    static INDEX: OnceLock<HashMap<ExprKey, Vec<&'static ExpressionRoute>>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index: HashMap<ExprKey, Vec<&'static ExpressionRoute>> = HashMap::new();
            for route in extensions()
                .iter()
                .flat_map(|bundle| bundle.expression_routes)
            {
                let key = match route.selector {
                    ExprSelector::OpaqueShape { .. } | ExprSelector::Fallback { .. } => continue,
                    ExprSelector::Compound(kind) => ExprKey::Compound(kind),
                    ExprSelector::CompoundFamily(family) => ExprKey::Family(family),
                    ExprSelector::Opaque => ExprKey::Opaque,
                    ExprSelector::Function(function) => function_key(&function()),
                };
                index.entry(key).or_default().push(route);
            }
            // prep-N5: exact heads and family policies retain explicit priority.
            let families: HashMap<_, _> = index
                .iter()
                .filter_map(|(key, routes)| {
                    if let ExprKey::Family(family) = key {
                        Some((*family, routes.clone()))
                    } else {
                        None
                    }
                })
                .collect();
            for (key, routes) in index.iter_mut() {
                if let ExprKey::Compound(bela_core::Compound::Ext(head)) = key
                    && let Some(family) = families.get(&head.family)
                {
                    routes.extend(family.iter().copied());
                }
            }
            for routes in index.values_mut() {
                routes.sort_by_key(|route| route.priority);
                assert!(
                    routes
                        .windows(2)
                        .all(|pair| pair[0].priority != pair[1].priority),
                    "ambiguous native expression route priority"
                );
            }
            index
        })
        .get(&key)
        .or_else(|| match key {
            ExprKey::Compound(bela_core::Compound::Ext(head)) => INDEX
                .get()
                .expect("initialized routes")
                .get(&ExprKey::Family(head.family)),
            _ => None,
        })
        .map_or_else(|| fallback_routes(expression), Vec::as_slice)
}

fn fallback_routes(expression: &bela_core::Expr) -> &'static [&'static ExpressionRoute] {
    type Entry = (
        &'static ExpressionRoute,
        &'static [&'static ExpressionRoute],
    );
    static FALLBACKS: OnceLock<Vec<Entry>> = OnceLock::new();
    let entries = FALLBACKS.get_or_init(|| {
        let mut routes = extensions()
            .iter()
            .flat_map(|b| b.expression_routes)
            .filter(|r| matches!(r.selector, ExprSelector::Fallback { .. }))
            .collect::<Vec<_>>();
        routes.sort_by_key(|r| r.priority);
        let mut keys = HashSet::new();
        let mut priorities = HashSet::new();
        for route in &routes {
            assert!(
                priorities.insert(route.priority),
                "ambiguous expression fallback priority"
            );
            if let ExprSelector::Fallback { key, .. } = route.selector {
                assert!(keys.insert(key), "duplicate expression fallback key {key}");
            }
        }
        routes
            .into_iter()
            .map(|route| {
                let singleton: &'static [&'static ExpressionRoute] =
                    Box::leak(vec![route].into_boxed_slice());
                (route, singleton)
            })
            .collect()
    });
    entries
        .iter()
        .find_map(|(route, singleton)| match route.selector {
            ExprSelector::Fallback { accepts, .. } if accepts(expression) => Some(*singleton),
            _ => None,
        })
        .unwrap_or(&[])
}

/// Resolve existing owner capability metadata, not a mathematical operation.
pub fn shared_protocols(
    state: &(dyn std::any::Any + Send + Sync),
) -> Option<&'static crate::protocols::Protocols> {
    static INDEX: OnceLock<HashMap<std::any::TypeId, &'static crate::protocols::Protocols>> =
        OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for route in extensions().iter().flat_map(|e| e.shared_protocols) {
                assert!(
                    index
                        .insert((route.storage_type)(), route.protocols)
                        .is_none(),
                    "duplicate shared storage protocol"
                );
            }
            index
        })
        .get(&state.type_id())
        .copied()
}

pub fn legacy_routes() -> &'static [&'static LegacyRoute] {
    static ROUTES: OnceLock<Vec<&'static LegacyRoute>> = OnceLock::new();
    ROUTES.get_or_init(|| {
        extensions()
            .iter()
            .flat_map(|bundle| bundle.legacy_routes)
            .collect()
    })
}

pub fn legacy_classes() -> &'static [&'static crate::object::class::ClassSpec] {
    static CLASSES: OnceLock<Vec<&'static crate::object::class::ClassSpec>> = OnceLock::new();
    CLASSES.get_or_init(|| {
        let mut classes: Vec<_> = extensions().iter().flat_map(|e| e.legacy_classes).collect();
        classes.sort_by_key(|class| class.order);
        classes.into_iter().map(|class| class.class).collect()
    })
}

/// prep-N5: only an indexed owner opts into legacy expression text.
pub fn expression_text(
    expression: &bela_core::Expr,
    mode: crate::payload::Render,
) -> Result<Option<String>> {
    for route in expression_routes(expression) {
        if let Some(render) = route.legacy_render
            && let Some(text) = render(expression, mode)?
        {
            return Ok(Some(text));
        }
    }
    Ok(None)
}

/// prep-N13: immutable legacy snapshot formatter index, not a domain dispatcher.
pub fn snapshot_repr(class: &str) -> Option<&'static crate::runtime_object::Repr> {
    static INDEX: OnceLock<HashMap<&'static str, &'static crate::runtime_object::Repr>> =
        OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for formatter in extensions().iter().flat_map(|bundle| bundle.snapshot_reprs) {
                assert!(
                    index.insert(formatter.class, *formatter).is_none(),
                    "duplicate snapshot formatter"
                );
            }
            index
        })
        .get(class)
        .copied()
}

#[macro_export]
macro_rules! register_runtime_extensions {
    ($($bundle:path),* $(,)?) => {
        pub static REGISTERED_RUNTIME_EXTENSIONS: &[&$crate::registry::RuntimeExtensions] = &[$(&$bundle),*];
    };
}

// prep-N12: typed jobs stay above the runtime's generic scheduler.
pub struct EntryPlanner {
    pub operation: fn() -> &'static Op,
    pub run: fn(
        &Ctx<'_>,
        &[bela_core::Expr],
        &[Value],
        &[(&str, Value)],
    ) -> Result<Option<bela_core::hash::ExprMap<bela_core::Expr>>>,
}
pub fn entry_planner(op: &'static Op) -> Option<&'static EntryPlanner> {
    static INDEX: OnceLock<HashMap<usize, &'static EntryPlanner>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for planner in extensions().iter().flat_map(|e| e.entry_planners) {
                let key = (planner.operation)() as *const Op as usize;
                assert!(
                    index.insert(key, *planner).is_none(),
                    "duplicate entry planner"
                );
            }
            index
        })
        .get(&(op as *const Op as usize))
        .copied()
}

// prep-N4: remaining legacy consumers request owner codecs without typed reverse edges.
pub fn capability(key: &str) -> Option<&'static CapabilitySpec> {
    static INDEX: OnceLock<HashMap<&'static str, &'static CapabilitySpec>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            extensions()
                .iter()
                .flat_map(|b| b.capabilities)
                .map(|spec| (spec.key, *spec))
                .collect()
        })
        .get(key)
        .copied()
}

// prep-N4: scalar nodes return before touching the owner index.
pub fn expression_repr(
    expression: &bela_core::Expr,
) -> Option<fn(&bela_core::Expr) -> Result<String>> {
    let bela_core::Node::Compound(kind, _) = expression.node() else {
        return None;
    };
    type Renderer = fn(&bela_core::Expr) -> Result<String>;
    static INDEX: OnceLock<HashMap<bela_core::Compound, Renderer>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            let mut index = HashMap::new();
            for &(kind, render) in extensions()
                .iter()
                .flat_map(|bundle| bundle.legacy_expression_reprs)
            {
                assert!(
                    index.insert(kind, render).is_none(),
                    "duplicate legacy expression renderer"
                );
            }
            index
        })
        .get(kind)
        .copied()
}

#[cfg(test)]
#[path = "registry/opaque_route_tests.rs"]
mod opaque_route_tests;

pub fn payload(key: &str) -> Option<&'static PayloadDescriptor> {
    static INDEX: OnceLock<HashMap<&'static str, &'static PayloadDescriptor>> = OnceLock::new();
    INDEX
        .get_or_init(|| {
            extensions()
                .iter()
                .flat_map(|e| e.payloads.iter().copied())
                .map(|s| (s.spec().key, s))
                .collect()
        })
        .get(key)
        .copied()
}
