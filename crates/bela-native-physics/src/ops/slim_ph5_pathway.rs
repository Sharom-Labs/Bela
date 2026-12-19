//! Shared pathway records and installed geometry/load orchestration.
use crate::object::{attr, base, list, slot};
use crate::{Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;
fn item(c: &Ctx<'_>, value: &Value, n: usize) -> Result<Value> {
    slot::get_item(c, value, &Value::int(n as i64))
}
fn time(c: &Ctx<'_>) -> Result<Value> {
    let f = base::global_value(
        c,
        "sympy.physics.vector.functions",
        "dynamicsymbols",
        Value::Builtin("_ph5_time"),
    )?;
    if matches!(f, Value::Builtin("_ph5_time")) {
        crate::ops::physics_vector::time_symbol(c)
    } else {
        attr::get(c, &f, "_t")
    }
}
pub fn pair(c: &Ctx<'_>, a: &Value, b: &Value, kind: &str) -> Result<Value> {
    let relative = attr::call(c, b, "pos_from", vec![a.clone()])?;
    if kind == "relative" {
        return Ok(relative);
    }
    let length = attr::call(c, &relative, "magnitude", vec![])?;
    if kind == "length" {
        return Ok(length);
    }
    let t = time(c)?;
    attr::call(c, &length, "diff", vec![t])
}
pub fn attachments(c: &Ctx<'_>, this: &Value, input: Value, obstacle: bool) -> Result<()> {
    if attr::has(c, this, "_attachments")? {
        return Err(Error::Attribute(format!(
            "Can't set attribute `attachments` to {} as it is immutable.",
            c.host.repr(&input)?
        ))
        .into());
    }
    let len = slot::len(c, &input)?;
    if (obstacle && len <= 2) || (!obstacle && len != 2) {
        let text = c.host.repr(&input)?;
        let repeated_len = slot::len(c, &input)?;
        return Err(Error::InvalidArgument(format!("Value {text} passed to `attachments` was an iterable of length {repeated_len}, must be an iterable of length {}.",if obstacle {"3 or greater"} else {"2"})).into());
    }
    let class = base::global_value(
        c,
        "sympy.physics.vector.point",
        "Point",
        Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
    )?;
    let iterator = c.host.iterator(&input)?;
    let mut index = 0;
    while let Some(point) = c.host.next_object(&iterator)? {
        if !c.host.instance_of(&point, &class)? {
            return Err(Error::Type(format!(
                "Value {} passed to `attachments` at index {index} was of type {}, must be {}.",
                c.host.repr(&point)?,
                c.host.type_repr(&point),
                c.host.to_str(&class)?
            ))
            .into());
        }
        index += 1;
    }
    // Source runs a second actual tuple conversion after validation.
    let tuple = base::global_value(c, "builtins", "tuple", Value::Builtin("_ph5_tuple"))?;
    let stored = if matches!(tuple, Value::Builtin("_ph5_tuple")) {
        c.host.tuple_value(&input)?
    } else {
        base::construct(c, &tuple, vec![input], vec![])?
    };
    attr::set(c, this, "_attachments", stored)
}
pub fn geometry(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    if attr::has(c, this, "_geometry")? {
        return Err(Error::Attribute(format!(
            "Can't set attribute `geometry` to {} as it is immutable.",
            c.host.repr(&value)?
        ))
        .into());
    }
    let class = base::global_value(
        c,
        "sympy.physics.mechanics.wrapping_geometry",
        "WrappingGeometryBase",
        Value::ClassIdentity(crate::ops::wrapping_base9::CLASS.identity()),
    )?;
    if !c.host.instance_of(&value, &class)? {
        return Err(Error::Type(format!(
            "Value {} passed to `geometry` was of type {}, must be {}.",
            c.host.repr(&value)?,
            c.host.type_repr(&value),
            c.host.to_str(&class)?
        ))
        .into());
    }
    attr::set(c, this, "_geometry", value)
}
pub fn measure(c: &Ctx<'_>, this: &Value, kind: &str, style: &str) -> Result<Value> {
    if style == "wrapping" {
        if kind == "length" {
            let geometry = attr::get(c, this, "geometry")?;
            let points = attr::get(c, this, "attachments")?;
            return attr::call(
                c,
                &geometry,
                "geodesic_length",
                c.host.tuple_items(&points)?,
            );
        }
        let t = time(c)?;
        return attr::call(c, &attr::get(c, this, "length")?, "diff", vec![t]);
    }
    let points = attr::get(c, this, "attachments")?;
    if style == "linear" {
        return pair(c, &item(c, &points, 0)?, &item(c, &points, 1)?, kind);
    }
    let s = base::global_value(c, "sympy", "S", Value::Builtin("S"))?;
    let mut total = attr::get(c, &s, "Zero")?;
    for index in 0..slot::len(c, &points)?.saturating_sub(1) {
        let part = pair(
            c,
            &item(c, &points, index)?,
            &item(c, &points, index + 1)?,
            kind,
        )?;
        total = raw_ops::binary(c, Arith::Add, &total, &part)?;
    }
    Ok(total)
}
fn append_load(
    c: &Ctx<'_>,
    out: &Value,
    factory: &Value,
    point: Value,
    force: Value,
) -> Result<()> {
    let load = base::construct(c, factory, vec![point, force], vec![])?;
    attr::call(c, out, "append", vec![load])?;
    Ok(())
}
pub fn loads(c: &Ctx<'_>, this: &Value, force: &Value, style: &str) -> Result<Value> {
    let factory = base::global_value(
        c,
        "sympy.physics.mechanics.loads",
        "Force",
        Value::ClassIdentity(crate::ops::slim_ph5_loads::FORCE.identity()),
    )?;
    let out = Value::Shared(list::new(vec![]).object());
    if style == "wrapping" {
        let points = attr::get(c, this, "attachments")?;
        let p = item(c, &points, 0)?;
        let q = item(c, &points, 1)?;
        let center = attr::get(c, &attr::get(c, this, "geometry")?, "point")?;
        let ends = attr::call(
            c,
            &attr::get(c, this, "geometry")?,
            "geodesic_end_vectors",
            vec![p.clone(), q.clone()],
        )?;
        let pf = item(c, &ends, 0)?;
        let qf = item(c, &ends, 1)?;
        let sum = raw_ops::binary(c, Arith::Add, &pf, &qf)?;
        let of = raw_ops::negate(c, &sum)?;
        append_load(
            c,
            &out,
            &factory,
            p,
            raw_ops::binary(c, Arith::Mul, force, &pf)?,
        )?;
        append_load(
            c,
            &out,
            &factory,
            q,
            raw_ops::binary(c, Arith::Mul, force, &qf)?,
        )?;
        append_load(
            c,
            &out,
            &factory,
            center,
            raw_ops::binary(c, Arith::Mul, force, &of)?,
        )?;
        return Ok(out);
    }
    let points = attr::get(c, this, "attachments")?;
    if style == "linear" {
        let relative = pair(c, &item(c, &points, 0)?, &item(c, &points, 1)?, "relative")?;
        let first = item(c, &attr::get(c, this, "attachments")?, 0)?;
        let negative = raw_ops::negate(c, force)?;
        let scaled = raw_ops::binary(c, Arith::Mul, &negative, &relative)?;
        let length = attr::get(c, this, "length")?;
        append_load(
            c,
            &out,
            &factory,
            first,
            raw_ops::true_divide(c, &scaled, &length)?,
        )?;
        let last_points = attr::get(c, this, "attachments")?;
        let last = item(c, &last_points, slot::len(c, &points)? - 1)?;
        let scaled = raw_ops::binary(c, Arith::Mul, force, &relative)?;
        let length = attr::get(c, this, "length")?;
        append_load(
            c,
            &out,
            &factory,
            last,
            raw_ops::true_divide(c, &scaled, &length)?,
        )?;
    } else {
        for index in 0..slot::len(c, &points)?.saturating_sub(1) {
            let p = item(c, &points, index)?;
            let q = item(c, &points, index + 1)?;
            let relative = pair(c, &p, &q, "relative")?;
            let length = pair(c, &p, &q, "length")?;
            let negative = raw_ops::negate(c, force)?;
            let scaled = raw_ops::binary(c, Arith::Mul, &negative, &relative)?;
            append_load(
                c,
                &out,
                &factory,
                p,
                raw_ops::true_divide(c, &scaled, &length)?,
            )?;
            let scaled = raw_ops::binary(c, Arith::Mul, force, &relative)?;
            append_load(
                c,
                &out,
                &factory,
                q,
                raw_ops::true_divide(c, &scaled, &length)?,
            )?;
        }
    }
    Ok(out)
}

// Append after pathway_policy.rs when activating the second family batch.
use crate::Args;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Op, Ty, pos, varargs};
fn initialize(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    attr::set(
        c,
        &a.value(0),
        "attachments",
        Value::Tuple(a.varargs.clone()),
    )?;
    Ok(Value::None)
}
fn derived_init(c: &Ctx<'_>, a: &Args, class: &'static ClassSpec, wrapping: bool) -> Result<Value> {
    let points = if wrapping {
        vec![a.value(1), a.value(2)]
    } else {
        a.varargs.clone()
    };
    base::call_super(
        c,
        &a.value(0),
        base::Base::Native(class),
        "__init__",
        points,
        vec![],
    )?;
    if wrapping {
        attr::set(c, &a.value(0), "geometry", a.value(3))?;
    }
    Ok(Value::None)
}
fn display(c: &Ctx<'_>, a: &Args, wrapping: bool) -> Result<Value> {
    let this = a.value(0);
    let points = attr::get(c, &this, "attachments")?;
    let iterator = c.host.iterator(&points)?;
    let mut text = Vec::new();
    while let Some(point) = c.host.next_object(&iterator)? {
        text.push(c.host.to_str(&point)?);
    }
    let class = attr::get(c, &this, "__class__")?;
    let name = c.string(&attr::get(c, &class, "__name__")?, "__name__")?;
    let mut out = format!("{name}({}", text.join(", "));
    if wrapping {
        out.push_str(&format!(
            ", geometry={}",
            c.host.display_object(&attr::get(c, &this, "geometry")?)?
        ));
    }
    out.push(')');
    Ok(Value::str(&out))
}
pub static BASE_INIT: Op = Op::method(
    "PathwayBase.__init__",
    "sympy.physics.mechanics.pathway.PathwayBase.__init__",
    "PathwayBase",
    &[pos("self", Ty::Any), varargs("attachments", Ty::Any)],
    Ty::Any,
    initialize,
)
.borrow_objects()
.source_frame();
pub static LINEAR_INIT: Op = Op::method(
    "LinearPathway.__init__",
    "sympy.physics.mechanics.pathway.LinearPathway.__init__",
    "LinearPathway",
    &[pos("self", Ty::Any), varargs("attachments", Ty::Any)],
    Ty::Any,
    |c, a| derived_init(c, a, &LINEAR, false),
)
.borrow_objects()
.source_frame();
pub static OBSTACLE_INIT: Op = Op::method(
    "ObstacleSetPathway.__init__",
    "sympy.physics.mechanics.pathway.ObstacleSetPathway.__init__",
    "ObstacleSetPathway",
    &[pos("self", Ty::Any), varargs("attachments", Ty::Any)],
    Ty::Any,
    |c, a| derived_init(c, a, &OBSTACLE, false),
)
.borrow_objects()
.source_frame();
pub static WRAP_INIT: Op = Op::method(
    "WrappingPathway.__init__",
    "sympy.physics.mechanics.pathway.WrappingPathway.__init__",
    "WrappingPathway",
    &[
        pos("self", Ty::Any),
        pos("attachment_1", Ty::Any),
        pos("attachment_2", Ty::Any),
        pos("geometry", Ty::Any),
    ],
    Ty::Any,
    |c, a| derived_init(c, a, &WRAP, true),
)
.borrow_objects()
.source_frame();
pub static BASE_REPR: Op = Op::method(
    "PathwayBase.__repr__",
    "sympy.physics.mechanics.pathway.PathwayBase.__repr__",
    "PathwayBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| display(c, a, false),
)
.borrow_objects();
pub static WRAP_REPR: Op = Op::method(
    "WrappingPathway.__repr__",
    "sympy.physics.mechanics.pathway.WrappingPathway.__repr__",
    "WrappingPathway",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| display(c, a, true),
)
.borrow_objects();
macro_rules! loads_op {
    ($id:ident,$name:literal,$class:literal,$style:literal) => {
        pub static $id: Op = Op::method(
            concat!($class, ".to_loads"),
            concat!("sympy.physics.mechanics.pathway.", $class, ".to_loads"),
            $class,
            &[pos("self", Ty::Any), pos("force", Ty::Any)],
            Ty::Any,
            |c, a| loads(c, &a.value(0), &a.value(1), $style),
        )
        .borrow_objects();
    };
}
loads_op!(
    LINEAR_LOADS,
    "LinearPathway.to_loads",
    "LinearPathway",
    "linear"
);
loads_op!(
    OBSTACLE_LOADS,
    "ObstacleSetPathway.to_loads",
    "ObstacleSetPathway",
    "obstacle"
);
loads_op!(
    WRAP_LOADS,
    "WrappingPathway.to_loads",
    "WrappingPathway",
    "wrapping"
);
macro_rules! field {
    ($name:literal,$kind:literal,$style:literal) => {
        Property {
            name: $name,
            get: |c, v| measure(c, v, $kind, $style),
            set: None,
        }
    };
}
pub static BASE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.pathway.PathwayBase",
    name: "PathwayBase",
    module: "sympy.physics.mechanics.pathway",
    methods: &[&BASE_INIT, &BASE_REPR],
    properties: &[
        Property {
            name: "attachments",
            get: |c, v| attr::get(c, v, "_attachments"),
            set: Some(|c, v, x| attachments(c, v, x, false)),
        },
        Property {
            name: "length",
            get: |_, _| Ok(Value::None),
            set: None,
        },
        Property {
            name: "extension_velocity",
            get: |_, _| Ok(Value::None),
            set: None,
        },
    ],
};
pub static LINEAR: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.pathway.LinearPathway",
    name: "LinearPathway",
    module: "sympy.physics.mechanics.pathway",
    methods: &[&LINEAR_INIT, &LINEAR_LOADS],
    properties: &[
        field!("length", "length", "linear"),
        field!("extension_velocity", "velocity", "linear"),
    ],
};
pub static OBSTACLE: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.pathway.ObstacleSetPathway",
    name: "ObstacleSetPathway",
    module: "sympy.physics.mechanics.pathway",
    methods: &[&OBSTACLE_INIT, &OBSTACLE_LOADS],
    properties: &[
        Property {
            name: "attachments",
            get: |c, v| attr::get(c, v, "_attachments"),
            set: Some(|c, v, x| attachments(c, v, x, true)),
        },
        field!("length", "length", "obstacle"),
        field!("extension_velocity", "velocity", "obstacle"),
    ],
};
pub static WRAP: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.pathway.WrappingPathway",
    name: "WrappingPathway",
    module: "sympy.physics.mechanics.pathway",
    methods: &[&WRAP_INIT, &WRAP_LOADS, &WRAP_REPR],
    properties: &[
        Property {
            name: "geometry",
            get: |c, v| attr::get(c, v, "_geometry"),
            set: Some(geometry),
        },
        field!("length", "length", "wrapping"),
        field!("extension_velocity", "velocity", "wrapping"),
    ],
};
static LINEAR_SHAPE: Shape = Shape {
    class: &LINEAR,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static OBSTACLE_SHAPE: Shape = Shape {
    class: &OBSTACLE,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static WRAP_SHAPE: Shape = Shape {
    class: &WRAP,
    mro: &[&BASE],
    layout: Layout::Dict,
};
static BASE_ATTRS: ClassAttrs = ClassAttrs {
    class: &BASE,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(
            ["length", "extension_velocity", "to_loads"]
                .into_iter()
                .map(Value::str)
                .collect(),
        )
    })],
};
static LINEAR_ATTRS: ClassAttrs = ClassAttrs {
    class: &LINEAR,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
static OBSTACLE_ATTRS: ClassAttrs = ClassAttrs {
    class: &OBSTACLE,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
static WRAP_ATTRS: ClassAttrs = ClassAttrs {
    class: &WRAP,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static SET_POINTS: Op = Op::function(
    "_slim_ph5_path_attachments",
    "sympy_bela._runtime._slim_ph5_path_attachments",
    &[
        pos("self", Ty::Any),
        pos("attachments", Ty::Any),
        pos("obstacle", Ty::Truthy),
    ],
    Ty::Any,
    |c, a| {
        attachments(c, &a.value(0), a.value(1), a.truthy(c, 2)?)?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static SET_GEOMETRY: Op = Op::function(
    "_slim_ph5_path_geometry",
    "sympy_bela._runtime._slim_ph5_path_geometry",
    &[pos("self", Ty::Any), pos("geometry", Ty::Any)],
    Ty::Any,
    |c, a| {
        geometry(c, &a.value(0), a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();
pub static MEASURE: Op = Op::function(
    "_slim_ph5_path_measure",
    "sympy_bela._runtime._slim_ph5_path_measure",
    &[
        pos("self", Ty::Any),
        pos("kind", Ty::Str),
        pos("style", Ty::Str),
    ],
    Ty::Any,
    |c, a| {
        measure(
            c,
            &a.value(0),
            &c.string(&a.value(1), "kind")?,
            &c.string(&a.value(2), "style")?,
        )
    },
)
.borrow_objects();
crate::register_classes! {BASE,LINEAR,OBSTACLE,WRAP,}
crate::register_shapes! {LINEAR_SHAPE,OBSTACLE_SHAPE,WRAP_SHAPE,}
crate::register_class_attrs! {BASE_ATTRS,LINEAR_ATTRS,OBSTACLE_ATTRS,WRAP_ATTRS,}
crate::register_ops! {BASE_INIT,LINEAR_INIT,OBSTACLE_INIT,WRAP_INIT,BASE_REPR,WRAP_REPR,LINEAR_LOADS,OBSTACLE_LOADS,WRAP_LOADS,SET_POINTS,SET_GEOMETRY,MEASURE,RELATIVE,LENGTH,VELOCITY,}

macro_rules! pair_op {
    ($id:ident,$name:literal,$kind:literal,$doc:literal) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.physics.mechanics.pathway.", $name),
            &[pos("point_1", Ty::Any), pos("point_2", Ty::Any)],
            Ty::Any,
            |c, a| pair(c, &a.value(0), &a.value(1), $kind),
        )
        .source_documentation(Some($doc))
        .borrow_objects();
    };
}
pair_op!(RELATIVE, "_point_pair_relative_position", "relative", "The relative position between a pair of points.");
pair_op!(LENGTH, "_point_pair_length", "length", "The length of the direct linear path between two points.");
pair_op!(VELOCITY, "_point_pair_extension_velocity", "velocity", "The extension velocity of the direct linear path between two points.");
