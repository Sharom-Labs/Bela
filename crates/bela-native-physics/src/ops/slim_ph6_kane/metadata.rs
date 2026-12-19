use super::*;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varkw};
pub static INIT: Op = Op::method(
    "KanesMethod.__init__",
    "sympy.physics.mechanics.kane.KanesMethod.__init__",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        pos("frame", Ty::Any),
        pos("q_ind", Ty::Any),
        pos("u_ind", Ty::Any),
        opt("kd_eqs", Ty::Any, Lit::None),
        opt("q_dependent", Ty::Any, Lit::None),
        opt("configuration_constraints", Ty::Any, Lit::None),
        opt("u_dependent", Ty::Any, Lit::None),
        opt("velocity_constraints", Ty::Any, Lit::None),
        opt("acceleration_constraints", Ty::Any, Lit::None),
        opt("u_auxiliary", Ty::Any, Lit::None),
        opt("bodies", Ty::Any, Lit::None),
        opt("forcelist", Ty::Any, Lit::None),
        opt("explicit_kinematics", Ty::Any, Lit::Bool(true)),
        opt("kd_eqs_solver", Ty::Any, Lit::Str("LU")),
        opt("constraint_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    |c, a| {
        initialize::initialize(
            c,
            &a.value(0),
            &Value::Tuple((1..16).map(|i| a.value(i)).collect()),
        )
    },
)
.source_frame();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph6_kane_init",
    "sympy_bela._sympy_bela._slim_ph6_kane_init",
    &[pos("self", Ty::Any), pos("values", Ty::Any)],
    Ty::Any,
    |c, a| initialize::initialize(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static PROPERTY: Op = Op::function(
    "_slim_ph6_kane_property",
    "sympy_bela._sympy_bela._slim_ph6_kane_property",
    &[pos("self", Ty::Any), pos("kind", Ty::Str)],
    Ty::Any,
    |c, a| properties::property(c, &a.value(0), &c.string(&a.value(1), "kind")?),
)
.borrow_objects();
pub static VECTORS: Op = Op::method(
    "KanesMethod._initialize_vectors",
    "sympy.physics.mechanics.kane.KanesMethod._initialize_vectors",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        pos("q_ind", Ty::Any),
        pos("q_dep", Ty::Any),
        pos("u_ind", Ty::Any),
        pos("u_dep", Ty::Any),
        pos("u_aux", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        initialize::vectors(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
            &a.value(5),
        )
    },
)
.source_documentation(Some(crate::ops::slim_ph6_docs::KANE_VECTORS))
.borrow_objects();
pub static KINDIFF: Op = Op::method(
    "KanesMethod._initialize_kindiffeq_matrices",
    "sympy.physics.mechanics.kane.KanesMethod._initialize_kindiffeq_matrices",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        pos("kdeqs", Ty::Any),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    |c, a| initialize::kindiff(c, &a.value(0), &a.value(1), &a.value(2)),
)
.source_documentation(Some(crate::ops::slim_ph6_docs::KANE_KINDIFF))
.borrow_objects();
pub static CONSTRAINTS: Op = Op::method(
    "KanesMethod._initialize_constraint_matrices",
    "sympy.physics.mechanics.kane.KanesMethod._initialize_constraint_matrices",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        pos("config", Ty::Any),
        pos("vel", Ty::Any),
        pos("acc", Ty::Any),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    |c, a| {
        initialize::constraints(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
        )
    },
)
.source_documentation(Some(crate::ops::slim_ph6_docs::KANE_CONSTRAINTS))
.borrow_objects();
pub static FR: Op = Op::method(
    "KanesMethod._form_fr",
    "sympy.physics.mechanics.kane.KanesMethod._form_fr",
    "KanesMethod",
    &[pos("self", Ty::Any), pos("fl", Ty::Any)],
    Ty::Any,
    |c, a| forces::fr(c, &a.value(0), &a.value(1)),
)
.source_documentation(Some(crate::ops::slim_ph6_docs::KANE_FR))
.borrow_objects();
pub static FRSTAR: Op = Op::method(
    "KanesMethod._form_frstar",
    "sympy.physics.mechanics.kane.KanesMethod._form_frstar",
    "KanesMethod",
    &[pos("self", Ty::Any), pos("bl", Ty::Any)],
    Ty::Any,
    |c, a| forces::frstar(c, &a.value(0), &a.value(1)),
)
.source_documentation(Some(crate::ops::slim_ph6_docs::KANE_FRSTAR))
.borrow_objects();
pub static EQUATIONS: Op = Op::method(
    "KanesMethod.kanes_equations",
    "sympy.physics.mechanics.kane.KanesMethod.kanes_equations",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        opt("bodies", Ty::Any, Lit::None),
        opt("loads", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| equations::equations(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static EOMS: Op = Op::method(
    "KanesMethod._form_eoms",
    "sympy.physics.mechanics.kane.KanesMethod._form_eoms",
    "KanesMethod",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| equations::eoms(c, &a.value(0)),
)
.borrow_objects();
pub static TO_LINEARIZER: Op = Op::method(
    "KanesMethod.to_linearizer",
    "sympy.physics.mechanics.kane.KanesMethod.to_linearizer",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        opt("linear_solver", Ty::Any, Lit::Str("LU")),
    ],
    Ty::Any,
    |c, a| linearize::to_linearizer(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static LINEARIZE: Op = Op::method(
    "KanesMethod.linearize",
    "sympy.physics.mechanics.kane.KanesMethod.linearize",
    "KanesMethod",
    &[
        pos("self", Ty::Any),
        kwonly("new_method", Ty::Any, Lit::None),
        kwonly("linear_solver", Ty::Any, Lit::Str("LU")),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| equations::linearize(c, &a.value(0), &a.value(2), a.varkw.clone()),
)
.borrow_objects();
macro_rules! field {
    ($n:literal,$r:literal) => {
        Property {
            name: $n,
            get: |c, t| attr::get(c, t, $r),
            set: None,
        }
    };
}
macro_rules! matrix_property {
    ($n:literal) => {
        Property {
            name: $n,
            get: |c, t| properties::property(c, t, $n),
            set: None,
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.kane.KanesMethod",
    name: "KanesMethod",
    module: "sympy.physics.mechanics.kane",
    methods: &[
        &INIT,
        &VECTORS,
        &KINDIFF,
        &CONSTRAINTS,
        &FR,
        &FRSTAR,
        &EQUATIONS,
        &EOMS,
        &TO_LINEARIZER,
        &LINEARIZE,
        &crate::ops::kane_rhs57::RHS,
        &crate::ops::kane_kindict29::KINDIFFDICT,
    ],
    properties: &[
        field!("q", "_q"),
        field!("u", "_u"),
        field!("bodylist", "_bodylist"),
        field!("forcelist", "_forcelist"),
        field!("bodies", "_bodylist"),
        field!("loads", "_forcelist"),
        matrix_property!("auxiliary_eqs"),
        matrix_property!("mass_matrix_kin"),
        matrix_property!("forcing_kin"),
        matrix_property!("mass_matrix"),
        matrix_property!("forcing"),
        matrix_property!("mass_matrix_full"),
        matrix_property!("forcing_full"),
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&crate::ops::mechanics_abc9::METHODS],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
crate::register_class_attrs! {ATTRS,}
crate::register_ops! {INIT,VECTORS,KINDIFF,CONSTRAINTS,FR,FRSTAR,EQUATIONS,EOMS,TO_LINEARIZER,LINEARIZE,INIT_CODEC,PROPERTY,}
