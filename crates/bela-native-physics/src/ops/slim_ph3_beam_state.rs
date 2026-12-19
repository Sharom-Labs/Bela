//! Beam initialization and scalar writes over general A7 instances.
//! Legacy record inputs retain their existing transport compatibility.
//! Hosted receivers retain the same live descriptor/callback boundary as before;
//! standalone records use that same setter policy without a Python dictionary.
use crate::object::{attr, base, slot};
use crate::op::pos;
use crate::{Args, Ctx, NativeError, Op, Result, Ty, Value, record};
use bela_core::Error;
use bela_physics::continuum::beam::state::{self, Initial, Initialization};

fn is_record(value: &Value) -> bool {
    matches!(value, Value::Shared(object) if object.typed::<record::Record>().is_some())
}

fn geometry(c: &Ctx<'_>, value: &Value) -> Result<bool> {
    super::slim_ph1_protocol::isa(c, value, "sympy.geometry.entity", "GeometryEntity")
}

pub(super) fn sympify(c: &Ctx<'_>, value: Value) -> Result<Value> {
    base::call_global(c, "sympy", "sympify", vec![value], vec![], |c, args| {
        c.sympify(&args[0])
    })
}

pub(super) fn put(c: &Ctx<'_>, this: &Value, name: &str, value: Value) -> Result<()> {
    if is_record(this) {
        record::set(&record::state_of(this)?, name.into(), value)
    } else {
        let value = if instance::of(this).is_some() {
            crate::object::copy::adopt_snapshot(c, value)?
        } else {
            value
        };
        attr::set(c, this, name, value)
    }
}

pub(super) fn set(c: &Ctx<'_>, this: &Value, name: &str, value: Value) -> Result<()> {
    match name {
        "variable" => {
            if !super::slim_ph1_protocol::isa(c, &value, "sympy", "Symbol")? {
                return Err(Error::Type("The variable should be a Symbol object.".into()).into());
            }
            put(c, this, "_variable", value)
        }
        "second_moment" => {
            // This assignment precedes validation in the source: preserve it
            // when a bad geometry value raises, including in C.
            put(c, this, "_cross_section", Value::None)?;
            if geometry(c, &value)? {
                return Err(Error::InvalidArgument(
                    "To update cross-section geometry use `cross_section` attribute".into(),
                )
                .into());
            }
            put(c, this, "_second_moment", sympify(c, value)?)
        }
        "cross_section" => {
            if c.truthy(&value)? {
                let moments = attr::call(c, &value, "second_moment_of_area", vec![])?;
                let moment = slot::get_item(c, &moments, &Value::int(0))?;
                put(c, this, "_second_moment", moment)?;
            }
            put(c, this, "_cross_section", value)
        }
        _ => put(c, this, &format!("_{name}"), sympify(c, value)?),
    }
}

struct View<'a, 'ctx> {
    c: &'a Ctx<'ctx>,
    this: Value,
}
impl Initialization<Value> for View<'_, '_> {
    type Error = NativeError;

    fn set(&mut self, name: &str, value: Value) -> Result<()> {
        if is_record(&self.this) {
            if name.starts_with('_') {
                put(self.c, &self.this, name, value)
            } else if name == "ild_variable" {
                put(self.c, &self.this, "_ild_variable", value)
            } else {
                set(self.c, &self.this, name, value)
            }
        } else {
            // Private fields adopt transport literals into general mutable
            // containers. Public assignments still dispatch descriptors.
            if name.starts_with('_') {
                put(self.c, &self.this, name, value)
            } else {
                attr::set(self.c, &self.this, name, value)
            }
        }
    }
    fn geometry_entity(&mut self, value: &Value) -> Result<bool> {
        geometry(self.c, value)
    }
    fn none(&mut self) -> Value {
        Value::None
    }
    fn zero(&mut self) -> Value {
        Value::int(0)
    }
    fn false_value(&mut self) -> Value {
        Value::Bool(false)
    }
    fn list(&mut self) -> Value {
        Value::List(vec![])
    }
    fn dict(&mut self) -> Value {
        Value::Dict(vec![])
    }
    fn boundary_conditions(&mut self) -> Value {
        Value::Dict(
            state::BOUNDARY_KINDS
                .iter()
                .map(|name| (Value::str(name), Value::List(vec![])))
                .collect(),
        )
    }
}

fn initialize(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let input = Initial {
        length: args.value(1),
        elastic_modulus: args.value(2),
        second_moment: args.value(3),
        area: args.value(4),
        variable: args.value(5),
        base_char: args.value(6),
        ild_variable: args.value(7),
    };
    state::initialize(
        &mut View {
            c,
            this: args.value(0),
        },
        input,
    )?;
    Ok(Value::None)
}

fn setter(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let name = c
        .string_value(&args.value(1))
        .ok_or_else(|| Error::Type("expected str".into()))?;
    set(c, &args.value(0), &name, args.value(2))?;
    Ok(Value::None)
}

pub static INIT: Op = Op::function(
    "_slim_ph3_beam_init",
    "sympy_bela._runtime._slim_ph3_beam_init",
    &[
        pos("self", Ty::Any),
        pos("length", Ty::Any),
        pos("elastic_modulus", Ty::Any),
        pos("second_moment", Ty::Any),
        pos("area", Ty::Any),
        pos("variable", Ty::Any),
        pos("base_char", Ty::Any),
        pos("ild_variable", Ty::Any),
    ],
    Ty::Any,
    initialize,
)
.borrow_objects();
pub static SET: Op = Op::function(
    "_slim_ph3_beam_set",
    "sympy_bela._runtime._slim_ph3_beam_set",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    setter,
)
.borrow_objects();
crate::register_ops! { INIT, SET }
// The general instance owns native fields or pins its Hosted view; never mirror
// a Python instance dictionary in a legacy Beam record.
use crate::object::{class::ClassSpec, class::Property, instance};
use crate::op::{Lit, opt};

pub(super) fn read(c: &Ctx<'_>, this: &Value, name: &str) -> Result<Value> {
    if is_record(this) {
        record::get(&record::state_of(this)?, name)
    } else if instance::of(this).is_some() {
        attr::get(c, this, name)
    } else {
        c.host.borrow_attr(this, name)
    }
}

macro_rules! scalar_property {
    ($name:literal) => {
        Property {
            name: $name,
            get: |c, this| read(c, this, concat!("_", $name)),
            set: Some(|c, this, value| set(c, this, $name, value)),
        }
    };
}
macro_rules! readonly_property {
    ($name:literal, $field:literal) => {
        Property {
            name: $name,
            get: |c, this| read(c, this, $field),
            set: None,
        }
    };
}
macro_rules! boundary_property {
    ($name:literal, $kind:literal) => {
        Property {
            name: $name,
            get: |c, this| {
                slot::get_item(
                    c,
                    &read(c, this, "_boundary_conditions")?,
                    &Value::str($kind),
                )
            },
            set: Some(|c, this, value| {
                let mapping = read(c, this, "_boundary_conditions")?;
                slot::set_item(
                    c,
                    &mapping,
                    Value::str($kind),
                    crate::object::copy::adopt_snapshot(c, value)?,
                )
            }),
        }
    };
}

fn construct(c: &Ctx<'_>, args: &Args) -> Result<Value> {
    let default = |index: usize, symbol: &'static str| {
        let value = args.value(index);
        if matches!(&value, Value::Builtin(name) if *name == symbol) {
            Value::Expr(c.core.symbol(symbol))
        } else {
            value
        }
    };
    let input = Initial {
        length: args.value(1),
        elastic_modulus: args.value(2),
        second_moment: args.value(3),
        area: default(4, "A"),
        variable: default(5, "x"),
        base_char: args.value(6),
        ild_variable: default(7, "a"),
    };
    state::initialize(
        &mut View {
            c,
            this: args.value(0),
        },
        input,
    )?;
    Ok(Value::None)
}

// ClassSpec-only initializer: the Python constructor remains its source wrapper
// with the original captured defaults and signature. Native construction uses
// the same domain initializer without importing or calling a Python class.
static CONSTRUCT: Op = Op::method(
    "Beam.__init__",
    "sympy.physics.continuum_mechanics.beam.Beam.__init__",
    "Beam",
    &[
        pos("self", Ty::Any),
        pos("length", Ty::Any),
        pos("elastic_modulus", Ty::Any),
        pos("second_moment", Ty::Any),
        opt("area", Ty::Any, Lit::Name("A")),
        opt("variable", Ty::Any, Lit::Name("x")),
        opt("base_char", Ty::Any, Lit::Str("C")),
        opt("ild_variable", Ty::Any, Lit::Name("a")),
    ],
    Ty::Any,
    construct,
)
.borrow_objects();

pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.continuum_mechanics.beam.Beam",
    name: "Beam",
    module: "sympy.physics.continuum_mechanics.beam",
    properties: &[
        scalar_property!("length"),
        scalar_property!("area"),
        scalar_property!("variable"),
        scalar_property!("elastic_modulus"),
        scalar_property!("second_moment"),
        scalar_property!("cross_section"),
        readonly_property!("reaction_loads", "_reaction_loads"),
        readonly_property!("rotation_jumps", "_rotation_jumps"),
        readonly_property!("deflection_jumps", "_deflection_jumps"),
        readonly_property!("ild_shear", "_ild_shear"),
        readonly_property!("ild_reactions", "_ild_reactions"),
        readonly_property!("ild_rotation_jumps", "_ild_rotations_jumps"),
        readonly_property!("ild_deflection_jumps", "_ild_deflection_jumps"),
        readonly_property!("ild_moment", "_ild_moment"),
        readonly_property!("boundary_conditions", "_boundary_conditions"),
        readonly_property!("load", "_load"),
        readonly_property!("applied_loads", "_applied_loads"),
        boundary_property!("bc_shear_force", "shear_force"),
        boundary_property!("bc_bending_moment", "bending_moment"),
        boundary_property!("bc_slope", "slope"),
        boundary_property!("bc_deflection", "deflection"),
    ],
    methods: &[
        &super::slim_ph3_beam_plot_policy::SHEAR,
        &super::slim_ph3_beam_plot_policy::MOMENT,
        &super::slim_ph3_beam_plot_policy::SLOPE,
        &super::slim_ph3_beam_plot_policy::DEFLECTION,
        &super::slim_ph3_beam_plot_policy::STRESS,
        &super::slim_ph3_beam_plot_policy::LOADING_METHOD,
        &super::slim_ph3_beam_plot_policy::ILD_SHEAR,
        &super::slim_ph3_beam_plot_policy::ILD_MOMENT,
        &super::slim_ph3_beam_plot_policy::ILD_REACTIONS,
        &CONSTRUCT,
        &super::slim_ph3_beam_policy::STRING_METHOD,
        &super::slim_ph3_beam_policy::JOIN_METHOD,
        &super::beam::BEAM_SHEAR,
        &super::beam::BEAM_MOMENT,
        &super::beam::BEAM_CFLEXURE,
        &super::beam::BEAM_STRESS,
        &super::beam::BEAM_MAX_SHEAR,
        &super::beam::BEAM_MAX_MOMENT,
        &super::beam_state7::SLOPE,
        &super::beam_state7::DEFLECTION,
        &super::beam_state7::MAX_DEFLECTION,
        &super::beam_state7::APPLY_LOAD,
        &super::beam_state7::REMOVE_LOAD,
        &super::beam_state7::SUPPORT,
        &super::beam_state7::GET_I,
        &super::beam_state7::ROTATION_HINGE,
        &super::beam_state7::SLIDING_HINGE,
        &super::beam_state7::SOLVE_REACTIONS,
        &super::beam_state7::ILD_EQUATIONS,
        &super::beam_state7::ILD_REACTIONS,
        &super::beam_state7::ILD_SHEAR,
        &super::beam_state7::ILD_MOMENT,
    ],
};
crate::register_classes! { CLASS }
