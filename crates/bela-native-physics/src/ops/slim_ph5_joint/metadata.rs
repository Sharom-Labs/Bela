//! Declarative joint signatures, class identities, and layouts.
use super::*;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
pub static JOINT_INIT: Op = Op::method(
    "Joint.__init__",
    "sympy.physics.mechanics.joint.Joint.__init__",
    "Joint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
        opt("speeds", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
        opt("parent_axis", Ty::Any, Lit::None),
        opt("child_axis", Ty::Any, Lit::None),
        opt("parent_joint_pos", Ty::Any, Lit::None),
        opt("child_joint_pos", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        initialize::run(
            c,
            &a.value(0),
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
                a.value(12),
                a.value(13),
            ]),
        )
    },
)
.source_frame();
pub static JOINT_STR: Op = Op::method(
    "Joint.__str__",
    "sympy.physics.mechanics.joint.Joint.__str__",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "Joint"),
)
.borrow_objects();
pub static JOINT_REPR: Op = Op::method(
    "Joint.__repr__",
    "sympy.physics.mechanics.joint.Joint.__repr__",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "__str__", vec![]),
)
.borrow_objects();
pub static JOINT_GENERATE_COORDINATES: Op = Op::method(
    "Joint._generate_coordinates",
    "sympy.physics.mechanics.joint.Joint._generate_coordinates",
    "Joint",
    &[pos("self", Ty::Any), pos("coordinates", Ty::Any)],
    Ty::Any,
    |c, a| {
        let _ = (c, a);
        Ok(Value::None)
    },
)
.source_documentation(Some("Generate Matrix of the joint's generalized coordinates."))
.borrow_objects();
pub static JOINT_GENERATE_SPEEDS: Op = Op::method(
    "Joint._generate_speeds",
    "sympy.physics.mechanics.joint.Joint._generate_speeds",
    "Joint",
    &[pos("self", Ty::Any), pos("speeds", Ty::Any)],
    Ty::Any,
    |c, a| {
        let _ = (c, a);
        Ok(Value::None)
    },
)
.source_documentation(Some("Generate Matrix of the joint's generalized speeds."))
.borrow_objects();
pub static JOINT_ORIENT_FRAMES: Op = Op::method(
    "Joint._orient_frames",
    "sympy.physics.mechanics.joint.Joint._orient_frames",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let _ = (c, a);
        Ok(Value::None)
    },
)
.source_documentation(Some("Orient frames as per the joint."))
.borrow_objects();
pub static JOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "Joint._set_angular_velocity",
    "sympy.physics.mechanics.joint.Joint._set_angular_velocity",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let _ = (c, a);
        Ok(Value::None)
    },
)
.source_documentation(Some("Set angular velocity of the joint related frames."))
.borrow_objects();
pub static JOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "Joint._set_linear_velocity",
    "sympy.physics.mechanics.joint.Joint._set_linear_velocity",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| {
        let _ = (c, a);
        Ok(Value::None)
    },
)
.source_documentation(Some("Set velocity of related points to the joint."))
.borrow_objects();
pub static JOINT_TO_VECTOR: Op = Op::method(
    "Joint._to_vector",
    "sympy.physics.mechanics.joint.Joint._to_vector",
    "Joint",
    &[pos("matrix", Ty::Any), pos("frame", Ty::Any)],
    Ty::Any,
    |c, a| helpers::to_vector(c, a.value(0), a.value(1)),
)
.borrow_objects()
.source_documentation(Some("Converts a matrix to a vector in the given frame."))
.staticmethod();
pub static JOINT_AXIS: Op = Op::method(
    "Joint._axis",
    "sympy.physics.mechanics.joint.Joint._axis",
    "Joint",
    &[pos("ax", Ty::Any), varargs("frames", Ty::Any)],
    Ty::Any,
    |c, a| helpers::axis(c, &a.value(0), &Value::Tuple(a.varargs.clone())),
)
.borrow_objects()
.source_documentation(Some("Check whether an axis is fixed in one of the frames."))
.staticmethod();
pub static JOINT_CHOOSE_ROTATION_AXIS: Op = Op::method(
    "Joint._choose_rotation_axis",
    "sympy.physics.mechanics.joint.Joint._choose_rotation_axis",
    "Joint",
    &[pos("frame", Ty::Any), pos("axis", Ty::Any)],
    Ty::Any,
    |c, a| helpers::rotation_axis(c, &a.value(0), &a.value(1)),
)
.borrow_objects()
.staticmethod();
pub static JOINT_CREATE_ALIGNED_INTERFRAME: Op = Op::method(
    "Joint._create_aligned_interframe",
    "sympy.physics.mechanics.joint.Joint._create_aligned_interframe",
    "Joint",
    &[
        pos("frame", Ty::Any),
        pos("align_axis", Ty::Any),
        opt("frame_axis", Ty::Any, Lit::None),
        opt("frame_name", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| helpers::aligned(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3)),
)
.borrow_objects()
.source_documentation(Some("\nReturns an intermediate frame, where the ``frame_axis`` defined in\n``frame`` is aligned with ``axis``. By default this means that the X\naxis will be aligned with ``axis``.\n\nParameters\n==========\n\nframe : BodyBase or ReferenceFrame\n    The body or reference frame with respect to which the intermediate\n    frame is oriented.\nalign_axis : Vector\n    The vector with respect to which the intermediate frame will be\n    aligned.\nframe_axis : Vector\n    The vector of the frame which should get aligned with ``axis``. The\n    default is the X axis of the frame.\nframe_name : string\n    Name of the to be created intermediate frame. The default adds\n    \"_int_frame\" to the name of ``frame``.\n\nExample\n=======\n\nAn intermediate frame, where the X axis of the parent becomes aligned\nwith ``parent.y + parent.z`` can be created as follows:\n\n>>> from sympy.physics.mechanics.joint import Joint\n>>> from sympy.physics.mechanics import RigidBody\n>>> parent = RigidBody('parent')\n>>> parent_interframe = Joint._create_aligned_interframe(\n...     parent, parent.y + parent.z)\n>>> parent_interframe\nparent_int_frame\n>>> parent.frame.dcm(parent_interframe)\nMatrix([\n[        0, -sqrt(2)/2, -sqrt(2)/2],\n[sqrt(2)/2,        1/2,       -1/2],\n[sqrt(2)/2,       -1/2,        1/2]])\n>>> (parent.y + parent.z).express(parent_interframe)\nsqrt(2)*parent_int_frame.x\n\nNotes\n=====\n\nThe direction cosine matrix between the given frame and intermediate\nframe is formed using a simple rotation about an axis that is normal to\nboth ``align_axis`` and ``frame_axis``. In general, the normal axis is\nformed by crossing the ``frame_axis`` with the ``align_axis``. The\nexception is if the axes are parallel with opposite directions, in which\ncase the rotation vector is chosen using the rules in the following\ntable with the vectors expressed in the given frame:\n\n.. list-table::\n   :header-rows: 1\n\n   * - ``align_axis``\n     - ``frame_axis``\n     - ``rotation_axis``\n   * - ``-x``\n     - ``x``\n     - ``z``\n   * - ``-y``\n     - ``y``\n     - ``x``\n   * - ``-z``\n     - ``z``\n     - ``y``\n   * - ``-x-y``\n     - ``x+y``\n     - ``z``\n   * - ``-y-z``\n     - ``y+z``\n     - ``x``\n   * - ``-x-z``\n     - ``x+z``\n     - ``y``\n   * - ``-x-y-z``\n     - ``x+y+z``\n     - ``(x+y+z) × x``\n\n"))
.staticmethod();
pub static JOINT_GENERATE_KDES: Op = Op::method(
    "Joint._generate_kdes",
    "sympy.physics.mechanics.joint.Joint._generate_kdes",
    "Joint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::kdes(c, &a.value(0)),
)
.source_documentation(Some("Generate kinematical differential equations."))
.borrow_objects();
pub static JOINT_LOCATE_JOINT_POS: Op = Op::method(
    "Joint._locate_joint_pos",
    "sympy.physics.mechanics.joint.Joint._locate_joint_pos",
    "Joint",
    &[
        pos("self", Ty::Any),
        pos("body", Ty::Any),
        pos("joint_pos", Ty::Any),
        opt("body_frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| helpers::position(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3)),
)
.source_documentation(Some("Returns the attachment point of a body."))
.borrow_objects();
pub static JOINT_LOCATE_JOINT_FRAME: Op = Op::method(
    "Joint._locate_joint_frame",
    "sympy.physics.mechanics.joint.Joint._locate_joint_frame",
    "Joint",
    &[
        pos("self", Ty::Any),
        pos("body", Ty::Any),
        pos("interframe", Ty::Any),
        opt("body_frame", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| helpers::frame(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3)),
)
.source_documentation(Some("Returns the attachment frame of a body."))
.borrow_objects();
pub static JOINT_FILL_COORDINATE_LIST: Op = Op::method(
    "Joint._fill_coordinate_list",
    "sympy.physics.mechanics.joint.Joint._fill_coordinate_list",
    "Joint",
    &[
        pos("self", Ty::Any),
        pos("coordinates", Ty::Any),
        pos("n_coords", Ty::Int),
        opt("label", Ty::Any, Lit::Str("q")),
        opt("offset", Ty::Int, Lit::Int(0)),
        opt("number_single", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        coordinates::fill(
            c,
            &a.value(0),
            &a.value(1),
            a.int(c, 2)?,
            &a.value(3),
            a.int(c, 4)?,
            &a.value(5),
        )
    },
)
.source_documentation(Some("Helper method for _generate_coordinates and _generate_speeds.\n\nParameters\n==========\n\ncoordinates : iterable\n    Iterable of coordinates or speeds that have been provided.\nn_coords : Integer\n    Number of coordinates that should be returned.\nlabel : String, optional\n    Coordinate type either 'q' (coordinates) or 'u' (speeds). The\n    Default is 'q'.\noffset : Integer\n    Count offset when creating new dynamicsymbols. The default is 0.\nnumber_single : Boolean\n    Boolean whether if n_coords == 1, number should still be used. The\n    default is False.\n\n"))
.borrow_objects();
pub static JOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.Joint",
    name: "Joint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &JOINT_INIT,
        &JOINT_STR,
        &JOINT_REPR,
        &JOINT_GENERATE_COORDINATES,
        &JOINT_GENERATE_SPEEDS,
        &JOINT_ORIENT_FRAMES,
        &JOINT_SET_ANGULAR_VELOCITY,
        &JOINT_SET_LINEAR_VELOCITY,
        &JOINT_TO_VECTOR,
        &JOINT_AXIS,
        &JOINT_CHOOSE_ROTATION_AXIS,
        &JOINT_CREATE_ALIGNED_INTERFRAME,
        &JOINT_GENERATE_KDES,
        &JOINT_LOCATE_JOINT_POS,
        &JOINT_LOCATE_JOINT_FRAME,
        &JOINT_FILL_COORDINATE_LIST,
    ],
    properties: &[
        Property {
            name: "name",
            get: |c, v| attr::get(c, v, "_name"),
            set: None,
        },
        Property {
            name: "parent",
            get: |c, v| attr::get(c, v, "_parent"),
            set: None,
        },
        Property {
            name: "child",
            get: |c, v| attr::get(c, v, "_child"),
            set: None,
        },
        Property {
            name: "coordinates",
            get: |c, v| attr::get(c, v, "_coordinates"),
            set: None,
        },
        Property {
            name: "speeds",
            get: |c, v| attr::get(c, v, "_speeds"),
            set: None,
        },
        Property {
            name: "kdes",
            get: |c, v| attr::get(c, v, "_kdes"),
            set: None,
        },
        Property {
            name: "parent_axis",
            get: |c, v| attr::get(c, v, "_parent_axis"),
            set: None,
        },
        Property {
            name: "child_axis",
            get: |c, v| attr::get(c, v, "_child_axis"),
            set: None,
        },
        Property {
            name: "parent_point",
            get: |c, v| attr::get(c, v, "_parent_point"),
            set: None,
        },
        Property {
            name: "child_point",
            get: |c, v| attr::get(c, v, "_child_point"),
            set: None,
        },
        Property {
            name: "parent_interframe",
            get: |c, v| attr::get(c, v, "_parent_interframe"),
            set: None,
        },
        Property {
            name: "child_interframe",
            get: |c, v| attr::get(c, v, "_child_interframe"),
            set: None,
        },
    ],
};
static JOINT_SHAPE: Shape = Shape {
    class: &JOINT,
    mro: &[],
    layout: Layout::Dict,
};
static JOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &JOINT,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(vec![
            Value::str("_generate_coordinates"),
            Value::str("_generate_speeds"),
            Value::str("_orient_frames"),
            Value::str("_set_angular_velocity"),
            Value::str("_set_linear_velocity"),
        ])
    })],
};
pub static PINJOINT_INIT: Op = Op::method(
    "PinJoint.__init__",
    "sympy.physics.mechanics.joint.PinJoint.__init__",
    "PinJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
        opt("speeds", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
        opt("parent_axis", Ty::Any, Lit::None),
        opt("child_axis", Ty::Any, Lit::None),
        opt("joint_axis", Ty::Any, Lit::None),
        opt("parent_joint_pos", Ty::Any, Lit::None),
        opt("child_joint_pos", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "PinJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
                a.value(12),
                a.value(13),
                a.value(14),
            ]),
        )
    },
)
.source_frame();
pub static PINJOINT_STR: Op = Op::method(
    "PinJoint.__str__",
    "sympy.physics.mechanics.joint.PinJoint.__str__",
    "PinJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "PinJoint"),
)
.borrow_objects();
pub static PINJOINT_GENERATE_COORDINATES: Op = Op::method(
    "PinJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.PinJoint._generate_coordinates",
    "PinJoint",
    &[pos("self", Ty::Any), pos("coordinate", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PinJoint", "q"),
)
.borrow_objects();
pub static PINJOINT_GENERATE_SPEEDS: Op = Op::method(
    "PinJoint._generate_speeds",
    "sympy.physics.mechanics.joint.PinJoint._generate_speeds",
    "PinJoint",
    &[pos("self", Ty::Any), pos("speed", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PinJoint", "u"),
)
.borrow_objects();
pub static PINJOINT_ORIENT_FRAMES: Op = Op::method(
    "PinJoint._orient_frames",
    "sympy.physics.mechanics.joint.PinJoint._orient_frames",
    "PinJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PinJoint", "orient"),
)
.borrow_objects();
pub static PINJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "PinJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.PinJoint._set_angular_velocity",
    "PinJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PinJoint", "angular"),
)
.borrow_objects();
pub static PINJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "PinJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.PinJoint._set_linear_velocity",
    "PinJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PinJoint", "linear"),
)
.borrow_objects();
pub static PINJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.PinJoint",
    name: "PinJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &PINJOINT_INIT,
        &PINJOINT_STR,
        &PINJOINT_GENERATE_COORDINATES,
        &PINJOINT_GENERATE_SPEEDS,
        &PINJOINT_ORIENT_FRAMES,
        &PINJOINT_SET_ANGULAR_VELOCITY,
        &PINJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[Property {
        name: "joint_axis",
        get: |c, v| attr::get(c, v, "_joint_axis"),
        set: None,
    }],
};
static PINJOINT_SHAPE: Shape = Shape {
    class: &PINJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static PINJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &PINJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static PRISMATICJOINT_INIT: Op = Op::method(
    "PrismaticJoint.__init__",
    "sympy.physics.mechanics.joint.PrismaticJoint.__init__",
    "PrismaticJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
        opt("speeds", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
        opt("parent_axis", Ty::Any, Lit::None),
        opt("child_axis", Ty::Any, Lit::None),
        opt("joint_axis", Ty::Any, Lit::None),
        opt("parent_joint_pos", Ty::Any, Lit::None),
        opt("child_joint_pos", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "PrismaticJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
                a.value(12),
                a.value(13),
                a.value(14),
            ]),
        )
    },
)
.source_frame();
pub static PRISMATICJOINT_STR: Op = Op::method(
    "PrismaticJoint.__str__",
    "sympy.physics.mechanics.joint.PrismaticJoint.__str__",
    "PrismaticJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "PrismaticJoint"),
)
.borrow_objects();
pub static PRISMATICJOINT_GENERATE_COORDINATES: Op = Op::method(
    "PrismaticJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.PrismaticJoint._generate_coordinates",
    "PrismaticJoint",
    &[pos("self", Ty::Any), pos("coordinate", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PrismaticJoint", "q"),
)
.borrow_objects();
pub static PRISMATICJOINT_GENERATE_SPEEDS: Op = Op::method(
    "PrismaticJoint._generate_speeds",
    "sympy.physics.mechanics.joint.PrismaticJoint._generate_speeds",
    "PrismaticJoint",
    &[pos("self", Ty::Any), pos("speed", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PrismaticJoint", "u"),
)
.borrow_objects();
pub static PRISMATICJOINT_ORIENT_FRAMES: Op = Op::method(
    "PrismaticJoint._orient_frames",
    "sympy.physics.mechanics.joint.PrismaticJoint._orient_frames",
    "PrismaticJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PrismaticJoint", "orient"),
)
.borrow_objects();
pub static PRISMATICJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "PrismaticJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.PrismaticJoint._set_angular_velocity",
    "PrismaticJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PrismaticJoint", "angular"),
)
.borrow_objects();
pub static PRISMATICJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "PrismaticJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.PrismaticJoint._set_linear_velocity",
    "PrismaticJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PrismaticJoint", "linear"),
)
.borrow_objects();
pub static PRISMATICJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.PrismaticJoint",
    name: "PrismaticJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &PRISMATICJOINT_INIT,
        &PRISMATICJOINT_STR,
        &PRISMATICJOINT_GENERATE_COORDINATES,
        &PRISMATICJOINT_GENERATE_SPEEDS,
        &PRISMATICJOINT_ORIENT_FRAMES,
        &PRISMATICJOINT_SET_ANGULAR_VELOCITY,
        &PRISMATICJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[Property {
        name: "joint_axis",
        get: |c, v| attr::get(c, v, "_joint_axis"),
        set: None,
    }],
};
static PRISMATICJOINT_SHAPE: Shape = Shape {
    class: &PRISMATICJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static PRISMATICJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &PRISMATICJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static CYLINDRICALJOINT_INIT: Op = Op::method(
    "CylindricalJoint.__init__",
    "sympy.physics.mechanics.joint.CylindricalJoint.__init__",
    "CylindricalJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("rotation_coordinate", Ty::Any, Lit::None),
        opt("translation_coordinate", Ty::Any, Lit::None),
        opt("rotation_speed", Ty::Any, Lit::None),
        opt("translation_speed", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
        opt("joint_axis", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "CylindricalJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
                a.value(12),
            ]),
        )
    },
)
.source_frame();
pub static CYLINDRICALJOINT_STR: Op = Op::method(
    "CylindricalJoint.__str__",
    "sympy.physics.mechanics.joint.CylindricalJoint.__str__",
    "CylindricalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "CylindricalJoint"),
)
.borrow_objects();
pub static CYLINDRICALJOINT_GENERATE_COORDINATES: Op = Op::method(
    "CylindricalJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.CylindricalJoint._generate_coordinates",
    "CylindricalJoint",
    &[pos("self", Ty::Any), pos("coordinates", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "CylindricalJoint", "q"),
)
.borrow_objects();
pub static CYLINDRICALJOINT_GENERATE_SPEEDS: Op = Op::method(
    "CylindricalJoint._generate_speeds",
    "sympy.physics.mechanics.joint.CylindricalJoint._generate_speeds",
    "CylindricalJoint",
    &[pos("self", Ty::Any), pos("speeds", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "CylindricalJoint", "u"),
)
.borrow_objects();
pub static CYLINDRICALJOINT_ORIENT_FRAMES: Op = Op::method(
    "CylindricalJoint._orient_frames",
    "sympy.physics.mechanics.joint.CylindricalJoint._orient_frames",
    "CylindricalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "CylindricalJoint", "orient"),
)
.borrow_objects();
pub static CYLINDRICALJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "CylindricalJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.CylindricalJoint._set_angular_velocity",
    "CylindricalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "CylindricalJoint", "angular"),
)
.borrow_objects();
pub static CYLINDRICALJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "CylindricalJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.CylindricalJoint._set_linear_velocity",
    "CylindricalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "CylindricalJoint", "linear"),
)
.borrow_objects();
pub static CYLINDRICALJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.CylindricalJoint",
    name: "CylindricalJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &CYLINDRICALJOINT_INIT,
        &CYLINDRICALJOINT_STR,
        &CYLINDRICALJOINT_GENERATE_COORDINATES,
        &CYLINDRICALJOINT_GENERATE_SPEEDS,
        &CYLINDRICALJOINT_ORIENT_FRAMES,
        &CYLINDRICALJOINT_SET_ANGULAR_VELOCITY,
        &CYLINDRICALJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[
        Property {
            name: "joint_axis",
            get: |c, v| attr::get(c, v, "_joint_axis"),
            set: None,
        },
        Property {
            name: "rotation_coordinate",
            get: |c, v| leaves::property(c, v, "rotation_coordinate"),
            set: None,
        },
        Property {
            name: "translation_coordinate",
            get: |c, v| leaves::property(c, v, "translation_coordinate"),
            set: None,
        },
        Property {
            name: "rotation_speed",
            get: |c, v| leaves::property(c, v, "rotation_speed"),
            set: None,
        },
        Property {
            name: "translation_speed",
            get: |c, v| leaves::property(c, v, "translation_speed"),
            set: None,
        },
    ],
};
static CYLINDRICALJOINT_SHAPE: Shape = Shape {
    class: &CYLINDRICALJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static CYLINDRICALJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &CYLINDRICALJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static PLANARJOINT_INIT: Op = Op::method(
    "PlanarJoint.__init__",
    "sympy.physics.mechanics.joint.PlanarJoint.__init__",
    "PlanarJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("rotation_coordinate", Ty::Any, Lit::None),
        opt("planar_coordinates", Ty::Any, Lit::None),
        opt("rotation_speed", Ty::Any, Lit::None),
        opt("planar_speeds", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "PlanarJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
            ]),
        )
    },
)
.source_frame();
pub static PLANARJOINT_STR: Op = Op::method(
    "PlanarJoint.__str__",
    "sympy.physics.mechanics.joint.PlanarJoint.__str__",
    "PlanarJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "PlanarJoint"),
)
.borrow_objects();
pub static PLANARJOINT_GENERATE_COORDINATES: Op = Op::method(
    "PlanarJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.PlanarJoint._generate_coordinates",
    "PlanarJoint",
    &[pos("self", Ty::Any), pos("coordinates", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PlanarJoint", "q"),
)
.borrow_objects();
pub static PLANARJOINT_GENERATE_SPEEDS: Op = Op::method(
    "PlanarJoint._generate_speeds",
    "sympy.physics.mechanics.joint.PlanarJoint._generate_speeds",
    "PlanarJoint",
    &[pos("self", Ty::Any), pos("speeds", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "PlanarJoint", "u"),
)
.borrow_objects();
pub static PLANARJOINT_ORIENT_FRAMES: Op = Op::method(
    "PlanarJoint._orient_frames",
    "sympy.physics.mechanics.joint.PlanarJoint._orient_frames",
    "PlanarJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PlanarJoint", "orient"),
)
.borrow_objects();
pub static PLANARJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "PlanarJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.PlanarJoint._set_angular_velocity",
    "PlanarJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PlanarJoint", "angular"),
)
.borrow_objects();
pub static PLANARJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "PlanarJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.PlanarJoint._set_linear_velocity",
    "PlanarJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "PlanarJoint", "linear"),
)
.borrow_objects();
pub static PLANARJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.PlanarJoint",
    name: "PlanarJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &PLANARJOINT_INIT,
        &PLANARJOINT_STR,
        &PLANARJOINT_GENERATE_COORDINATES,
        &PLANARJOINT_GENERATE_SPEEDS,
        &PLANARJOINT_ORIENT_FRAMES,
        &PLANARJOINT_SET_ANGULAR_VELOCITY,
        &PLANARJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[
        Property {
            name: "rotation_coordinate",
            get: |c, v| leaves::property(c, v, "rotation_coordinate"),
            set: None,
        },
        Property {
            name: "planar_coordinates",
            get: |c, v| leaves::property(c, v, "planar_coordinates"),
            set: None,
        },
        Property {
            name: "rotation_speed",
            get: |c, v| leaves::property(c, v, "rotation_speed"),
            set: None,
        },
        Property {
            name: "planar_speeds",
            get: |c, v| leaves::property(c, v, "planar_speeds"),
            set: None,
        },
        Property {
            name: "rotation_axis",
            get: |c, v| leaves::property(c, v, "rotation_axis"),
            set: None,
        },
        Property {
            name: "planar_vectors",
            get: |c, v| leaves::property(c, v, "planar_vectors"),
            set: None,
        },
    ],
};
static PLANARJOINT_SHAPE: Shape = Shape {
    class: &PLANARJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static PLANARJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &PLANARJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static SPHERICALJOINT_INIT: Op = Op::method(
    "SphericalJoint.__init__",
    "sympy.physics.mechanics.joint.SphericalJoint.__init__",
    "SphericalJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("coordinates", Ty::Any, Lit::None),
        opt("speeds", Ty::Any, Lit::None),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
        opt("rot_type", Ty::Any, Lit::Str("BODY")),
        opt("amounts", Ty::Any, Lit::None),
        opt("rot_order", Ty::Any, Lit::Int(123)),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "SphericalJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
                a.value(8),
                a.value(9),
                a.value(10),
                a.value(11),
                a.value(12),
            ]),
        )
    },
)
.source_frame();
pub static SPHERICALJOINT_STR: Op = Op::method(
    "SphericalJoint.__str__",
    "sympy.physics.mechanics.joint.SphericalJoint.__str__",
    "SphericalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "SphericalJoint"),
)
.borrow_objects();
pub static SPHERICALJOINT_GENERATE_COORDINATES: Op = Op::method(
    "SphericalJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.SphericalJoint._generate_coordinates",
    "SphericalJoint",
    &[pos("self", Ty::Any), pos("coordinates", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "SphericalJoint", "q"),
)
.borrow_objects();
pub static SPHERICALJOINT_GENERATE_SPEEDS: Op = Op::method(
    "SphericalJoint._generate_speeds",
    "sympy.physics.mechanics.joint.SphericalJoint._generate_speeds",
    "SphericalJoint",
    &[pos("self", Ty::Any), pos("speeds", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "SphericalJoint", "u"),
)
.borrow_objects();
pub static SPHERICALJOINT_ORIENT_FRAMES: Op = Op::method(
    "SphericalJoint._orient_frames",
    "sympy.physics.mechanics.joint.SphericalJoint._orient_frames",
    "SphericalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "SphericalJoint", "orient"),
)
.borrow_objects();
pub static SPHERICALJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "SphericalJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.SphericalJoint._set_angular_velocity",
    "SphericalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "SphericalJoint", "angular"),
)
.borrow_objects();
pub static SPHERICALJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "SphericalJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.SphericalJoint._set_linear_velocity",
    "SphericalJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "SphericalJoint", "linear"),
)
.borrow_objects();
pub static SPHERICALJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.SphericalJoint",
    name: "SphericalJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &SPHERICALJOINT_INIT,
        &SPHERICALJOINT_STR,
        &SPHERICALJOINT_GENERATE_COORDINATES,
        &SPHERICALJOINT_GENERATE_SPEEDS,
        &SPHERICALJOINT_ORIENT_FRAMES,
        &SPHERICALJOINT_SET_ANGULAR_VELOCITY,
        &SPHERICALJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[],
};
static SPHERICALJOINT_SHAPE: Shape = Shape {
    class: &SPHERICALJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static SPHERICALJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &SPHERICALJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
pub static WELDJOINT_INIT: Op = Op::method(
    "WeldJoint.__init__",
    "sympy.physics.mechanics.joint.WeldJoint.__init__",
    "WeldJoint",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("parent", Ty::Any),
        pos("child", Ty::Any),
        opt("parent_point", Ty::Any, Lit::None),
        opt("child_point", Ty::Any, Lit::None),
        opt("parent_interframe", Ty::Any, Lit::None),
        opt("child_interframe", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| {
        leaves::initialize(
            c,
            &a.value(0),
            "WeldJoint",
            &Value::Tuple(vec![
                a.value(1),
                a.value(2),
                a.value(3),
                a.value(4),
                a.value(5),
                a.value(6),
                a.value(7),
            ]),
        )
    },
)
.source_frame();
pub static WELDJOINT_STR: Op = Op::method(
    "WeldJoint.__str__",
    "sympy.physics.mechanics.joint.WeldJoint.__str__",
    "WeldJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| initialize::string(c, &a.value(0), "WeldJoint"),
)
.borrow_objects();
pub static WELDJOINT_GENERATE_COORDINATES: Op = Op::method(
    "WeldJoint._generate_coordinates",
    "sympy.physics.mechanics.joint.WeldJoint._generate_coordinates",
    "WeldJoint",
    &[pos("self", Ty::Any), pos("coordinate", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "WeldJoint", "q"),
)
.borrow_objects();
pub static WELDJOINT_GENERATE_SPEEDS: Op = Op::method(
    "WeldJoint._generate_speeds",
    "sympy.physics.mechanics.joint.WeldJoint._generate_speeds",
    "WeldJoint",
    &[pos("self", Ty::Any), pos("speed", Ty::Any)],
    Ty::Any,
    |c, a| coordinates::generate(c, &a.value(0), &a.value(1), "WeldJoint", "u"),
)
.borrow_objects();
pub static WELDJOINT_ORIENT_FRAMES: Op = Op::method(
    "WeldJoint._orient_frames",
    "sympy.physics.mechanics.joint.WeldJoint._orient_frames",
    "WeldJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "WeldJoint", "orient"),
)
.borrow_objects();
pub static WELDJOINT_SET_ANGULAR_VELOCITY: Op = Op::method(
    "WeldJoint._set_angular_velocity",
    "sympy.physics.mechanics.joint.WeldJoint._set_angular_velocity",
    "WeldJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "WeldJoint", "angular"),
)
.borrow_objects();
pub static WELDJOINT_SET_LINEAR_VELOCITY: Op = Op::method(
    "WeldJoint._set_linear_velocity",
    "sympy.physics.mechanics.joint.WeldJoint._set_linear_velocity",
    "WeldJoint",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| kinematics::run(c, &a.value(0), "WeldJoint", "linear"),
)
.borrow_objects();
pub static WELDJOINT: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.joint.WeldJoint",
    name: "WeldJoint",
    module: "sympy.physics.mechanics.joint",
    methods: &[
        &WELDJOINT_INIT,
        &WELDJOINT_STR,
        &WELDJOINT_GENERATE_COORDINATES,
        &WELDJOINT_GENERATE_SPEEDS,
        &WELDJOINT_ORIENT_FRAMES,
        &WELDJOINT_SET_ANGULAR_VELOCITY,
        &WELDJOINT_SET_LINEAR_VELOCITY,
    ],
    properties: &[],
};
static WELDJOINT_SHAPE: Shape = Shape {
    class: &WELDJOINT,
    mro: &[&JOINT],
    layout: Layout::Dict,
};
static WELDJOINT_ATTRS: ClassAttrs = ClassAttrs {
    class: &WELDJOINT,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_ops! {JOINT_INIT,JOINT_STR,JOINT_REPR,JOINT_GENERATE_COORDINATES,JOINT_GENERATE_SPEEDS,JOINT_ORIENT_FRAMES,JOINT_SET_ANGULAR_VELOCITY,JOINT_SET_LINEAR_VELOCITY,JOINT_TO_VECTOR,JOINT_AXIS,JOINT_CHOOSE_ROTATION_AXIS,JOINT_CREATE_ALIGNED_INTERFRAME,JOINT_GENERATE_KDES,JOINT_LOCATE_JOINT_POS,JOINT_LOCATE_JOINT_FRAME,JOINT_FILL_COORDINATE_LIST,PINJOINT_INIT,PINJOINT_STR,PINJOINT_GENERATE_COORDINATES,PINJOINT_GENERATE_SPEEDS,PINJOINT_ORIENT_FRAMES,PINJOINT_SET_ANGULAR_VELOCITY,PINJOINT_SET_LINEAR_VELOCITY,PRISMATICJOINT_INIT,PRISMATICJOINT_STR,PRISMATICJOINT_GENERATE_COORDINATES,PRISMATICJOINT_GENERATE_SPEEDS,PRISMATICJOINT_ORIENT_FRAMES,PRISMATICJOINT_SET_ANGULAR_VELOCITY,PRISMATICJOINT_SET_LINEAR_VELOCITY,CYLINDRICALJOINT_INIT,CYLINDRICALJOINT_STR,CYLINDRICALJOINT_GENERATE_COORDINATES,CYLINDRICALJOINT_GENERATE_SPEEDS,CYLINDRICALJOINT_ORIENT_FRAMES,CYLINDRICALJOINT_SET_ANGULAR_VELOCITY,CYLINDRICALJOINT_SET_LINEAR_VELOCITY,PLANARJOINT_INIT,PLANARJOINT_STR,PLANARJOINT_GENERATE_COORDINATES,PLANARJOINT_GENERATE_SPEEDS,PLANARJOINT_ORIENT_FRAMES,PLANARJOINT_SET_ANGULAR_VELOCITY,PLANARJOINT_SET_LINEAR_VELOCITY,SPHERICALJOINT_INIT,SPHERICALJOINT_STR,SPHERICALJOINT_GENERATE_COORDINATES,SPHERICALJOINT_GENERATE_SPEEDS,SPHERICALJOINT_ORIENT_FRAMES,SPHERICALJOINT_SET_ANGULAR_VELOCITY,SPHERICALJOINT_SET_LINEAR_VELOCITY,WELDJOINT_INIT,WELDJOINT_STR,WELDJOINT_GENERATE_COORDINATES,WELDJOINT_GENERATE_SPEEDS,WELDJOINT_ORIENT_FRAMES,WELDJOINT_SET_ANGULAR_VELOCITY,WELDJOINT_SET_LINEAR_VELOCITY,}
crate::register_classes! {JOINT,PINJOINT,PRISMATICJOINT,CYLINDRICALJOINT,PLANARJOINT,SPHERICALJOINT,WELDJOINT,}
crate::register_shapes! {JOINT_SHAPE,PINJOINT_SHAPE,PRISMATICJOINT_SHAPE,CYLINDRICALJOINT_SHAPE,PLANARJOINT_SHAPE,SPHERICALJOINT_SHAPE,WELDJOINT_SHAPE,}
crate::register_class_attrs! {JOINT_ATTRS,PINJOINT_ATTRS,PRISMATICJOINT_ATTRS,CYLINDRICALJOINT_ATTRS,PLANARJOINT_ATTRS,SPHERICALJOINT_ATTRS,WELDJOINT_ATTRS,}
