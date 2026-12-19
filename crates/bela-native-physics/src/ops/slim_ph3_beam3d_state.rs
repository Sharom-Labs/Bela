//! Beam3D initialization and scalar/list argument policy on the A7 owner.
use super::slim_ph3_beam_state::{put, read, set, sympify};
use crate::object::class::{ClassSpec, Layout, Property, Shape};
use crate::object::{base, list};
use crate::op::{Lit, opt, pos};
use crate::{Args, Ctx, Op, Result, Ty, Value};

fn initialize(c: &Ctx<'_>, this: &Value, shear: Value, area: Value) -> Result<()> {
    // Public assignments invoke the live subclass descriptors, in source order.
    crate::object::attr::set(c, this, "shear_modulus", shear)?;
    crate::object::attr::set(c, this, "area", area)?;
    for name in ["_load_vector", "_moment_load_vector"] {
        put(c, this, name, Value::List(vec![Value::int(0); 3]))?;
    }
    put(c, this, "_torsion_moment", Value::Dict(vec![]))?;
    for name in ["_load_Singularity", "_slope", "_deflection"] {
        put(c, this, name, Value::List(vec![Value::int(0); 3]))?;
    }
    put(c, this, "_angular_deflection", Value::int(0))
}

fn second_moment(c: &Ctx<'_>, this: &Value, value: Value) -> Result<()> {
    let is_list = matches!(value, Value::List(_))
        || list::of(&value).is_some()
        || super::slim_ph1_protocol::isa(c, &value, "builtins", "list")?;
    let value = if is_list {
        Value::List(
            super::beam_state7::list(c, &value)?
                .into_iter()
                .map(|item| sympify(c, item))
                .collect::<Result<_>>()?,
        )
    } else {
        sympify(c, value)?
    };
    put(c, this, "_second_moment", value)
}

static INIT: Op = Op::function(
    "_slim_ph3_beam3d_init",
    "sympy_bela._runtime._slim_ph3_beam3d_init",
    &[
        pos("self", Ty::Any),
        pos("shear_modulus", Ty::Any),
        pos("area", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        initialize(c, &a.value(0), a.value(1), a.value(2))?;
        Ok(Value::None)
    },
)
.borrow_objects();
static SET_MOMENT: Op = Op::function(
    "_slim_ph3_beam3d_set_second_moment",
    "sympy_bela._runtime._slim_ph3_beam3d_set_second_moment",
    &[pos("self", Ty::Any), pos("second_moment", Ty::Any)],
    Ty::Any,
    |c, a| {
        second_moment(c, &a.value(0), a.value(1))?;
        Ok(Value::None)
    },
)
.borrow_objects();

fn construct(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let variable = a.value(6);
    let variable = if matches!(&variable, Value::Builtin("x")) {
        Value::Expr(c.core.symbol("x"))
    } else {
        variable
    };
    // Preserve the source's positional super().__init__ quirk: variable is area.
    base::call_on_class(
        c,
        base::Base::Native(&super::slim_ph3_beam_state::CLASS),
        "__init__",
        vec![a.value(0), a.value(1), a.value(2), a.value(4), variable],
        vec![],
    )?;
    initialize(c, &a.value(0), a.value(3), a.value(5))?;
    Ok(Value::None)
}
static CONSTRUCT: Op = Op::method(
    "Beam3D.__init__",
    "sympy.physics.continuum_mechanics.beam.Beam3D.__init__",
    "Beam3D",
    &[
        pos("self", Ty::Any),
        pos("length", Ty::Any),
        pos("elastic_modulus", Ty::Any),
        pos("shear_modulus", Ty::Any),
        pos("second_moment", Ty::Any),
        pos("area", Ty::Any),
        opt("variable", Ty::Any, Lit::Name("x")),
    ],
    Ty::Any,
    construct,
)
.borrow_objects();
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.continuum_mechanics.beam.Beam3D",
    name: "Beam3D",
    module: "sympy.physics.continuum_mechanics.beam",
    properties: &[
        Property {
            name: "shear_modulus",
            get: |c, this| read(c, this, "_shear_modulus"),
            set: Some(|c, this, v| set(c, this, "shear_modulus", v)),
        },
        Property {
            name: "second_moment",
            get: |c, this| read(c, this, "_second_moment"),
            set: Some(second_moment),
        },
        Property {
            name: "load_vector",
            get: |c, this| read(c, this, "_load_vector"),
            set: None,
        },
        Property {
            name: "moment_load_vector",
            get: |c, this| read(c, this, "_moment_load_vector"),
            set: None,
        },
    ],
    methods: &[
        &super::slim_ph3_beam_plot_policy::SHEAR3,
        &super::slim_ph3_beam_plot_policy::MOMENT3,
        &super::slim_ph3_beam_plot_policy::SLOPE3,
        &super::slim_ph3_beam_plot_policy::DEFLECTION3,
        &super::slim_ph3_beam_plot_policy::STRESS3,
        &super::slim_ph3_beam_plot_policy::SHEAR_LINE3,
        &super::slim_ph3_beam_plot_policy::MOMENT_LINE3,
        &super::slim_ph3_beam_plot_policy::SLOPE_LINE3,
        &super::slim_ph3_beam_plot_policy::DEFLECTION_LINE3,
        &super::slim_ph3_beam_plot_policy::STRESS_LINE3,
        &super::slim_ph3_beam_plot_policy::LOADING3_METHOD,
        &CONSTRUCT,
    ],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[&super::slim_ph3_beam_state::CLASS],
    layout: Layout::Dict,
};
crate::register_ops! { INIT, SET_MOMENT }
crate::register_classes! { CLASS }
crate::register_shapes! { SHAPE }
