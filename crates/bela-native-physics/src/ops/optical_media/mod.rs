//! Optical formulas over scalar indices or owned medium field metadata.
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value, runtime_object::RuntimeObject};
use std::sync::Arc;
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_native_matrix_support as matrix_owner;
#[allow(unused_imports)]
use bela_native_matrix_support::MatrixHost as _;
use bela_physics::optics::PyScalar;
#[allow(unused_imports)]
use bela_physics::prelude::*;

pub fn index(ctx: &Ctx<'_>, value: &Value) -> Result<Expr> {
    let Some(medium) = ctx.host.optical_medium_metadata(value)? else {
        return ctx.sympify_expr(value);
    };
    let field = |name: &str| {
        medium
            .fields
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    };
    if let Some(value) = field("refractive_index") {
        return ctx.sympify_expr(value);
    }
    let c = ctx.sympify_expr(&medium.attribute("c")?)?;
    if let Some(value) = field("speed") {
        return Ok(ctx.core.div(&c, &ctx.sympify_expr(value)?)?);
    }
    let pp = medium.class.ends_with("MediumPP") && field("n").is_none();
    let names: &[&str] = if pp {
        &["permittivity", "permeability"]
    } else {
        &["n"]
    };
    let args = names
        .iter()
        .map(|n| ctx.sympify_expr(&medium.attribute(n)?))
        .collect::<Result<Vec<_>>>()?;
    Ok(ctx
        .core
        .optics_medium_property("refractive_index", pp, &args, &c)?
        .expect("native medium property"))
}
fn scalar(ctx: &Ctx<'_>, value: &Value) -> Result<PyScalar> {
    let primitive = ctx.host.primitive_value(value)?;
    let v = primitive.as_ref().unwrap_or(value);
    Ok(match v {
        Value::Int(n) if n.to_i64().is_some() => PyScalar::Int(n.to_i64().unwrap()),
        Value::Bool(b) => PyScalar::Int(i64::from(*b)),
        Value::Float(f) => PyScalar::Float(*f),
        _ => PyScalar::Expr(ctx.sympify_expr(value)?),
    })
}
fn formula(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let offset = usize::from(a.op.name == "fresnel_coefficients");
    let n1 = index(ctx, &a.value(offset))?;
    let n2 = index(ctx, &a.value(offset + 1))?;
    Ok(match a.op.name {
        "brewster_angle" => Value::Expr(ctx.core.optics_brewster_angle(&n1, &n2)?),
        "critical_angle" => Value::Expr(ctx.core.optics_critical_angle(&n1, &n2)?),
        "fresnel_coefficients" => Value::List(
            ctx.core
                .optics_fresnel_coefficients(&ctx.sympify_expr(&a.value(0))?, &n1, &n2)?
                .into_iter()
                .map(Value::Expr)
                .collect(),
        ),
        "lens_makers_formula" => Value::Expr(ctx.core.optics_lens_makers_formula(
            &n1,
            &n2,
            &scalar(ctx, &a.value(2))?,
            &scalar(ctx, &a.value(3))?,
            &ctx.sympify_expr(&a.value(4))?,
        )?),
        _ => unreachable!(),
    })
}

pub static MEDIUM_NEW: Op = Op::function(
    "_optical_medium_new",
    "sympy_bela._runtime._optical_medium_new",
    &[
        pos("kind", Ty::Str),
        pos("name", Ty::Any),
        pos("properties", Ty::Any),
        opt("c", Ty::Any, Lit::None),
    ],
    Ty::Any,
    |ctx, a| {
        let kind = ctx.string(&a.value(0), "kind")?;
        let properties = crate::context::readers::list(ctx, &a.value(2))?;
        let names: &[&str] = match kind.as_str() {
            "MediumN" => &["n"],
            "MediumPP" => &["permittivity", "permeability"],
            _ => return Err(Error::Type("unknown optical medium class".into()).into()),
        };
        if properties.len() != names.len() {
            return Err(Error::Type("invalid optical medium fields".into()).into());
        }
        let c = if matches!(a.value(3), Value::None) {
            // Canonical SI speed-of-light data contains real Quantity nodes,
            // not bare symbols or a dimensionless numerical approximation.
            let quantity = |name: &str, abbr: &str| {
                ctx.core.unit_quantity(
                    false,
                    &ctx.core.symbol(name),
                    &ctx.core.symbol(abbr),
                    [None; 4],
                    false,
                )
            };
            Value::Expr(
                ctx.core.mul([
                    ctx.core.integer(299792458),
                    quantity("meter", "m")?,
                    ctx.core
                        .pow(&quantity("second", "s")?, &ctx.core.integer(-1))?,
                ])?,
            )
        } else {
            a.value(3)
        };
        let mut fields = vec![("name".into(), a.value(1)), ("c".into(), c)];
        fields.extend(
            names
                .iter()
                .zip(properties)
                .map(|(n, v)| (n.to_string(), v)),
        );
        Ok(Value::RuntimeObject(Arc::new(RuntimeObject {
            class: format!("sympy.physics.optics.medium.{kind}"),
            fields,
            text: None,
            original: None,
        })))
    },
);
pub static BREWSTER_ANGLE: Op = Op::function(
    "brewster_angle",
    "sympy.physics.optics.utils.brewster_angle",
    &[pos("medium1", Ty::Any), pos("medium2", Ty::Any)],
    Ty::Any,
    formula,
)
.borrow_objects();
pub static CRITICAL_ANGLE: Op = Op::function(
    "critical_angle",
    "sympy.physics.optics.utils.critical_angle",
    &[pos("medium1", Ty::Any), pos("medium2", Ty::Any)],
    Ty::Any,
    formula,
)
.borrow_objects();
pub static FRESNEL_COEFFICIENTS: Op = Op::function(
    "fresnel_coefficients",
    "sympy.physics.optics.utils.fresnel_coefficients",
    &[
        pos("angle_of_incidence", Ty::Any),
        pos("medium1", Ty::Any),
        pos("medium2", Ty::Any),
    ],
    Ty::Any,
    formula,
)
.borrow_objects();
pub static LENS_MAKERS_FORMULA: Op = Op::function(
    "lens_makers_formula",
    "sympy.physics.optics.utils.lens_makers_formula",
    &[
        pos("n_lens", Ty::Any),
        pos("n_surr", Ty::Any),
        pos("r1", Ty::Any),
        pos("r2", Ty::Any),
        opt("d", Ty::Any, Lit::Int(0)),
    ],
    Ty::Any,
    formula,
)
.borrow_objects();

pub fn incident(
    ctx: &Ctx<'_>,
    value: &Value,
    angle: bool,
) -> Result<bela_physics::optics::Incident> {
    use bela_physics::optics::Incident;
    use bela_physics::optics::is_number;
    let primitive = ctx.host.primitive_value(value)?;
    let v = primitive.as_ref().unwrap_or(value);
    if matches!(v, Value::None) {
        return Ok(Incident::None);
    }
    if angle {
        match ctx.host.float(value) {
            Ok(f) => {
                let number = matches!(v, Value::Bool(_) | Value::Int(_) | Value::Float(_))
                    || ctx.host.basic_expr(value)?.is_some_and(|e| is_number(&e));
                return Ok(Incident::Angle(f, number));
            }
            Err(e) if ctx.host.is_type_error(&e) => (),
            Err(e) => return Err(e),
        }
    }
    if let Some(m) = matrix_owner::get(&(v)) {
        return Ok(Incident::Vector(m.0.clone()));
    }
    if let Value::Shared(o) = v
        && let Some(m) = bela_native_matrix_support::storage::matrix(o)?
    {
        return Ok(Incident::Vector(m));
    }
    if let Some((rows, cols, values)) = ctx.host.matrix_cells(value)? {
        let data = values
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Incident::Vector(bela_core::matrix_data::Matrix::new(
            rows, cols, data,
        )));
    }
    if matches!(v, Value::List(_) | Value::Tuple(_))
        || ctx
            .host
            .instance_of(value, &Value::Class("builtins.list".into()))?
        || ctx
            .host
            .instance_of(value, &Value::Class("builtins.tuple".into()))?
    {
        let data = crate::context::readers::list(ctx, v)?
            .iter()
            .map(|v| ctx.sympify_expr(v))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Incident::Vector(bela_core::matrix_data::Matrix::new(
            data.len(),
            1,
            data,
        )));
    }
    match ctx.host.basic_expr(value)? {
        Some(e) if bela_matrices::expressions::is_explicit(&e) => {
            Ok(Incident::Vector(bela_core::matrix_node::to_matrix(&e)?))
        }
        Some(e)
            if matches!(
                e.node(),
                bela_core::Node::Compound(bela_core::Compound::Tuple, _)
            ) =>
        {
            let data = e.args().to_vec();
            Ok(Incident::Vector(bela_core::matrix_data::Matrix::new(
                data.len(),
                1,
                data,
            )))
        }
        Some(e) => Ok(Incident::Expr(e)),
        None => Ok(Incident::Other),
    }
}
fn snell(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let incoming = incident(ctx, &a.value(0), true)?;
    let n1 = index(ctx, &a.value(1))?;
    let n2 = index(ctx, &a.value(2))?;
    let normal = incident(ctx, &a.value(3), false)?;
    let plane = incident(ctx, &a.value(4), false)?;
    use bela_physics::optics::Refracted;
    Ok(
        match ctx
            .core
            .optics_refraction_angle(&incoming, &n1, &n2, &normal, &plane)?
        {
            Refracted::Expr(e) => Value::Expr(e),
            Refracted::Matrix(m) => matrix_owner::values::from_arc(Arc::new((
                m,
                matrix_owner::MatrixClass::MutableDense,
            ))),
        },
    )
}
pub static REFRACTION_ANGLE: Op = Op::function(
    "refraction_angle",
    "sympy.physics.optics.utils.refraction_angle",
    &[
        pos("incident", Ty::Any),
        pos("medium1", Ty::Any),
        pos("medium2", Ty::Any),
        opt("normal", Ty::Any, Lit::None),
        opt("plane", Ty::Any, Lit::None),
    ],
    Ty::Any,
    snell,
)
.borrow_objects();
