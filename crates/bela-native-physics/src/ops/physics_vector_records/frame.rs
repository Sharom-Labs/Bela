//! ReferenceFrame canonical class descriptor and view-only field properties.
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Property},
};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Arith, Ctx, Result, Value, raw_ops};

pub static ITER: Op = Op::method(
    "ReferenceFrame.__iter__",
    "sympy.physics.vector.frame.ReferenceFrame.__iter__",
    "ReferenceFrame",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let this = a.value(0);
        let values = ["x", "y", "z"]
            .into_iter()
            .map(|field| attr::get(c, &this, field))
            .collect::<crate::Result<Vec<_>>>()?;
        crate::object::iter::of(c, &Value::Tuple(values))
    },
)
.source_frame();

pub static PARTIAL: Op = Op::method(
    "ReferenceFrame.partial_velocity",
    "sympy.physics.vector.frame.ReferenceFrame.partial_velocity",
    "ReferenceFrame",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        varargs("gen_speeds", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let velocity = attr::call(c, &a.value(0), "ang_vel_in", vec![a.value(1)])?;
        let result = super::partial_velocity::partials(
            c,
            &Value::Shared(crate::object::list::new(vec![velocity]).object()),
            &Value::Tuple(a.varargs.clone()),
        )?;
        super::partial_velocity::unpack(c, &result)
    },
)
.source_frame();

fn dyadic(c: &Ctx<'_>, frame: &Value, left: &str, right: &str) -> Result<Value> {
    let basis = attr::get(c, frame, left)?;
    let outer = attr::get(c, &basis, "outer")?;
    let other = attr::get(c, frame, right)?;
    base::construct(c, &outer, vec![other], vec![])
}

pub static REPR: Op = Op::alias(
    &crate::ops::frame_display26::FRAME_STR,
    "ReferenceFrame.__repr__",
    "sympy.physics.vector.frame.ReferenceFrame.__repr__",
    "ReferenceFrameOwner",
);

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.vector.frame.ReferenceFrame",
    name: "ReferenceFrame",
    module: "sympy.physics.vector.frame",
    properties: &[
        Property {
            name: "xx",
            get: |c, v| dyadic(c, v, "x", "x"),
            set: None,
        },
        Property {
            name: "xy",
            get: |c, v| dyadic(c, v, "x", "y"),
            set: None,
        },
        Property {
            name: "xz",
            get: |c, v| dyadic(c, v, "x", "z"),
            set: None,
        },
        Property {
            name: "yx",
            get: |c, v| dyadic(c, v, "y", "x"),
            set: None,
        },
        Property {
            name: "yy",
            get: |c, v| dyadic(c, v, "y", "y"),
            set: None,
        },
        Property {
            name: "yz",
            get: |c, v| dyadic(c, v, "y", "z"),
            set: None,
        },
        Property {
            name: "zx",
            get: |c, v| dyadic(c, v, "z", "x"),
            set: None,
        },
        Property {
            name: "zy",
            get: |c, v| dyadic(c, v, "z", "y"),
            set: None,
        },
        Property {
            name: "zz",
            get: |c, v| dyadic(c, v, "z", "z"),
            set: None,
        },
        Property {
            name: "u",
            get: |c, v| {
                let left = attr::get(c, v, "xx")?;
                let middle = attr::get(c, v, "yy")?;
                let first = raw_ops::binary(c, Arith::Add, &left, &middle)?;
                let right = attr::get(c, v, "zz")?;
                raw_ops::binary(c, Arith::Add, &first, &right)
            },
            set: None,
        },
        Property {
            name: "x",
            get: |c, v| attr::get(c, v, "_x"),
            set: None,
        },
        Property {
            name: "y",
            get: |c, v| attr::get(c, v, "_y"),
            set: None,
        },
        Property {
            name: "z",
            get: |c, v| attr::get(c, v, "_z"),
            set: None,
        },
    ],
    methods: &[
        &super::frame_state::INIT,
        &super::frame_state::GETITEM,
        &ITER,
        &PARTIAL,
        &crate::ops::frame_display26::FRAME_STR,
        &REPR,
        &super::frame_graph::PATH,
        &super::frame_graph::DCM,
        &super::frame_orientation::STORE_DCM,
        &super::frame_orientation::AXIS,
        &super::frame_orientation::ORIENT,
        &super::frame_orientation::ORIENT_NEW,
        &super::frame_rotations::ROT,
        &super::frame_rotations::PARSE,
        &super::frame_rotations::BODY,
        &super::frame_rotations::SPACE,
        &super::frame_rotations::W_DIFF,
        &super::frame_rotations::EXPLICIT,
        &super::frame_rotations::DCM,
        &super::frame_rotations::QUATERNION,
        &super::frame_queries::VARIABLE_MAP,
        &super::frame_queries::SET_VEL,
        &super::frame_queries::SET_ACC,
        &super::frame_queries::VEL,
        &super::frame_queries::ACC,
    ],
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("_count", || Value::int(0))],
};
crate::register_classes! { CLASS, }
crate::register_class_attrs! { ATTRS, }
crate::register_ops! { ITER, PARTIAL, }
