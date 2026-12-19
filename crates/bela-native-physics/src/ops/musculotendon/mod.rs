//! `MusculotendonBase` and `MusculotendonDeGroote2016`: a force actuator
//! whose force is a Hill-type musculotendon model's. The formulations are
//! the engine's (`bela_physics::biomechanics::musculotendon`); this
//! module binds them to the instance, its pathway, its activation dynamics
//! and its class's characteristic curves.
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
};
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::ops::activation_first_order::{column, named_symbol, symbolic_column};
use crate::ops::activation_object12::actual_type;
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};
use bela_native_matrix_support as matrix_owner;
use bela_physics::biomechanics::Curve;
use bela_physics::biomechanics::musculotendon::{self as model, Formulation, Parameters};

const MODULE: &str = "sympy.physics.biomechanics.musculotendon";
/// The module's name for the default formulation (`RIGID_TENDON`).
const DEFAULT_FORMULATION: &str = "_DEFAULT_MUSCULOTENDON_FORMULATION";

/// The constants: `(keyword, field, symbol prefix)`, in SymPy's order.
const CONSTANTS: [(&str, &str, &str); 6] = [
    ("tendon_slack_length", "_l_T_slack", "l_T_slack"),
    ("peak_isometric_force", "_F_M_max", "F_M_max"),
    ("optimal_fiber_length", "_l_M_opt", "l_M_opt"),
    ("maximal_fiber_velocity", "_v_M_max", "v_M_max"),
    ("optimal_pennation_angle", "_alpha_opt", "alpha_opt"),
    ("fiber_damping_coefficient", "_beta", "beta"),
];

/// The `MusculotendonFormulation` value of `value` (0 to 4), by `==` as
/// SymPy compares, or `None` for anything else.
fn formulation(c: &Ctx<'_>, value: &Value) -> Result<Option<i64>> {
    if matches!(value, Value::Builtin(DEFAULT_FORMULATION)) {
        return Ok(Some(0));
    }
    for k in 0..5 {
        if c.host.eq(value, &Value::int(k))? {
            return Ok(Some(k));
        }
    }
    Ok(None)
}

/// `MusculotendonFormulation`, or `None` without a runtime module.
fn formulation_class(c: &Ctx<'_>) -> Result<Value> {
    base::global_value(c, MODULE, "MusculotendonFormulation", Value::None)
}

/// `dynamicsymbols(label)`.
fn dynamicsymbol(c: &Ctx<'_>, label: &str) -> Result<Expr> {
    let op = &crate::ops::physics_vector::DYNAMICSYMBOLS;
    let bound = crate::bind(op, vec![Value::str(label)], Vec::<(String, Value)>::new())?;
    c.sympify_expr(&op.run(c, &bound)?)
}

/// The class's `curves` collection, or the native De Groote curves when
/// the instance has none (a natively made instance).
struct ClassCurves<'a, 'c> {
    c: &'a Ctx<'c>,
    collection: Option<Value>,
}

fn field(curve: Curve) -> &'static str {
    match curve {
        Curve::TendonForceLength => "tendon_force_length",
        Curve::TendonForceLengthInverse => "tendon_force_length_inverse",
        Curve::FiberForceLengthPassive => "fiber_force_length_passive",
        Curve::FiberForceLengthPassiveInverse => "fiber_force_length_passive_inverse",
        Curve::FiberForceLengthActive => "fiber_force_length_active",
        Curve::FiberForceVelocity => "fiber_force_velocity",
        Curve::FiberForceVelocityInverse => "fiber_force_velocity_inverse",
    }
}

impl model::Curves for ClassCurves<'_, '_> {
    type Error = bela_native_base::NativeError;
    fn apply(&mut self, curve: Curve, x: &Expr, constants: Option<&[Expr]>) -> Result<Expr> {
        let c = self.c;
        let Some(collection) = &self.collection else {
            return match constants {
                None => crate::ops::biomechanics::with_defaults(c, curve, x.clone()),
                Some(constants) => {
                    let function =
                        crate::ops::n2_curve_functions::known(curve.name()).expect("native curve");
                    let mut args = vec![x.clone()];
                    args.extend_from_slice(constants);
                    Ok(function.apply(c.core, &args)?)
                }
            };
        };
        let class = attr::get(c, collection, field(curve))?;
        let value = match constants {
            None => attr::call(c, &class, "with_defaults", vec![Value::Expr(x.clone())])?,
            Some(constants) => {
                let mut args = vec![Value::Expr(x.clone())];
                args.extend(constants.iter().cloned().map(Value::Expr));
                base::construct(c, &class, args, vec![])?
            }
        };
        c.sympify_expr(&value)
    }
}

/// `Float(text)` for the `with_defaults` keyword defaults.
fn float_default(c: &Ctx<'_>, value: Value) -> Value {
    match value {
        Value::Builtin(name) => match name
            .strip_prefix("Float('")
            .and_then(|rest| rest.strip_suffix("')"))
        {
            Some(text) => Value::Expr(crate::ops::biomechanics::decimal(c, text)),
            None => Value::Builtin(name),
        },
        other => other,
    }
}

fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let (name, pathway, activation) = (a.value(1), a.value(2), a.value(3));
    attr::set(c, &this, "name", name)?;
    base::call_super(
        c,
        &this,
        base::Base::Native(&BASE),
        "__init__",
        vec![Value::Expr(c.core.symbol("F")), pathway],
        vec![],
    )?;
    let activation_base = base::global_value(
        c,
        MODULE,
        "ActivationBase",
        Value::ClassIdentity(crate::ops::activation_object12::CLASS.identity()),
    )?;
    if !c.host.instance_of(&activation, &activation_base)? {
        return Err(Error::Type(format!(
            "Can't set attribute `activation_dynamics` to {} as it must be of type \
             `ActivationBase`, not {}.",
            c.host.to_str(&activation)?,
            c.host.to_str(&actual_type(c, &activation)?)?
        ))
        .into());
    }
    attr::set(c, &this, "_activation_dynamics", activation.clone())?;
    attr::set(
        c,
        &this,
        "_child_objects",
        Value::Tuple(vec![activation.clone()]),
    )?;
    for (index, (_, field, prefix)) in CONSTANTS.iter().enumerate() {
        let value = a.value(index + 5);
        let value = if crate::ops::slim_ph5_body::none(c, &value) {
            named_symbol(c, &this, prefix)?
        } else {
            value
        };
        attr::set(c, &this, field, value)?;
    }
    let with_defaults = a.value(11);
    attr::set(c, &this, "_with_defaults", with_defaults.clone())?;
    let dynamics = a.value(4);
    let label = c.host.format_object(&attr::get(c, &this, "name")?)?;
    let formulation = match formulation(c, &dynamics)? {
        Some(0) => Formulation::RigidTendon,
        Some(1) => Formulation::FiberLengthExplicit {
            fiber_length: dynamicsymbol(c, &format!("l_M_tilde_{label}"))?,
        },
        Some(2) => Formulation::TendonForceExplicit {
            tendon_force: dynamicsymbol(c, &format!("F_T_tilde_{label}"))?,
            time: c.sympify_expr(&crate::ops::physics_vector::time_symbol(c)?)?,
        },
        Some(_) => return Err(Error::NotImplemented(String::new()).into()),
        None => {
            let class = formulation_class(c)?;
            let class = match class {
                Value::None => "<enum 'MusculotendonFormulation'>".to_string(),
                class => c.host.to_str(&class)?,
            };
            return Err(Error::Type(format!(
                "Musculotendon dynamics {} passed to `musculotendon_dynamics` was of type {}, \
                 must be {class}.",
                c.host.repr(&dynamics)?,
                c.host.to_str(&actual_type(c, &dynamics)?)?
            ))
            .into());
        }
    };
    let expr = |field: &str| -> Result<Expr> { c.sympify_expr(&attr::get(c, &this, field)?) };
    let parameters = Parameters {
        name: &label,
        length: c.sympify_expr(&attr::get(c, &attr::get(c, &this, "pathway")?, "length")?)?,
        extension_velocity: c.sympify_expr(&attr::get(
            c,
            &attr::get(c, &this, "pathway")?,
            "extension_velocity",
        )?)?,
        tendon_slack_length: expr("_l_T_slack")?,
        peak_isometric_force: expr("_F_M_max")?,
        optimal_fiber_length: expr("_l_M_opt")?,
        maximal_fiber_velocity: expr("_v_M_max")?,
        optimal_pennation_angle: expr("_alpha_opt")?,
        fiber_damping_coefficient: expr("_beta")?,
        activation: c.sympify_expr(&attr::get(c, &this, "a")?)?,
        with_defaults: c.host.truthy(&with_defaults)?,
    };
    // A natively made instance sees only the abstract `curves` method.
    let collection = match attr::optional(c, &this, "curves")? {
        Some(v) if attr::has(c, &v, field(Curve::TendonForceLength))? => Some(v),
        _ => None,
    };
    let mut curves = ClassCurves { c, collection };
    let result = model::dynamics(c.core, &formulation, &parameters, &mut curves)?;
    for (field, value) in result.fields {
        attr::set(c, &this, field, Value::Expr(value))?;
    }
    attr::set(c, &this, "_state_vars", column(result.state_vars))?;
    attr::set(c, &this, "_input_vars", column(vec![]))?;
    attr::set(c, &this, "_state_eqns", column(result.state_eqns))?;
    attr::set(c, &this, "_curve_constants", column(result.curve_constants))?;
    attr::set(c, &this, "_musculotendon_dynamics", dynamics)?;
    attr::set(
        c,
        &this,
        "_force",
        Value::Expr(c.core.neg_(&result.tendon_force)),
    )?;
    Ok(Value::None)
}

fn defaults(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut keywords = vec![
        ("activation_dynamics".to_string(), a.value(3)),
        ("musculotendon_dynamics".to_string(), a.value(4)),
    ];
    for (index, (keyword, ..)) in CONSTANTS.iter().enumerate() {
        keywords.push((keyword.to_string(), float_default(c, a.value(index + 5))));
    }
    keywords.push(("with_defaults".to_string(), Value::Bool(true)));
    base::construct(c, &a.value(0), vec![a.value(1), a.value(2)], keywords)
}

fn children(c: &Ctx<'_>, this: &Value) -> Result<Vec<Value>> {
    let children = attr::get(c, this, "_child_objects")?;
    match bela_native_base::context::iterable_items::iterable_items(c, &children)? {
        Some(items) => Ok(items),
        None => Err(Error::Type("`_child_objects` must be iterable".into()).into()),
    }
}

/// `Matrix.vstack(own, *(child.<name> for child in children))`.
fn stacked(c: &Ctx<'_>, this: &Value, own: Matrix, name: &str) -> Result<Matrix> {
    let mut data = own.data;
    let mut rows = own.rows;
    let cols = own.cols;
    for child in children(c, this)? {
        let part = matrix_owner::matrix_support::matrix_of(c, &attr::get(c, &child, name)?)?;
        if part.cols != cols && part.rows > 0 && rows > 0 {
            return Err(
                Error::Shape("Matrices must have the same number of columns.".into()).into(),
            );
        }
        rows += part.rows;
        data.extend(part.data);
    }
    Ok(Matrix::new(rows, cols, data))
}
fn own(c: &Ctx<'_>, this: &Value, field: &str) -> Result<Matrix> {
    matrix_owner::matrix_support::matrix_of(c, &attr::get(c, this, field)?)
}
fn dense(matrix: Matrix) -> Value {
    matrix_owner::values::from_arc(Arc::new((matrix, crate::MatrixClass::MutableDense)))
}
fn states(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(dense(stacked(
        c,
        this,
        own(c, this, "_state_vars")?,
        "state_vars",
    )?))
}
fn inputs(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(dense(stacked(
        c,
        this,
        own(c, this, "_input_vars")?,
        "input_vars",
    )?))
}
fn constants(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let values = CONSTANTS
        .iter()
        .map(|(_, field, _)| attr::get(c, this, field))
        .collect::<Result<Vec<_>>>()?;
    let symbolic = symbolic_column(c, &values)?;
    let rows = symbolic.len();
    let mut stacked = stacked(c, this, Matrix::new(rows, 1, symbolic), "constants")?;
    let curve = own(c, this, "_curve_constants")?;
    stacked.rows += curve.rows;
    stacked.data.extend(curve.data);
    Ok(dense(stacked))
}
fn forcing(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(dense(stacked(c, this, own(c, this, "_state_eqns")?, "F")?))
}
/// `diag(eye(len(self._state_vars)), *(child.M for child in children))`.
fn mass(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let mut blocks = vec![Matrix::eye(c.core, own(c, this, "_state_vars")?.rows)];
    for child in children(c, this)? {
        blocks.push(matrix_owner::matrix_support::matrix_of(
            c,
            &attr::get(c, &child, "M")?,
        )?);
    }
    let rows = blocks.iter().map(|b| b.rows).sum();
    let cols = blocks.iter().map(|b| b.cols).sum();
    let mut out = Matrix::zeros(c.core, rows, cols);
    let (mut i, mut j) = (0, 0);
    for block in &blocks {
        out.set_block(c.core, i, j, block);
        i += block.rows;
        j += block.cols;
    }
    Ok(dense(out))
}
fn rhs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let dynamics = attr::get(c, &this, "musculotendon_dynamics")?;
    let rigid = match formulation_class(c)? {
        Value::None => matches!(dynamics, Value::Builtin(DEFAULT_FORMULATION)),
        class => c
            .host
            .same_object(&dynamics, &attr::get(c, &class, "RIGID_TENDON")?),
    };
    let explicit = !rigid && matches!(formulation(c, &dynamics)?, Some(1 | 2));
    if !rigid && !explicit {
        let m = attr::get(c, &this, "M")?;
        let f = attr::get(c, &this, "F")?;
        return attr::call(c, &m, "solve", vec![f]);
    }
    let mut stacked = if rigid {
        Matrix::new(0, 1, vec![])
    } else {
        own(c, &this, "_state_eqns")?
    };
    for child in children(c, &this)? {
        let part =
            matrix_owner::matrix_support::matrix_of(c, &attr::call(c, &child, "rhs", vec![])?)?;
        stacked.rows += part.rows;
        stacked.data.extend(part.data);
    }
    Ok(dense(stacked))
}
fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let get = |name: &str| attr::get(c, &this, name);
    let cls = get("__class__")?;
    let mut parts = vec![
        c.host.repr(&get("name")?)?,
        format!("pathway={}", c.host.repr(&get("pathway")?)?),
        format!(
            "activation_dynamics={}",
            c.host.repr(&get("activation_dynamics")?)?
        ),
        format!(
            "musculotendon_dynamics={}",
            match get("musculotendon_dynamics")? {
                Value::Builtin(DEFAULT_FORMULATION) => "0".to_string(),
                value => c.host.format_object(&value)?,
            }
        ),
    ];
    for (keyword, field, _) in CONSTANTS {
        parts.push(format!("{keyword}={}", c.host.repr(&get(field)?)?));
    }
    Ok(Value::str(&format!(
        "{}({})",
        c.host.format_object(&attr::get(c, &cls, "__name__")?)?,
        parts.join(", ")
    )))
}
fn display(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::str(&c.host.to_str(&attr::get(
        c,
        &a.value(0),
        "force",
    )?)?))
}

pub static INIT: Op = Op::method(
    "MusculotendonBase.__init__",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.__init__",
    "MusculotendonBase",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        pos("pathway", Ty::Any),
        pos("activation_dynamics", Ty::Any),
        kwonly(
            "musculotendon_dynamics",
            Ty::Any,
            Lit::Captured(MODULE, DEFAULT_FORMULATION),
        ),
        kwonly("tendon_slack_length", Ty::Any, Lit::None),
        kwonly("peak_isometric_force", Ty::Any, Lit::None),
        kwonly("optimal_fiber_length", Ty::Any, Lit::None),
        kwonly("maximal_fiber_velocity", Ty::Any, Lit::None),
        kwonly("optimal_pennation_angle", Ty::Any, Lit::None),
        kwonly("fiber_damping_coefficient", Ty::Any, Lit::None),
        kwonly("with_defaults", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
pub static DEFAULTS: Op = Op::method(
    "MusculotendonBase.with_defaults",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.with_defaults",
    "MusculotendonBase",
    &[
        pos("cls", Ty::Any),
        pos("name", Ty::Any),
        pos("pathway", Ty::Any),
        pos("activation_dynamics", Ty::Any),
        kwonly(
            "musculotendon_dynamics",
            Ty::Any,
            Lit::Captured(MODULE, DEFAULT_FORMULATION),
        ),
        kwonly("tendon_slack_length", Ty::Any, Lit::None),
        kwonly("peak_isometric_force", Ty::Any, Lit::None),
        kwonly("optimal_fiber_length", Ty::Any, Lit::None),
        kwonly(
            "maximal_fiber_velocity",
            Ty::Any,
            Lit::Name("Float('10.0')"),
        ),
        kwonly(
            "optimal_pennation_angle",
            Ty::Any,
            Lit::Name("Float('0.0')"),
        ),
        kwonly(
            "fiber_damping_coefficient",
            Ty::Any,
            Lit::Name("Float('0.1')"),
        ),
    ],
    Ty::Any,
    defaults,
)
.classmethod()
.borrow_objects();
pub static CURVES: Op = Op::method(
    "MusculotendonBase.curves",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.curves",
    "MusculotendonBase",
    // SymPy's abstract method names its receiver `cls`.
    &[pos("cls", Ty::Any)],
    Ty::Any,
    crate::ops::activation_object12::pass,
)
.borrow_objects();
pub static RHS: Op = Op::method(
    "MusculotendonBase.rhs",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.rhs",
    "MusculotendonBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    rhs,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "MusculotendonBase.__repr__",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.__repr__",
    "MusculotendonBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub static STR: Op = Op::method(
    "MusculotendonBase.__str__",
    "sympy.physics.biomechanics.musculotendon.MusculotendonBase.__str__",
    "MusculotendonBase",
    &[pos("self", Ty::Any)],
    Ty::Any,
    display,
)
.borrow_objects();

macro_rules! read {
    ($name:literal, $get:expr) => {
        Property {
            name: $name,
            get: $get,
            set: None,
        }
    };
}
macro_rules! field {
    ($name:literal, $field:literal) => {
        read!($name, |c, v| attr::get(c, v, $field))
    };
}
macro_rules! child {
    ($name:literal, $field:literal) => {
        read!($name, |c, v| {
            let activation = attr::get(c, v, "_activation_dynamics")?;
            attr::get(c, &activation, $field)
        })
    };
}
pub static BASE: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics.musculotendon.MusculotendonBase",
    name: "MusculotendonBase",
    module: MODULE,
    properties: &[
        field!("tendon_slack_length", "_l_T_slack"),
        field!("l_T_slack", "_l_T_slack"),
        field!("peak_isometric_force", "_F_M_max"),
        field!("F_M_max", "_F_M_max"),
        field!("optimal_fiber_length", "_l_M_opt"),
        field!("l_M_opt", "_l_M_opt"),
        field!("maximal_fiber_velocity", "_v_M_max"),
        field!("v_M_max", "_v_M_max"),
        field!("optimal_pennation_angle", "_alpha_opt"),
        field!("alpha_opt", "_alpha_opt"),
        field!("fiber_damping_coefficient", "_beta"),
        field!("beta", "_beta"),
        field!("activation_dynamics", "_activation_dynamics"),
        child!("excitation", "_e"),
        child!("e", "_e"),
        child!("activation", "_a"),
        child!("a", "_a"),
        field!("musculotendon_dynamics", "_musculotendon_dynamics"),
        read!("state_vars", states),
        read!("x", states),
        read!("input_vars", inputs),
        read!("r", inputs),
        read!("constants", constants),
        read!("p", constants),
        read!("M", mass),
        read!("F", forcing),
    ],
    methods: &[&INIT, &DEFAULTS, &CURVES, &RHS, &REPR, &STR],
};
pub static DE_GROOTE: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics.musculotendon.MusculotendonDeGroote2016",
    name: "MusculotendonDeGroote2016",
    module: MODULE,
    properties: &[],
    methods: &[],
};
static BASE_SHAPE: Shape = Shape {
    class: &BASE,
    mro: &[
        &crate::ops::slim_ph5_actuator::FORCE,
        &crate::ops::actuator_base9::CLASS,
        &crate::ops::named_mixin9::CLASS,
    ],
    layout: Layout::Dict,
};
static DE_GROOTE_SHAPE: Shape = Shape {
    class: &DE_GROOTE,
    mro: &[
        &BASE,
        &crate::ops::slim_ph5_actuator::FORCE,
        &crate::ops::actuator_base9::CLASS,
        &crate::ops::named_mixin9::CLASS,
    ],
    layout: Layout::Dict,
};
static BASE_ATTRS: ClassAttrs = ClassAttrs {
    class: &BASE,
    attrs: &[("__abstractmethods__", || {
        Value::FrozenSet(vec![Value::str("curves")])
    })],
};
static DE_GROOTE_ATTRS: ClassAttrs = ClassAttrs {
    class: &DE_GROOTE,
    attrs: &[("__abstractmethods__", || Value::FrozenSet(vec![]))],
};
crate::register_ops! {INIT,DEFAULTS,CURVES,RHS,REPR,STR}
crate::register_classes! {BASE,DE_GROOTE}
crate::register_shapes! {BASE_SHAPE,DE_GROOTE_SHAPE}
crate::register_class_attrs! {BASE_ATTRS,DE_GROOTE_ATTRS}
