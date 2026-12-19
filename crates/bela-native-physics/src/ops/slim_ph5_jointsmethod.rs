//! Shared deprecated joints-method state and equation-method orchestration.
use crate::object::{attr, base, list, slot};
use crate::ops::slim_ph5_joint as joint;
use crate::{Ctx, Result, Value};
use bela_core::Error;
fn native_list(values: Vec<Value>) -> Value {
    Value::Shared(list::new(values).object())
}
fn cls(c: &Ctx<'_>, name: &str) -> Result<Value> {
    let spec = match name {
        "Body" => &crate::ops::slim_ph5_legacy_body::CLASS,
        "Particle" => &crate::ops::slim_ph5_body::PARTICLE,
        "RigidBody" => &crate::ops::slim_ph5_rigid::CLASS,
        _ => unreachable!(),
    };
    base::global_value(
        c,
        "sympy.physics.mechanics",
        name,
        Value::ClassIdentity(spec.identity()),
    )
}
fn initialize(c: &Ctx<'_>, this: &Value, newtonion: &Value, joints: &Value) -> Result<Value> {
    let warning = base::global_value(
        c,
        "sympy.utilities.exceptions",
        "sympy_deprecation_warning",
        Value::Builtin("_ph5_no_runtime_warning"),
    )?;
    if !matches!(warning, Value::Builtin("_ph5_no_runtime_warning")) {
        base::construct(
            c,
            &warning,
            vec![Value::str(
                "\n            The JointsMethod class is deprecated.\n            Its functionality has been replaced by the new System class.\n            ",
            )],
            vec![
                ("deprecated_since_version".into(), Value::str("1.13")),
                (
                    "active_deprecations_target".into(),
                    Value::str("deprecated-mechanics-jointsmethod"),
                ),
            ],
        )?;
    }
    let frame = if joint::instance(c, newtonion, "BodyBase")? {
        attr::get(c, newtonion, "frame")?
    } else {
        newtonion.clone()
    };
    attr::set(c, this, "frame", frame)?;
    attr::set(c, this, "_joints", joints.clone())?;
    for (field, method) in [
        ("_bodies", "_generate_bodylist"),
        ("_loads", "_generate_loadlist"),
        ("_q", "_generate_q"),
        ("_u", "_generate_u"),
        ("_kdes", "_generate_kdes"),
    ] {
        attr::set(c, this, field, attr::call(c, this, method, vec![])?)?;
    }
    attr::set(c, this, "_method", Value::None)?;
    Ok(Value::None)
}
fn generate(c: &Ctx<'_>, this: &Value, kind: &str) -> Result<Value> {
    let out = native_list(vec![]);
    match kind {
        "bodies" => {
            let iterator = c.host.iterator(&attr::get(c, this, "_joints")?)?;
            while let Some(joint) = c.host.next_object(&iterator)? {
                for name in ["child", "parent"] {
                    let body = attr::get(c, &joint, name)?;
                    if !slot::contains(c, &out, &body)? {
                        attr::call(c, &out, "append", vec![body])?;
                    }
                }
            }
            Ok(out)
        }
        "loads" => {
            let iterator = c.host.iterator(&attr::get(c, this, "bodies")?)?;
            while let Some(body) = c.host.next_object(&iterator)? {
                if c.host.instance_of(&body, &cls(c, "Body")?)? {
                    attr::call(c, &out, "extend", vec![attr::get(c, &body, "loads")?])?;
                }
            }
            Ok(out)
        }
        "q" | "u" => {
            let iterator = c.host.iterator(&attr::get(c, this, "_joints")?)?;
            while let Some(joint) = c.host.next_object(&iterator)? {
                let coordinates = attr::get(
                    c,
                    &joint,
                    if kind == "q" { "coordinates" } else { "speeds" },
                )?;
                let items = c.host.iterator(&coordinates)?;
                while let Some(item) = c.host.next_object(&items)? {
                    if slot::contains(c, &out, &item)? {
                        return Err(Error::InvalidArgument(
                            if kind == "q" {
                                "Coordinates of joints should be unique."
                            } else {
                                "Speeds of joints should be unique."
                            }
                            .into(),
                        )
                        .into());
                    }
                    attr::call(c, &out, "append", vec![item])?;
                }
            }
            joint::matrix_value(c, out)
        }
        "kdes" => {
            let matrix = joint::matrix_dimensions(c, 1, 0, vec![])?;
            let mut kd = attr::get(c, &matrix, "T")?;
            let iterator = c.host.iterator(&attr::get(c, this, "_joints")?)?;
            while let Some(joint) = c.host.next_object(&iterator)? {
                kd = attr::call(c, &kd, "col_join", vec![attr::get(c, &joint, "kdes")?])?;
            }
            Ok(kd)
        }
        "convert" => {
            let iterator = c.host.iterator(&attr::get(c, this, "bodies")?)?;
            while let Some(body) = c.host.next_object(&iterator)? {
                if !c.host.instance_of(&body, &cls(c, "Body")?)? {
                    attr::call(c, &out, "append", vec![body])?;
                    continue;
                }
                let converted = if c.host.truthy(&attr::get(c, &body, "is_rigidbody")?)? {
                    let factory = cls(c, "RigidBody")?;
                    base::construct(
                        c,
                        &factory,
                        vec![
                            attr::get(c, &body, "name")?,
                            attr::get(c, &body, "masscenter")?,
                            attr::get(c, &body, "frame")?,
                            attr::get(c, &body, "mass")?,
                            Value::Tuple(vec![
                                attr::get(c, &body, "central_inertia")?,
                                attr::get(c, &body, "masscenter")?,
                            ]),
                        ],
                        vec![],
                    )?
                } else {
                    let factory = cls(c, "Particle")?;
                    base::construct(
                        c,
                        &factory,
                        vec![
                            attr::get(c, &body, "name")?,
                            attr::get(c, &body, "masscenter")?,
                            attr::get(c, &body, "mass")?,
                        ],
                        vec![],
                    )?
                };
                attr::set(
                    c,
                    &converted,
                    "potential_energy",
                    attr::get(c, &body, "potential_energy")?,
                )?;
                attr::call(c, &out, "append", vec![converted])?;
            }
            Ok(out)
        }
        _ => unreachable!(),
    }
}
fn form(c: &Ctx<'_>, this: &Value, method: &Value) -> Result<Value> {
    let bodies = attr::call(c, this, "_convert_bodies", vec![])?;
    let method = if matches!(method, Value::Builtin("KanesMethod")) {
        base::global_value(
            c,
            "sympy.physics.mechanics.kane",
            "KanesMethod",
            Value::Class("sympy.physics.mechanics.kane.KanesMethod".into()),
        )?
    } else {
        method.clone()
    };
    let subclass = base::global_value(
        c,
        "builtins",
        "issubclass",
        Value::Builtin("_ph5_native_issubclass"),
    )?;
    let lagrange = base::global_value(
        c,
        "sympy.physics.mechanics",
        "LagrangesMethod",
        Value::Class("sympy.physics.mechanics.lagrange.LagrangesMethod".into()),
    )?;
    let is_lagrange = if matches!(subclass, Value::Builtin("_ph5_native_issubclass")) {
        c.host.subclass_of(&method, &lagrange)?
    } else {
        c.host.truthy(&base::construct(
            c,
            &subclass,
            vec![method.clone(), lagrange],
            vec![],
        )?)?
    };
    let engine = if is_lagrange {
        let args = native_list(vec![attr::get(c, this, "frame")?]);
        attr::call(c, &args, "extend", vec![bodies.clone()])?;
        let lagrangian = base::global_value(
            c,
            "sympy.physics.mechanics",
            "Lagrangian",
            Value::Builtin("_ph5_native_lagrangian"),
        )?;
        let iterator = c.host.iterator(&args)?;
        let mut args = Vec::new();
        while let Some(value) = c.host.next_object(&iterator)? {
            args.push(value);
        }
        let value = if matches!(lagrangian, Value::Builtin("_ph5_native_lagrangian")) {
            let op = crate::ops::find("Lagrangian").expect("shared Lagrangian");
            op.run(c, &crate::bind::<String>(op, args, vec![])?)?
        } else {
            base::construct(c, &lagrangian, args, vec![])?
        };
        base::construct(
            c,
            &method,
            vec![
                value,
                attr::get(c, this, "q")?,
                attr::get(c, this, "loads")?,
                bodies,
                attr::get(c, this, "frame")?,
            ],
            vec![],
        )?
    } else {
        let mut kwargs = Vec::new();
        for (key, property) in [
            ("q_ind", "q"),
            ("u_ind", "u"),
            ("kd_eqs", "kdes"),
            ("forcelist", "loads"),
        ] {
            kwargs.push((key.into(), attr::get(c, this, property)?));
        }
        kwargs.push(("bodies".into(), bodies));
        base::construct(c, &method, vec![attr::get(c, this, "frame")?], kwargs)?
    };
    attr::set(c, this, "_method", engine)?;
    attr::call(c, &attr::get(c, this, "method")?, "_form_eoms", vec![])
}

use crate::object::class::{ClassAttrs, ClassSpec, Layout, Property, Shape};
use crate::op::{Lit, Op, Ty, opt, pos, varargs};
pub static INIT: Op = Op::method(
    "JointsMethod.__init__",
    "sympy.physics.mechanics.jointsmethod.JointsMethod.__init__",
    "JointsMethod",
    &[
        pos("self", Ty::Any),
        pos("newtonion", Ty::Any),
        varargs("joints", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        initialize(
            c,
            &a.value(0),
            &a.value(1),
            &Value::Tuple(a.varargs.clone()),
        )
    },
)
.source_frame();
pub static INIT_CODEC: Op = Op::function(
    "_slim_ph5_jm_init",
    "sympy_bela._runtime._slim_ph5_jm_init",
    &[
        pos("self", Ty::Any),
        pos("newtonion", Ty::Any),
        pos("joints", Ty::Any),
    ],
    Ty::Any,
    |c, a| initialize(c, &a.value(0), &a.value(1), &a.value(2)),
)
.borrow_objects();
pub static FORM: Op = Op::method(
    "JointsMethod.form_eoms",
    "sympy.physics.mechanics.jointsmethod.JointsMethod.form_eoms",
    "JointsMethod",
    &[
        pos("self", Ty::Any),
        opt(
            "method",
            Ty::Any,
            Lit::Captured("sympy.physics.mechanics.jointsmethod", "KanesMethod"),
        ),
    ],
    Ty::Any,
    |c, a| form(c, &a.value(0), &a.value(1)),
)
.source_frame();
pub static FORM_CODEC: Op = Op::function(
    "_slim_ph5_jm_form",
    "sympy_bela._runtime._slim_ph5_jm_form",
    &[pos("self", Ty::Any), pos("method", Ty::Any)],
    Ty::Any,
    |c, a| form(c, &a.value(0), &a.value(1)),
)
.source_documentation(Some("Method to form system's equation of motions.\n\nParameters\n==========\n\nmethod : Class\n    Class name of method.\n\nReturns\n========\n\nMatrix\n    Vector of equations of motions.\n\nExamples\n========\n\nAs Body and JointsMethod have been deprecated, the following examples\nare for illustrative purposes only. The functionality of Body is fully\ncaptured by :class:`~.RigidBody` and :class:`~.Particle` and the\nfunctionality of JointsMethod is fully captured by :class:`~.System`. To\nignore the deprecation warning we can use the ignore_warnings context\nmanager.\n\n>>> from sympy.utilities.exceptions import ignore_warnings\n\nThis is a simple example for a one degree of freedom translational\nspring-mass-damper.\n\n>>> from sympy import S, symbols\n>>> from sympy.physics.mechanics import LagrangesMethod, dynamicsymbols, Body\n>>> from sympy.physics.mechanics import PrismaticJoint, JointsMethod\n>>> q = dynamicsymbols('q')\n>>> qd = dynamicsymbols('q', 1)\n>>> m, k, b = symbols('m k b')\n>>> with ignore_warnings(DeprecationWarning):\n...     wall = Body('W')\n...     part = Body('P', mass=m)\n>>> part.potential_energy = k * q**2 / S(2)\n>>> J = PrismaticJoint('J', wall, part, coordinates=q, speeds=qd)\n>>> wall.apply_force(b * qd * wall.x, reaction_body=part)\n>>> with ignore_warnings(DeprecationWarning):\n...     method = JointsMethod(wall, J)\n>>> method.form_eoms(LagrangesMethod)\nMatrix([[b*Derivative(q(t), t) + k*q(t) + m*Derivative(q(t), (t, 2))]])\n\nWe can also solve for the states using the 'rhs' method.\n\n>>> method.rhs()\nMatrix([\n[                Derivative(q(t), t)],\n[(-b*Derivative(q(t), t) - k*q(t))/m]])\n\n"))
.borrow_objects();
macro_rules! generator {
    ($id:ident,$name:literal,$kind:literal) => {
        pub static $id: Op = Op::method(
            concat!("JointsMethod.", $name),
            concat!("sympy.physics.mechanics.jointsmethod.JointsMethod.", $name),
            "JointsMethod",
            &[pos("self", Ty::Any)],
            Ty::Any,
            |c, a| generate(c, &a.value(0), $kind),
        )
        .borrow_objects();
    };
}
generator!(BODIES, "_generate_bodylist", "bodies");
generator!(LOADS, "_generate_loadlist", "loads");
generator!(Q, "_generate_q", "q");
generator!(U, "_generate_u", "u");
generator!(KDES, "_generate_kdes", "kdes");
generator!(CONVERT, "_convert_bodies", "convert");
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.mechanics.jointsmethod.JointsMethod",
    name: "JointsMethod",
    module: "sympy.physics.mechanics.jointsmethod",
    methods: &[
        &INIT,
        &FORM,
        &BODIES,
        &LOADS,
        &Q,
        &U,
        &KDES,
        &CONVERT,
        &crate::ops::eom_rhs34::JOINTS,
    ],
    properties: &[
        Property {
            name: "bodies",
            get: |c, v| attr::get(c, v, "_bodies"),
            set: None,
        },
        Property {
            name: "loads",
            get: |c, v| attr::get(c, v, "_loads"),
            set: None,
        },
        Property {
            name: "q",
            get: |c, v| attr::get(c, v, "_q"),
            set: None,
        },
        Property {
            name: "u",
            get: |c, v| attr::get(c, v, "_u"),
            set: None,
        },
        Property {
            name: "kdes",
            get: |c, v| attr::get(c, v, "_kdes"),
            set: None,
        },
        Property {
            name: "method",
            get: |c, v| attr::get(c, v, "_method"),
            set: None,
        },
        Property {
            name: "mass_matrix",
            get: |c, v| attr::get(c, &attr::get(c, v, "method")?, "mass_matrix"),
            set: None,
        },
        Property {
            name: "forcing",
            get: |c, v| attr::get(c, &attr::get(c, v, "method")?, "forcing"),
            set: None,
        },
        Property {
            name: "mass_matrix_full",
            get: |c, v| attr::get(c, &attr::get(c, v, "method")?, "mass_matrix_full"),
            set: None,
        },
        Property {
            name: "forcing_full",
            get: |c, v| attr::get(c, &attr::get(c, v, "method")?, "forcing_full"),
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
crate::register_ops! {INIT,INIT_CODEC,FORM,FORM_CODEC,BODIES,LOADS,Q,U,KDES,CONVERT,}
crate::register_classes! {CLASS,}
crate::register_shapes! {SHAPE,}
crate::register_class_attrs! {ATTRS,}
