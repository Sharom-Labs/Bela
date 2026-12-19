//! Coordinate symbols retain their frame edge and nominal Symbol identity.
use super::{check_frame, kinematics::item};
use crate::object::{
    attr, base,
    class::{ClassSpec, Layout, NodeKind, Property, Shape},
    instance,
};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};
use std::sync::OnceLock;
use bela_core::{
    Error,
    opaque::{ClassSpec as NodeSpec, OpaqueClass, OpaqueDef, OpaqueKind},
};

struct Definition;
impl OpaqueDef for Definition {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

pub fn canonical() -> OpaqueClass {
    static NODE: OnceLock<OpaqueClass> = OnceLock::new();
    NODE.get_or_init(|| {
        let node = OpaqueClass::new(
            NodeSpec {
                name: "CoordinateSym".into(),
                class_key: (2, 0),
                kind: OpaqueKind::AtomicExpr,
                precedence: None,
                given: vec![],
                fact_hooks: 0,
                hooks: 0,
            },
            Box::new(Definition),
        )
        .expect("consistent CoordinateSym class facts");
        crate::object::class::set_host_node_class(&CLASS, node.clone());
        node
    })
    .clone()
}

fn construct(
    c: &Ctx<'_>,
    cls: &Value,
    name: &Value,
    frame: &Value,
    index: &Value,
    identity: &Value,
) -> Result<Value> {
    let text = c.string(name, "name").map_err(|_| {
        crate::NativeError::from(Error::Type(format!(
            "name should be a string, not {}",
            c.host.type_repr(name)
        )))
    })?;
    check_frame(c, frame)?;
    let mut normalized = None;
    for i in 0..3 {
        if c.truthy(&c.host.rich_compare("==", index, &Value::int(i))?)? {
            normalized = Some(i);
            break;
        }
    }
    let normalized =
        normalized.ok_or_else(|| Error::InvalidArgument("Invalid index specified".into()))?;
    let node_class = c.host.expression_node_class(cls)?.unwrap_or_else(canonical);
    let key = c.core.tuple(&[
        c.core.str_atom("physics.vector.CoordinateSym"),
        c.convert(identity)?,
        c.core.integer(normalized),
    ])?;
    let node = c.core.symbol_subclass_identity(&text, &node_class, key)?;
    let owner = if let Some(cached) = c.host.cached_expression(&node)? {
        cached
    } else {
        if let Some(owner) = instance::live_for_node(&CLASS, &node) {
            owner
        } else {
            let class = c.host.class_identity(cls)?;
            Value::Shared(instance::new_basic(&CLASS, class, node).object())
        }
    };
    attr::set(
        c,
        &owner,
        "_id",
        Value::Tuple(vec![frame.clone(), index.clone()]),
    )?;
    Ok(owner)
}

// Keep this operation out of the CoordinateSym install namespace: the Python
// __new__ shell extracts only its physical frame identity and calls OWNED_NEW.
pub static NEW: Op = Op::method(
    "CoordinateSym.__new__",
    "sympy.physics.vector.frame.CoordinateSym.__new__",
    "CoordinateSymOwner",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("frame", Ty::Any),
        pos("index", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        if c.host.exports_containers() {
            let cls = a.value(0);
            let method = attr::get(c, &cls, "__new__")?;
            return base::construct(
                c,
                &method,
                vec![cls, a.value(1), a.value(2), a.value(3)],
                vec![],
            );
        }
        let frame = a.value(2);
        let Value::Shared(owner) = &frame else {
            return Err(Error::Type("expected a ReferenceFrame record".into()).into());
        };
        construct(
            c,
            &a.value(0),
            &a.value(1),
            &frame,
            &a.value(3),
            &Value::int(owner.identity() as i64),
        )
    },
)
.staticmethod()
.borrow_objects();

pub static OWNED_NEW: Op = Op::function(
    "_slim_ph4_coordinate_new",
    "sympy_bela._sympy_bela._slim_ph4_coordinate_new",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("frame", Ty::Any),
        pos("index", Ty::Any),
        pos("identity", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        construct(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
        )
    },
)
.borrow_objects();

pub static HASH: Op = Op::method(
    "CoordinateSym.__hash__",
    "sympy.physics.vector.frame.CoordinateSym.__hash__",
    "CoordinateSym",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let pair = attr::get(c, &a.value(0), "_id")?;
        let frame_hash = c.host.hash_value(&item(c, &pair, 0)?)?;
        let pair = Value::Tuple(vec![Value::int(frame_hash), item(c, &pair, 1)?]);
        Ok(Value::int(c.host.hash_value(&pair)?))
    },
)
.borrow_objects();

pub static RESTORE: Op = Op::function(
    "_slim_ph4_coordinate_restore",
    "sympy_bela._sympy_bela._slim_ph4_coordinate_restore",
    &[
        pos("name", Ty::Any),
        pos("frame", Ty::Any),
        pos("index", Ty::Any),
        pos("cls", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let class = if a.value(3).is_none() {
            base::global_value(
                c,
                "sympy.physics.vector",
                "CoordinateSym",
                Value::ClassIdentity(CLASS.identity()),
            )?
        } else {
            a.value(3)
        };
        base::construct(c, &class, vec![a.value(0), a.value(1), a.value(2)], vec![])
    },
)
.borrow_objects();

pub static REDUCE: Op = Op::method(
    "CoordinateSym.__reduce_ex__",
    "sympy.physics.vector.frame.CoordinateSym.__reduce_ex__",
    "CoordinateSymOwner",
    &[pos("self", Ty::Any), pos("protocol", Ty::Any)],
    Ty::Any,
    |c, a| {
        if c.truthy(&c.host.rich_compare("<", &a.value(1), &Value::int(2))?)? {
            return Err(Error::Unsupported(
                "Only pickle protocol 2 or higher is supported by SymPy".into(),
            )
            .into());
        }
        let this = a.value(0);
        let actual = c.host.class_of(&this)?;
        let canonical = base::global_value(
            c,
            "sympy.physics.vector",
            "CoordinateSym",
            Value::ClassIdentity(CLASS.identity()),
        )?;
        let subtype = if c.host.same_object(&actual, &canonical) {
            Value::None
        } else {
            actual
        };
        let name = attr::get(c, &this, "name")?;
        let frame = item(c, &attr::get(c, &this, "_id")?, 0)?;
        let index = item(c, &attr::get(c, &this, "_id")?, 1)?;
        Ok(Value::Tuple(vec![
            Value::Builtin(RESTORE.name),
            Value::Tuple(vec![name, frame, index, subtype]),
        ]))
    },
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.vector.frame.CoordinateSym",
    name: "CoordinateSym",
    module: "sympy.physics.vector.frame",
    properties: &[
        Property {
            name: "frame",
            get: |c, v| item(c, &attr::get(c, v, "_id")?, 0),
            set: None,
        },
        Property {
            name: "name",
            get: |c, v| {
                let expression = c.convert(v)?;
                match expression.node() {
                    bela_core::Node::Symbol(symbol) => Ok(Value::str(symbol.name())),
                    _ => Err(Error::Type("expected a CoordinateSym symbol".into()).into()),
                }
            },
            set: None,
        },
    ],
    methods: &[&NEW, &HASH, &REDUCE],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::BasicBacked,
};
static KIND: NodeKind = NodeKind {
    class: &CLASS,
    kind: OpaqueKind::AtomicExpr,
};
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_node_kinds! { KIND, }
crate::register_ops! { OWNED_NEW, HASH, RESTORE, }
