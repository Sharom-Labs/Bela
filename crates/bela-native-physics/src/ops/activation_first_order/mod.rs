//! `FirstOrderActivationDeGroote2016` on ActivationBase's object graph.
//! The rate equation is the engine's
//! (`bela_physics::biomechanics::activation`).
use crate::object::{
    attr, base,
    class::{ClassAttrs, ClassSpec, Layout, Property, Shape},
};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::ops::activation_object12::{actual_type, not_equal};
use crate::{Args, Ctx, Result, Value};
use std::sync::Arc;
use bela_core::matrix_data::Matrix;
use bela_core::{Error, Expr};
use bela_native_matrix_support as matrix_owner;
use bela_physics::biomechanics::activation::{FIRST_ORDER_DEFAULTS, first_order_rate};

const MODULE: &str = "sympy.physics.biomechanics.activation";

/// A `MutableDenseMatrix` column of `items`.
pub fn column(items: Vec<Expr>) -> Value {
    let rows = items.len();
    matrix_owner::values::from_arc(Arc::new((
        Matrix::new(rows, 1, items),
        crate::MatrixClass::MutableDense,
    )))
}
fn expr(c: &Ctx<'_>, this: &Value, field: &str) -> Result<Expr> {
    c.sympify_expr(&attr::get(c, this, field)?)
}
/// `Symbol(f'{prefix}_{self.name}')`.
pub fn named_symbol(c: &Ctx<'_>, this: &Value, prefix: &str) -> Result<Value> {
    let name = attr::get(c, this, "name")?;
    Ok(Value::Expr(c.core.symbol(&format!(
        "{prefix}_{}",
        c.host.format_object(&name)?
    ))))
}
/// The constants that are not numbers, as a column (`zeros(0, 1)` when
/// none is left).
pub fn symbolic_column(c: &Ctx<'_>, values: &[Value]) -> Result<Vec<Expr>> {
    let mut out = vec![];
    for value in values {
        let e = c.sympify_expr(value)?;
        if !bela_core::assume::is_number(&e) {
            out.push(e);
        }
    }
    Ok(out)
}

/// One immutable constant: `(property, field, symbol prefix)`.
struct Constant(&'static str, &'static str, &'static str);
const CONSTANTS: [Constant; 3] = [
    Constant("activation_time_constant", "_tau_a", "tau_a"),
    Constant("deactivation_time_constant", "_tau_d", "tau_d"),
    Constant("smoothing_rate", "_b", "b"),
];
fn set_constant(c: &Ctx<'_>, this: &Value, value: Value, index: usize) -> Result<()> {
    let Constant(property, field, prefix) = &CONSTANTS[index];
    if attr::has(c, this, field)? {
        let old = attr::get(c, this, field)?;
        // The smoothing rate's message shows both values' repr.
        let old = if index == 2 {
            c.host.repr(&old)?
        } else {
            c.host.to_str(&old)?
        };
        return Err(Error::Attribute(format!(
            "Can't set attribute `{property}` to {} as it is immutable and already has value {old}.",
            c.host.repr(&value)?
        ))
        .into());
    }
    let value = if crate::ops::slim_ph5_body::none(c, &value) {
        named_symbol(c, this, prefix)?
    } else {
        value
    };
    attr::set(c, this, field, value)
}
fn constants(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    let values = ["_tau_a", "_tau_d", "_b"]
        .iter()
        .map(|field| attr::get(c, this, field))
        .collect::<Result<Vec<_>>>()?;
    Ok(column(symbolic_column(c, &values)?))
}
/// `_da_eqn`, cached on the instance as SymPy's `cached_property` is.
fn rate(c: &Ctx<'_>, this: &Value) -> Result<Expr> {
    if let Some(cached) = attr::optional(c, this, "_da_eqn")? {
        return c.sympify_expr(&cached);
    }
    let e = first_order_rate(
        c.core,
        &expr(c, this, "_e")?,
        &expr(c, this, "_a")?,
        &expr(c, this, "_tau_a")?,
        &expr(c, this, "_tau_d")?,
        &expr(c, this, "_b")?,
    );
    attr::set(c, this, "_da_eqn", Value::Expr(e.clone()))?;
    Ok(e)
}
fn init(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    base::call_super(
        c,
        &this,
        base::Base::Native(&CLASS),
        "__init__",
        vec![a.value(1)],
        vec![],
    )?;
    for (index, Constant(property, ..)) in CONSTANTS.iter().enumerate() {
        attr::set(c, &this, property, a.value(index + 2))?;
    }
    Ok(Value::None)
}
fn defaults(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut args = vec![a.value(1)];
    args.extend(
        FIRST_ORDER_DEFAULTS
            .iter()
            .map(|text| Value::Expr(crate::ops::biomechanics::decimal(c, text))),
    );
    base::construct(c, &a.value(0), args, vec![])
}
fn rhs(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(column(vec![rate(c, &a.value(0))?]))
}
const COMPARED: [&str; 4] = ["name", "tau_a", "tau_d", "b"];
fn equal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let (left, right) = (a.value(0), a.value(1));
    if c.host.truthy(&not_equal(
        c,
        &actual_type(c, &left)?,
        &actual_type(c, &right)?,
    )?)? {
        return Ok(Value::Bool(false));
    }
    let mut pairs = vec![];
    for name in COMPARED {
        pairs.push((attr::get(c, &left, name)?, attr::get(c, &right, name)?));
    }
    for (x, y) in pairs {
        if !c.host.same_object(&x, &y) && !c.host.eq(&x, &y)? {
            return Ok(Value::Bool(false));
        }
    }
    Ok(Value::Bool(true))
}
fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let cls = attr::get(c, &this, "__class__")?;
    let mut parts = vec![c.host.repr(&attr::get(c, &this, "name")?)?];
    for (keyword, alias) in [
        ("activation_time_constant", "tau_a"),
        ("deactivation_time_constant", "tau_d"),
        ("smoothing_rate", "b"),
    ] {
        parts.push(format!(
            "{keyword}={}",
            c.host.repr(&attr::get(c, &this, alias)?)?
        ));
    }
    Ok(Value::str(&format!(
        "{}({})",
        c.host.format_object(&attr::get(c, &cls, "__name__")?)?,
        parts.join(", ")
    )))
}

pub static INIT: Op = Op::method(
    "FirstOrderActivationDeGroote2016.__init__",
    "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016.__init__",
    "FirstOrderActivationDeGroote2016",
    &[
        pos("self", Ty::Any),
        pos("name", Ty::Any),
        opt("activation_time_constant", Ty::Any, Lit::None),
        opt("deactivation_time_constant", Ty::Any, Lit::None),
        opt("smoothing_rate", Ty::Any, Lit::None),
    ],
    Ty::Any,
    init,
)
.borrow_objects();
pub static DEFAULTS: Op = Op::method(
    "FirstOrderActivationDeGroote2016.with_defaults",
    "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016.with_defaults",
    "FirstOrderActivationDeGroote2016",
    &[pos("cls", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    defaults,
)
.classmethod()
.borrow_objects();
pub static RHS: Op = Op::method(
    "FirstOrderActivationDeGroote2016.rhs",
    "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016.rhs",
    "FirstOrderActivationDeGroote2016",
    &[pos("self", Ty::Any)],
    Ty::Any,
    rhs,
)
.borrow_objects();
pub static EQ: Op = Op::method(
    "FirstOrderActivationDeGroote2016.__eq__",
    "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016.__eq__",
    "FirstOrderActivationDeGroote2016",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    equal,
)
.borrow_objects();
pub static REPR: Op = Op::method(
    "FirstOrderActivationDeGroote2016.__repr__",
    "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016.__repr__",
    "FirstOrderActivationDeGroote2016",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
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
macro_rules! constant {
    ($name:literal, $field:literal, $index:literal) => {
        Property {
            name: $name,
            get: |c, v| attr::get(c, v, $field),
            set: Some(|c, v, x| set_constant(c, v, x, $index)),
        }
    };
}
fn states(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(column(vec![expr(c, this, "_a")?]))
}
fn inputs(c: &Ctx<'_>, this: &Value) -> Result<Value> {
    Ok(column(vec![expr(c, this, "_e")?]))
}
pub static CLASS: ClassSpec = ClassSpec {
    key: "sympy.physics.biomechanics.activation.FirstOrderActivationDeGroote2016",
    name: "FirstOrderActivationDeGroote2016",
    module: MODULE,
    properties: &[
        constant!("activation_time_constant", "_tau_a", 0),
        read!("tau_a", |c, v| attr::get(c, v, "_tau_a")),
        constant!("deactivation_time_constant", "_tau_d", 1),
        read!("tau_d", |c, v| attr::get(c, v, "_tau_d")),
        constant!("smoothing_rate", "_b", 2),
        read!("b", |c, v| attr::get(c, v, "_b")),
        read!("order", |_, _| Ok(Value::int(1))),
        read!("state_vars", states),
        read!("x", states),
        read!("input_vars", inputs),
        read!("r", inputs),
        read!("constants", constants),
        read!("p", constants),
        read!("M", |c, _| Ok(column(vec![c.core.int(1)]))),
        read!("F", |c, v| Ok(column(vec![rate(c, v)?]))),
    ],
    methods: &[&INIT, &DEFAULTS, &RHS, &EQ, &REPR],
};
static SHAPE: Shape = Shape {
    class: &CLASS,
    mro: &[
        &crate::ops::activation_object12::CLASS,
        &crate::ops::named_mixin9::CLASS,
    ],
    layout: Layout::Dict,
};
static ATTRS: ClassAttrs = ClassAttrs {
    class: &CLASS,
    attrs: &[
        ("__hash__", || Value::None),
        ("__abstractmethods__", || Value::FrozenSet(vec![])),
    ],
};
crate::register_ops! {INIT,DEFAULTS,RHS,EQ,REPR}
crate::register_classes! {CLASS}
crate::register_shapes! {SHAPE}
crate::register_class_attrs! {ATTRS}
