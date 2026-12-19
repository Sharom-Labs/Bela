//! Shared scalar beam state and curve queries.
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value, record};
use bela_core::{Error, Expr};
#[allow(unused_imports)]
use bela_physics::prelude::*;
pub fn state(ctx: &Ctx<'_>, v: &Value) -> Result<record::State> {
    ctx.host
        .shared_object(v)?
        .and_then(|o| o.typed::<record::Record>())
        .ok_or_else(|| Error::Type("expected shared record".into()).into())
}
pub fn field(ctx: &Ctx<'_>, v: &Value, name: &str) -> Result<Expr> {
    let value = if let Value::Shared(owner) = v
        && owner.typed::<record::Record>().is_some()
    {
        record::get(&state(ctx, v)?, &format!("_{name}"))?
    } else if crate::object::instance::of(v).is_some() {
        crate::object::attr::get(ctx, v, name)?
    } else {
        ctx.host.get_method(v, name)?
    };
    // A retained mutable handle may outlive its creating C context.
    // Import a mathematical projection; never rewrite the retained field.
    Ok(ctx.core.import(&ctx.sympify_expr(&value)?)?)
}
fn shear(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    ctx.core
        .beam_shear_force(&field(ctx, v, "load")?, &field(ctx, v, "variable")?)
        .map_err(Into::into)
}
pub fn resolved_shear(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if ctx.host.overrides(v, "shear_force") {
        ctx.sympify_expr(&ctx.host.call_method(v, "shear_force", vec![], vec![])?)
    } else {
        shear(ctx, v)
    }
}
pub fn resolved_moment(ctx: &Ctx<'_>, v: &Value) -> Result<Expr> {
    if ctx.host.overrides(v, "bending_moment") {
        ctx.sympify_expr(&ctx.host.call_method(v, "bending_moment", vec![], vec![])?)
    } else {
        Ok(ctx
            .core
            .beam_bending_moment(&resolved_shear(ctx, v)?, &field(ctx, v, "variable")?)?)
    }
}
fn moment(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(0);
    Ok(Value::Expr(ctx.core.beam_bending_moment(
        &resolved_shear(ctx, &v)?,
        &field(ctx, &v, "variable")?,
    )?))
}
macro_rules! method {
    ($id:ident,$name:literal,$kernel:expr) => {
        pub static $id: Op = Op::method(
            concat!("Beam.", $name),
            concat!("sympy.physics.continuum_mechanics.beam.Beam.", $name),
            "Beam",
            &[pos("self", Ty::Any)],
            Ty::Any,
            $kernel,
        );
    };
}
method!(BEAM_SHEAR, "shear_force", |ctx, a| shear(ctx, &a.value(0))
    .map(Value::Expr));
method!(BEAM_MOMENT, "bending_moment", moment);
method!(BEAM_CFLEXURE, "point_cflexure", |ctx, a| {
    let v = a.value(0);
    let points = ctx.core.beam_point_cflexure(
        &resolved_moment(ctx, &v)?,
        &field(ctx, &v, "variable")?,
        &field(ctx, &v, "length")?,
    )?;
    Ok(Value::List(points.into_iter().map(Value::Expr).collect()))
});
method!(BEAM_STRESS, "shear_stress", |ctx, a| {
    let v = a.value(0);
    Ok(Value::Expr(ctx.core.div(
        &resolved_shear(ctx, &v)?,
        &field(ctx, &v, "area")?,
    )?))
});

fn max_curve(ctx: &Ctx<'_>, v: &Value, moment: bool) -> Result<Value> {
    let x = field(ctx, v, "variable")?;
    let curve = if moment {
        resolved_moment(ctx, v)?
    } else {
        resolved_shear(ctx, v)?
    };
    let mut points = Vec::new();
    for p in ctx.core.beam_singularity_points(&curve)? {
        if !points.contains(&p) {
            points.push(p);
        }
    }
    let slope = if points.iter().any(|p| !p.is_zero()) {
        if moment {
            resolved_shear(ctx, v)?
        } else {
            field(ctx, v, "load")?
        }
    } else {
        ctx.core.zero()
    };
    let (at, value) = ctx.core.beam_max_curve(&curve, &slope, &x, &points)?;
    Ok(Value::Tuple(vec![Value::Expr(at), Value::Expr(value)]))
}
method!(BEAM_MAX_SHEAR, "max_shear_force", |ctx, a| max_curve(
    ctx,
    &a.value(0),
    false
));
method!(BEAM_MAX_MOMENT, "max_bmoment", |ctx, a| max_curve(
    ctx,
    &a.value(0),
    true
));
pub static RECORD_NEW: Op = Op::function(
    "_record_new",
    "sympy_bela._runtime.record_new",
    &[pos("kind", Ty::Any), pos("fields", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let kind = ctx.host.to_str(&a.value(0))?;
        let Value::Dict(fields) = a.value(1) else {
            return Err(Error::Type("expected field mapping".into()).into());
        };
        let fields = fields
            .into_iter()
            .map(|(k, v)| ctx.host.to_str(&k).map(|k| (k, v)))
            .collect::<Result<Vec<_>>>()?;
        // A migrated Basic-backed view has one general owner, not another
        // legacy record with a now-removed Python `_from_shared_state` hook.
        if let Some(old) = record::kind(&kind)
            && matches!(old.view, record::View::FromState)
            && let Some(spec) =
                crate::object::class::spec(&format!("{}.{}", old.class.module, old.class.name))
            && matches!(
                crate::object::class::layout(spec),
                crate::object::class::Layout::BasicBacked
            )
        {
            let object = crate::object::class::basic_new(ctx, spec, &spec.identity(), &[])?;
            for (name, value) in fields {
                crate::object::attr::set(ctx, &object, &name, value)?;
            }
            return Ok(object);
        }
        Ok(Value::Shared(record::new(&kind, fields)?.object()))
    },
);
pub static RECORD_SET: Op = Op::function(
    "_record_set",
    "sympy_bela._runtime.record_set",
    &[
        pos("object", Ty::Any),
        pos("name", Ty::Any),
        pos("value", Ty::Any),
    ],
    Ty::Any,
    |ctx, a| {
        let object = a.value(0);
        let name = ctx.host.to_str(&a.value(1))?;
        if crate::object::instance::of(&object).is_some() {
            let value = crate::object::copy::adopt_snapshot(ctx, a.value(2))?;
            crate::object::attr::set(ctx, &object, &name, value)?;
        } else {
            record::set(&state(ctx, &object)?, name, a.value(2))?;
        }
        Ok(Value::None)
    },
);
pub static RECORD_GET: Op = Op::function(
    "_record_get",
    "sympy_bela._runtime.record_get",
    &[pos("object", Ty::Any), pos("name", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let object = a.value(0);
        let name = ctx.host.to_str(&a.value(1))?;
        let owner = ctx
            .host
            .shared_object(&object)?
            .ok_or_else(|| Error::Type("expected shared record".into()))?;
        if owner.typed::<crate::object::instance::Instance>().is_some() {
            if crate::object::instance::of(&object).is_some() {
                crate::object::attr::get(ctx, &object, &name)
            } else {
                ctx.host.borrow_attr(&object, &name)
            }
        } else {
            // Retain live runtime origins for legacy transports too. Resolve
            // the owner only once: extraction may itself invoke runtime code.
            let state = owner
                .typed::<record::Record>()
                .ok_or_else(|| Error::Type("expected shared record".into()))?;
            record::runtime_get(&state, &name)
        }
    },
)
.borrow_objects();

pub static RECORD_COPY: Op = Op::function(
    "_record_copy",
    "sympy_bela._runtime.record_copy",
    &[
        pos("object", Ty::Any),
        crate::op::opt("deep", Ty::Any, crate::op::Lit::Bool(false)),
    ],
    Ty::Any,
    |ctx, a| {
        let object = a.value(0);
        let deep = a.truthy(ctx, 1)?;
        if crate::object::instance::of(&object).is_some() {
            if deep {
                crate::object::copy::deep(ctx, &object)
            } else {
                crate::object::copy::shallow(ctx, &object)
            }
        } else {
            Ok(Value::Shared(
                record::copy(&state(ctx, &object)?, deep)?.object(),
            ))
        }
    },
);
