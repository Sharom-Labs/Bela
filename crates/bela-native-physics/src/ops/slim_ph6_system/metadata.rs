use super::*;
use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, kwonly, opt, pos, varargs, varkw};
pub static INIT: Op = Op::method(
    "System.__init__",
    "sympy.physics.mechanics.system.System.__init__",
    "System",
    &[
        pos("self", Ty::Any),
        opt("frame", Ty::Any, Lit::None),
        opt("fixed_point", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |c, a| initialize(c, &a.value(0), &a.value(1), &a.value(2)),
)
.source_frame();
pub static NEWTONIAN: Op = Op::method(
    "System.from_newtonian",
    "sympy.physics.mechanics.system.System.from_newtonian",
    "System",
    &[pos("cls", Ty::Any), pos("newtonian", Ty::Any)],
    Ty::Any,
    |c, a| newtonian(c, &a.value(0), &a.value(1)),
)
.classmethod()
.borrow_objects();
pub static OBJECTS: Op = Op::method(
    "System._objects_to_list",
    "sympy.physics.mechanics.system.System._objects_to_list",
    "System",
    &[pos("lst", Ty::Any)],
    Ty::Any,
    |c, a| parse::objects(c, &a.value(0)),
)
.staticmethod()
.borrow_objects()
.source_documentation(Some(crate::ops::slim_ph6_docs::SYSTEM_OBJECTS));
pub static CHECK: Op = Op::method(
    "System._check_objects",
    "sympy.physics.mechanics.system.System._check_objects",
    "System",
    &[
        pos("objects", Ty::Any),
        pos("obj_lst", Ty::Any),
        pos("expected_type", Ty::Any),
        pos("obj_name", Ty::Any),
        pos("type_name", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        parse::check(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &c.string(&a.value(3), "name")?,
            &c.string(&a.value(4), "type_name")?,
        )
    },
)
.staticmethod()
.borrow_objects()
.source_documentation(Some(crate::ops::slim_ph6_docs::SYSTEM_CHECK));
pub static COORDINATES: Op = Op::method(
    "System._parse_coordinates",
    "sympy.physics.mechanics.system.System._parse_coordinates",
    "System",
    &[
        pos("self", Ty::Any),
        pos("new_coords", Ty::Any),
        pos("independent", Ty::Any),
        pos("old_coords_ind", Ty::Any),
        pos("old_coords_dep", Ty::Any),
        opt("coord_type", Ty::Any, Lit::Str("coordinates")),
    ],
    Ty::Any,
    |c, a| {
        parse::coordinates(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
            &c.string(&a.value(5), "kind")?,
        )
    },
)
.source_frame()
.source_documentation(Some(crate::ops::slim_ph6_docs::SYSTEM_COORDINATES));
pub static EXPRESSIONS: Op = Op::method(
    "System._parse_expressions",
    "sympy.physics.mechanics.system.System._parse_expressions",
    "System",
    &[
        pos("new_expressions", Ty::Any),
        pos("old_expressions", Ty::Any),
        pos("name", Ty::Any),
        opt("check_negatives", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| {
        parse::expressions(
            c,
            &a.value(0),
            &a.value(1),
            &c.string(&a.value(2), "name")?,
            &a.value(3),
        )
    },
)
.staticmethod()
.borrow_objects()
.source_documentation(Some(crate::ops::slim_ph6_docs::SYSTEM_EXPRESSIONS));
pub static ADD_COORDINATES: Op = Op::method(
    "System.add_coordinates",
    "sympy.physics.mechanics.system.System.add_coordinates",
    "System",
    &[
        pos("self", Ty::Any),
        varargs("coordinates", Ty::Any),
        kwonly("independent", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "coordinates",
            &Value::Tuple(a.varargs.clone()),
            &a.value(1),
        )
    },
)
.source_frame();
pub static ADD_SPEEDS: Op = Op::method(
    "System.add_speeds",
    "sympy.physics.mechanics.system.System.add_speeds",
    "System",
    &[
        pos("self", Ty::Any),
        varargs("speeds", Ty::Any),
        kwonly("independent", Ty::Any, Lit::Bool(true)),
    ],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "speeds",
            &Value::Tuple(a.varargs.clone()),
            &a.value(1),
        )
    },
)
.source_frame();
pub static ADD_AUXILIARY_SPEEDS: Op = Op::method(
    "System.add_auxiliary_speeds",
    "sympy.physics.mechanics.system.System.add_auxiliary_speeds",
    "System",
    &[pos("self", Ty::Any), varargs("speeds", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "auxiliary_speeds",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_KDES: Op = Op::method(
    "System.add_kdes",
    "sympy.physics.mechanics.system.System.add_kdes",
    "System",
    &[pos("self", Ty::Any), varargs("kdes", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "kdes",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_HOLONOMIC_CONSTRAINTS: Op = Op::method(
    "System.add_holonomic_constraints",
    "sympy.physics.mechanics.system.System.add_holonomic_constraints",
    "System",
    &[pos("self", Ty::Any), varargs("constraints", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "holonomic_constraints",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_NONHOLONOMIC_CONSTRAINTS: Op = Op::method(
    "System.add_nonholonomic_constraints",
    "sympy.physics.mechanics.system.System.add_nonholonomic_constraints",
    "System",
    &[pos("self", Ty::Any), varargs("constraints", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "nonholonomic_constraints",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_BODIES: Op = Op::method(
    "System.add_bodies",
    "sympy.physics.mechanics.system.System.add_bodies",
    "System",
    &[pos("self", Ty::Any), varargs("bodies", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "bodies",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_LOADS: Op = Op::method(
    "System.add_loads",
    "sympy.physics.mechanics.system.System.add_loads",
    "System",
    &[pos("self", Ty::Any), varargs("loads", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "loads",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_ACTUATORS: Op = Op::method(
    "System.add_actuators",
    "sympy.physics.mechanics.system.System.add_actuators",
    "System",
    &[pos("self", Ty::Any), varargs("actuators", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "actuators",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static ADD_JOINTS: Op = Op::method(
    "System.add_joints",
    "sympy.physics.mechanics.system.System.add_joints",
    "System",
    &[pos("self", Ty::Any), varargs("joints", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::add(
            c,
            &a.value(0),
            "joints",
            &Value::Tuple(a.varargs.clone()),
            &Value::Bool(true),
        )
    },
)
.source_frame();
pub static GRAVITY: Op = Op::method(
    "System.apply_uniform_gravity",
    "sympy.physics.mechanics.system.System.apply_uniform_gravity",
    "System",
    &[pos("self", Ty::Any), pos("acceleration", Ty::Any)],
    Ty::Any,
    |c, a| {
        reset(c, &a.value(0))?;
        mutate::gravity(c, &a.value(0), &a.value(1))
    },
)
.source_frame();
pub static EOMS: Op = Op::method(
    "System._form_eoms",
    "sympy.physics.mechanics.system.System._form_eoms",
    "System",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |c, a| attr::call(c, &a.value(0), "form_eoms", vec![]),
)
.source_frame();
pub static FORM: Op = Op::method(
    "System.form_eoms",
    "sympy.physics.mechanics.system.System.form_eoms",
    "System",
    &[
        pos("self", Ty::Any),
        opt(
            "eom_method",
            Ty::Any,
            Lit::Captured("sympy.physics.mechanics.system", "KanesMethod"),
        ),
        varkw("kwargs"),
    ],
    Ty::Any,
    |c, a| {
        let kw = new_dict(c)?;
        for (k, v) in &a.varkw {
            slot::set_item(c, &kw, Value::str(k), v.clone())?;
        }
        equations::form(c, &a.value(0), &a.value(1), &kw)
    },
)
.source_frame();
pub static VALIDATE: Op = Op::method(
    "System.validate_system",
    "sympy.physics.mechanics.system.System.validate_system",
    "System",
    &[
        pos("self", Ty::Any),
        opt(
            "eom_method",
            Ty::Any,
            Lit::Captured("sympy.physics.mechanics.system", "KanesMethod"),
        ),
        opt("check_duplicates", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| validate::validate(c, &a.value(0), &a.value(1), &a.value(2)),
)
.source_frame();
pub static RESET_CODEC: Op = Op::function(
    "_slim_ph6_system_reset_call",
    "sympy_bela._sympy_bela._slim_ph6_system_reset_call",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
        pos("arg3", Ty::Any),
    ],
    Ty::Any,
    |c, a| reset_call(c, &a.value(0), &a.value(1), &a.value(2), &a.value(3)),
)
.borrow_objects();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph6_system_init",
    "sympy_bela._sympy_bela._slim_ph6_system_init",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
    ],
    Ty::Any,
    |c, a| initialize(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static NEWTONIAN_CODEC: Op = Op::function(
    "_slim_ph6_system_newtonian",
    "sympy_bela._sympy_bela._slim_ph6_system_newtonian",
    &[pos("arg0", Ty::Any), pos("arg1", Ty::Any)],
    Ty::Any,
    |c, a| newtonian(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static PROPERTY_CODEC: Op = Op::function(
    "_slim_ph6_system_property",
    "sympy_bela._sympy_bela._slim_ph6_system_property",
    &[pos("arg0", Ty::Any), pos("arg1", Ty::Any)],
    Ty::Any,
    |c, a| property(c, &a.value(0), &c.string(&a.value(1), "name")?),
)
.borrow_objects();
pub static OBJECTS_CODEC: Op = Op::function(
    "_slim_ph6_system_objects",
    "sympy_bela._sympy_bela._slim_ph6_system_objects",
    &[pos("arg0", Ty::Any)],
    Ty::Any,
    |c, a| parse::objects(c, &a.value(0)),
)
.borrow_objects();
pub static CHECK_CODEC: Op = Op::function(
    "_slim_ph6_system_check",
    "sympy_bela._sympy_bela._slim_ph6_system_check",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
        pos("arg3", Ty::Any),
        pos("arg4", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        parse::check(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &c.string(&a.value(3), "name")?,
            &c.string(&a.value(4), "type_name")?,
        )
    },
)
.borrow_objects();
pub static COORDINATES_CODEC: Op = Op::function(
    "_slim_ph6_system_coordinates",
    "sympy_bela._sympy_bela._slim_ph6_system_coordinates",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
        pos("arg3", Ty::Any),
        pos("arg4", Ty::Any),
        pos("arg5", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        parse::coordinates(
            c,
            &a.value(0),
            &a.value(1),
            &a.value(2),
            &a.value(3),
            &a.value(4),
            &c.string(&a.value(5), "kind")?,
        )
    },
)
.borrow_objects();
pub static EXPRESSIONS_CODEC: Op = Op::function(
    "_slim_ph6_system_expressions",
    "sympy_bela._sympy_bela._slim_ph6_system_expressions",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
        pos("arg3", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        parse::expressions(
            c,
            &a.value(0),
            &a.value(1),
            &c.string(&a.value(2), "name")?,
            &a.value(3),
        )
    },
)
.borrow_objects();
pub static SET_CODEC: Op = Op::function(
    "_slim_ph6_system_set",
    "sympy_bela._sympy_bela._slim_ph6_system_set",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
    ],
    Ty::Any,
    |c, a| mutate::set(c, &a.value(0), &c.string(&a.value(1), "name")?, &a.value(2)),
)
.borrow_objects();
pub static ADD_CODEC: Op = Op::function(
    "_slim_ph6_system_add",
    "sympy_bela._sympy_bela._slim_ph6_system_add",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
        pos("arg3", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        mutate::add(
            c,
            &a.value(0),
            &c.string(&a.value(1), "name")?,
            &a.value(2),
            &a.value(3),
        )
    },
)
.borrow_objects();
pub static GRAVITY_CODEC: Op = Op::function(
    "_slim_ph6_system_gravity",
    "sympy_bela._sympy_bela._slim_ph6_system_gravity",
    &[pos("arg0", Ty::Any), pos("arg1", Ty::Any)],
    Ty::Any,
    |c, a| mutate::gravity(c, &a.value(0), &a.value(1)),
)
.borrow_objects();
pub static FORM_CODEC: Op = Op::function(
    "_slim_ph6_system_form",
    "sympy_bela._sympy_bela._slim_ph6_system_form",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
    ],
    Ty::Any,
    |c, a| equations::form(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static VALIDATE_CODEC: Op = Op::function(
    "_slim_ph6_system_validate",
    "sympy_bela._sympy_bela._slim_ph6_system_validate",
    &[
        pos("arg0", Ty::Any),
        pos("arg1", Ty::Any),
        pos("arg2", Ty::Any),
    ],
    Ty::Any,
    |c, a| validate::validate(c, &a.value(0), &a.value(1), &a.value(2)),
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
macro_rules! writable {
    ($n:literal,$r:literal) => {
        Property {
            name: $n,
            get: |c, t| attr::get(c, t, $r),
            set: Some(|c, t, v| {
                reset(c, t)?;
                mutate::set(c, t, $n, &v)?;
                Ok(())
            }),
        }
    };
}
macro_rules! view {
    ($n:literal) => {
        Property {
            name: $n,
            get: |c, t| property(c, t, $n),
            set: None,
        }
    };
}
macro_rules! writable_view {
    ($n:literal) => {
        Property {
            name: $n,
            get: |c, t| property(c, t, $n),
            set: Some(|c, t, v| {
                reset(c, t)?;
                mutate::set(c, t, $n, &v)?;
                Ok(())
            }),
        }
    };
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.system.System",
    name: "System",
    module: "sympy.physics.mechanics.system",
    methods: &[
        &INIT,
        &NEWTONIAN,
        &OBJECTS,
        &CHECK,
        &COORDINATES,
        &EXPRESSIONS,
        &ADD_COORDINATES,
        &ADD_SPEEDS,
        &ADD_AUXILIARY_SPEEDS,
        &ADD_KDES,
        &ADD_HOLONOMIC_CONSTRAINTS,
        &ADD_NONHOLONOMIC_CONSTRAINTS,
        &ADD_BODIES,
        &ADD_LOADS,
        &ADD_ACTUATORS,
        &ADD_JOINTS,
        &GRAVITY,
        &EOMS,
        &FORM,
        &VALIDATE,
        &crate::ops::system_rhs44::RHS,
        &crate::ops::system_lookup43::BODY,
        &crate::ops::system_lookup43::JOINT,
    ],
    properties: &[
        field!("fixed_point", "_fixed_point"),
        field!("frame", "_frame"),
        field!("eom_method", "_eom_method"),
        view!("q"),
        view!("u"),
        writable_view!("bodies"),
        writable_view!("joints"),
        writable_view!("loads"),
        writable_view!("actuators"),
        writable_view!("velocity_constraints"),
        writable!("q_ind", "_q_ind"),
        writable!("q_dep", "_q_dep"),
        writable!("u_ind", "_u_ind"),
        writable!("u_dep", "_u_dep"),
        writable!("u_aux", "_u_aux"),
        writable!("kdes", "_kdes"),
        writable!("holonomic_constraints", "_hol_coneqs"),
        writable!("nonholonomic_constraints", "_nonhol_coneqs"),
        Property {
            name: "x",
            get: |c, t| attr::get(c, &attr::get(c, t, "_frame")?, "x"),
            set: None,
        },
        Property {
            name: "y",
            get: |c, t| attr::get(c, &attr::get(c, t, "_frame")?, "y"),
            set: None,
        },
        Property {
            name: "z",
            get: |c, t| attr::get(c, &attr::get(c, t, "_frame")?, "z"),
            set: None,
        },
        Property {
            name: "mass_matrix",
            get: |c, t| attr::get(c, &attr::get(c, t, "eom_method")?, "mass_matrix"),
            set: None,
        },
        Property {
            name: "mass_matrix_full",
            get: |c, t| attr::get(c, &attr::get(c, t, "eom_method")?, "mass_matrix_full"),
            set: None,
        },
        Property {
            name: "forcing",
            get: |c, t| attr::get(c, &attr::get(c, t, "eom_method")?, "forcing"),
            set: None,
        },
        Property {
            name: "forcing_full",
            get: |c, t| attr::get(c, &attr::get(c, t, "eom_method")?, "forcing_full"),
            set: None,
        },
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
crate::register_ops! {INIT,NEWTONIAN,OBJECTS,CHECK,COORDINATES,EXPRESSIONS,ADD_COORDINATES,ADD_SPEEDS,ADD_AUXILIARY_SPEEDS,ADD_KDES,ADD_HOLONOMIC_CONSTRAINTS,ADD_NONHOLONOMIC_CONSTRAINTS,ADD_BODIES,ADD_LOADS,ADD_ACTUATORS,ADD_JOINTS,GRAVITY,EOMS,FORM,VALIDATE,RESET_CODEC,INIT_CODEC,NEWTONIAN_CODEC,PROPERTY_CODEC,OBJECTS_CODEC,CHECK_CODEC,COORDINATES_CODEC,EXPRESSIONS_CODEC,SET_CODEC,ADD_CODEC,GRAVITY_CODEC,FORM_CODEC,VALIDATE_CODEC,}
