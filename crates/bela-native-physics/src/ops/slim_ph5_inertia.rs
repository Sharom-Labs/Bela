//! Inertia dyadics and slot-correct tuple owners.
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Shape};
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::physics_vector_records::{dyadic_batch, vector_functions};
use crate::{Args, Arith, Ctx, Result, Value, raw_ops};
use bela_core::Error;

fn point_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.vector",
        "Point",
        Value::ClassIdentity(crate::ops::point_position108::CLASS.identity()),
    )
}
fn dyadic_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(
        c,
        "sympy.physics.vector.dyadic",
        "Dyadic",
        Value::ClassIdentity(crate::ops::physics_vector_records::dyadic_state::CLASS.identity()),
    )
}
fn inertia(c: &Ctx<'_>, frame: &Value, values: &[Value]) -> Result<Value> {
    let class = base::global_value(
        c,
        "sympy.physics.vector",
        "ReferenceFrame",
        Value::ClassIdentity(crate::ops::physics_vector_records::frame::CLASS.identity()),
    )?;
    if !c.host.instance_of(frame, &class)? {
        return Err(Error::Type("Need to define the inertia in a frame".into()).into());
    }
    let mut scalars = Vec::with_capacity(values.len());
    for value in values {
        scalars.push(c.sympify(value)?);
    }
    let axes = [
        attr::get(c, frame, "x")?,
        attr::get(c, frame, "y")?,
        attr::get(c, frame, "z")?,
    ];
    let mut parts = Vec::with_capacity(9);
    for (i, j, k) in [
        (0, 0, 0),
        (0, 1, 3),
        (0, 2, 5),
        (1, 0, 3),
        (1, 1, 1),
        (1, 2, 4),
        (2, 0, 5),
        (2, 1, 4),
        (2, 2, 2),
    ] {
        let product = vector_functions::product(c, &axes[i], &axes[j], "outer")?;
        parts.push(raw_ops::binary(c, Arith::Mul, &scalars[k], &product)?);
    }
    if let Some(sum) = dyadic_batch::sum(c, &parts)? {
        return Ok(sum);
    }
    let mut sum = parts[0].clone();
    for part in &parts[1..] {
        sum = raw_ops::binary(c, Arith::Add, &sum, part)?;
    }
    Ok(sum)
}
fn new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let d = a.value(1);
    let p = a.value(2);
    let (d, p) = if c.host.instance_of(&d, &point_class(c)?)?
        && c.host.instance_of(&p, &dyadic_class(c)?)?
    {
        (p, d)
    } else {
        (d, p)
    };
    if !c.host.instance_of(&p, &point_class(c)?)? {
        return Err(Error::Type("Reference point should be of type Point".into()).into());
    }
    if !c.host.instance_of(&d, &dyadic_class(c)?)? {
        return Err(Error::Type("Inertia value should be expressed as a Dyadic".into()).into());
    }
    base::call_on_class(
        c,
        base::Base::Named("builtins", "tuple"),
        "__new__",
        vec![a.value(0), Value::Tuple(vec![d, p])],
        vec![],
    )
}
fn scalars(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let values: Vec<Value> = (3..9).map(|i| a.value(i)).collect();
    let dyadic = inertia(c, &a.value(2), &values)?;
    base::construct(c, &a.value(0), vec![dyadic, a.value(1)], vec![])
}
fn unsupported(c: &Ctx<'_>, a: &Args, symbol: &str) -> Result<Value> {
    let left_class = attr::get(c, &a.value(0), "__class__")?;
    let left = c
        .host
        .format_object(&attr::get(c, &left_class, "__name__")?)?;
    let right_class = attr::get(c, &a.value(1), "__class__")?;
    let right = c
        .host
        .format_object(&attr::get(c, &right_class, "__name__")?)?;
    Err(Error::Type(format!(
        "unsupported operand type(s) for {symbol}: '{left}' and '{right}'"
    ))
    .into())
}
pub static NEW: Op = Op::method(
    "Inertia.__new__",
    "sympy.physics.mechanics.inertia.Inertia.__new__",
    "Inertia",
    &[
        pos("cls", Ty::Any),
        pos("dyadic", Ty::Any),
        pos("point", Ty::Any),
    ],
    Ty::Any,
    new,
)
.borrow_objects()
.staticmethod();
pub static SCALARS: Op = Op::method(
    "Inertia.from_inertia_scalars",
    "sympy.physics.mechanics.inertia.Inertia.from_inertia_scalars",
    "Inertia",
    &[
        pos("cls", Ty::Any),
        pos("point", Ty::Any),
        pos("frame", Ty::Any),
        pos("ixx", Ty::Any),
        pos("iyy", Ty::Any),
        pos("izz", Ty::Any),
        opt("ixy", Ty::Any, Lit::Int(0)),
        opt("iyz", Ty::Any, Lit::Int(0)),
        opt("izx", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    scalars,
)
.borrow_objects()
.classmethod();
pub static INERTIA: Op = Op::function(
    "inertia",
    "sympy.physics.mechanics.inertia.inertia",
    &[
        pos("frame", Ty::Any),
        pos("ixx", Ty::Any),
        pos("iyy", Ty::Any),
        pos("izz", Ty::Any),
        opt("ixy", Ty::Any, Lit::Int(0)),
        opt("iyz", Ty::Any, Lit::Int(0)),
        opt("izx", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    |c, a| {
        inertia(
            c,
            &a.value(0),
            &(1..7).map(|i| a.value(i)).collect::<Vec<_>>(),
        )
    },
)
.borrow_objects();
pub static POINT: Op = Op::function(
    "inertia_of_point_mass",
    "sympy.physics.mechanics.inertia.inertia_of_point_mass",
    &[
        pos("mass", Ty::Any),
        pos("pos_vec", Ty::Any),
        pos("frame", Ty::Any),
    ],
    Ty::Any,
    |c, a| crate::ops::slim_ph5_body::point_inertia(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static ADD: Op = Op::method(
    "Inertia.__add__",
    "sympy.physics.mechanics.inertia.Inertia.__add__",
    "Inertia",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| unsupported(c, a, "+"),
)
.borrow_objects();
pub static MUL: Op = Op::method(
    "Inertia.__mul__",
    "sympy.physics.mechanics.inertia.Inertia.__mul__",
    "Inertia",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    |c, a| unsupported(c, a, "*"),
)
.borrow_objects();
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.inertia.Inertia",
    name: "Inertia",
    module: "sympy.physics.mechanics.inertia",
    properties: &[],
    methods: &[&NEW, &SCALARS, &ADD, &MUL],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[],
    layout: Layout::TupleSubclass {
        typename: "Inertia",
        fields: &["dyadic", "point"],
        dict: false,
    },
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__slots__", || Value::Tuple(vec![]))],
};
crate::register_ops! { NEW, SCALARS, INERTIA, POINT, ADD, MUL, AR3_ADAPTER_MECH_POINT_INERTIA, }
crate::register_classes! { CLASS, }
crate::register_shapes! { SHAPE, }
crate::register_class_attrs! { ATTRS, }

// Legacy adapter metadata; share the registered kernel and protocol flags.
pub static AR3_ADAPTER_MECH_POINT_INERTIA: Op = {
    let mut op = Op::function_alias(
        &POINT,
        "_adapter.ar3._mech_point_inertia",
        "sympy_bela._runtime.adapter.ar3._mech_point_inertia",
    )
    .source_documentation(None);
    op.params = &[
        pos("mass", Ty::Any),
        pos("pos", Ty::Any),
        pos("frame", Ty::Any),
    ];
    op.bind_policy.diagnostic_name = Some("_mech_point_inertia");
    op
};
