//! Private probe classes of the Basic-backed node kind (contract A7.3a,
//! G15): reproducer shape (a `TransferFunction`-like
//! `Basic`, not `Expr`, subclass) and a subclass inheriting its kind. Not
//! SymPy classes: keys under `sympy_bela._probes`, never installed in Python.
use crate::object::class::{ClassSpec, Layout, NodeKind, Shape};

crate::register_classes! { BASIC_PROBE, BASIC_PROBE_CHILD, BASIC_SLOTS_PROBE, BASIC_SLOTS_DICT_PROBE, }
crate::register_shapes! { BASIC_PROBE_SHAPE, BASIC_PROBE_CHILD_SHAPE, BASIC_SLOTS_SHAPE, BASIC_SLOTS_DICT_SHAPE, }
crate::register_node_kinds! { BASIC_PROBE_KIND, }

pub static BASIC_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.BasicKindProbe",
    name: "BasicKindProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};

static BASIC_PROBE_SHAPE: Shape = Shape {
    class: &BASIC_PROBE,
    mro: &[],
    layout: Layout::BasicBacked,
};

static BASIC_PROBE_KIND: NodeKind = NodeKind {
    class: &BASIC_PROBE,
    kind: bela_core::opaque::OpaqueKind::Basic,
};

pub static BASIC_PROBE_CHILD: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.BasicKindProbeChild",
    name: "BasicKindProbeChild",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};

static BASIC_PROBE_CHILD_SHAPE: Shape = Shape {
    class: &BASIC_PROBE_CHILD,
    mro: &[&BASIC_PROBE],
    layout: Layout::BasicBacked,
};

/// Basic-backed state and slot layout compose independently of node kind.
pub static BASIC_SLOTS_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.BasicSlotsProbe",
    name: "BasicSlotsProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};
static BASIC_SLOTS_SHAPE: Shape = Shape {
    class: &BASIC_SLOTS_PROBE,
    mro: &[&BASIC_PROBE],
    layout: Layout::BasicSlots {
        names: &["cache"],
        dict: false,
    },
};
pub static BASIC_SLOTS_DICT_PROBE: ClassSpec = ClassSpec {
    key: "sympy_bela._probes.BasicSlotsDictProbe",
    name: "BasicSlotsDictProbe",
    module: "sympy_bela._probes",
    properties: &[],
    methods: &[],
};
static BASIC_SLOTS_DICT_SHAPE: Shape = Shape {
    class: &BASIC_SLOTS_DICT_PROBE,
    mro: &[&BASIC_SLOTS_PROBE, &BASIC_PROBE],
    layout: Layout::BasicSlots {
        names: &["cache"],
        dict: true,
    },
};
