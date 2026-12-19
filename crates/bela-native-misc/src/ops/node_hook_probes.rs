//! Private probe class of registered node hooks (G26): lane A's
//! reproducer shapes, a `VectorZero`-like `_eval_derivative` returning its
//! receiver and a `TransferFunction`-like `_eval_subs` keeping itself. Not
//! a SymPy class: its key is under `sympy_bela._probes`, never installed in
//! Python.
use crate::object::class::{ClassSpec, Layout, NodeKind, Shape};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

crate::register_classes! { NODE_HOOK_PROBE, }
crate::register_shapes! { NODE_HOOK_PROBE_SHAPE, }
crate::register_node_kinds! { NODE_HOOK_PROBE_KIND, }
crate::register_ops! { NODE_HOOK_PROBE_DERIVATIVE, NODE_HOOK_PROBE_SUBS, }

/// `_eval_derivative(self, s)`: the receiver itself (the source's
/// `VectorZero`/`DyadicZero` keep their type).
pub static NODE_HOOK_PROBE_DERIVATIVE: Op = Op::method(
    "NodeHookProbe._eval_derivative",
    "sympy_bela._probes.NodeHookProbe._eval_derivative",
    "NodeHookProbe",
    &[pos("self", Ty::Any), pos("s", Ty::Any)],
    Ty::Any,
    |_c: &Ctx<'_>, a: &Args| -> Result<Value> { Ok(a.value(0)) },
)
.borrow_objects();

/// `_eval_subs(self, old, new)`: the receiver when `old` is its first
/// argument (a `TransferFunction` keeps its complex variable), else None
/// (the default substitution).
pub static NODE_HOOK_PROBE_SUBS: Op = Op::method(
    "NodeHookProbe._eval_subs",
    "sympy_bela._probes.NodeHookProbe._eval_subs",
    "NodeHookProbe",
    &[
        pos("self", Ty::Any),
        pos("old", Ty::Any),
        pos("new", Ty::Any),
    ],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| -> Result<Value> {
        let this = a.value(0);
        let node = c.basic(&this)?;
        let old = a.basic(c, 1)?;
        Ok(if node.args().first() == Some(&old) {
            this
        } else {
            Value::None
        })
    },
)
.borrow_objects();

pub static NODE_HOOK_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.NodeHookProbe",
    name: "NodeHookProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[&NODE_HOOK_PROBE_DERIVATIVE, &NODE_HOOK_PROBE_SUBS],
};

static NODE_HOOK_PROBE_SHAPE: Shape = Shape {
    class: &NODE_HOOK_PROBE,
    mro: &[],
    layout: Layout::BasicBacked,
};

static NODE_HOOK_PROBE_KIND: NodeKind = NodeKind {
    class: &NODE_HOOK_PROBE,
    kind: bela_core::opaque::OpaqueKind::Basic,
};
