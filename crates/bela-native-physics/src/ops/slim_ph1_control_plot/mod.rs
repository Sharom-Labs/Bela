//! Control plotting math in the engine, with explicit sampler/numeric slots.
use super::slim_ph1_protocol::*;
use crate::object::{attr, base, slot};
use crate::op::pos;
use crate::{Args, Ctx, Op, Result, Ty, Value};
use bela_core::Error;
#[allow(unused_imports)]
use bela_native_polys::ValueExt as _;
#[allow(unused_imports)]
use bela_native_polys::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[allow(unused_imports)]
use bela_physics::prelude::*;
macro_rules! operation{($id:ident,$name:literal,[$($arg:literal),*],$f:ident)=>{pub static $id:Op=Op::function(concat!("_slim_ph1_control_",$name),concat!("sympy_bela._runtime._slim_ph1_control_",$name),&[$(pos($arg,Ty::Any)),*],Ty::Any,$f).borrow_objects();};}
operation!(CHECK, "plot_check", ["system"], check);
operation!(ROOTS, "plot_roots", ["poly"], roots);
operation!(POLES, "plot_poles", ["system"], poles);
operation!(
    RESPONSE,
    "response_data",
    [
        "system",
        "kind",
        "slope",
        "prec",
        "lower_limit",
        "upper_limit",
        "kwargs"
    ],
    response
);
operation!(
    BODE,
    "bode_data",
    [
        "system",
        "phase",
        "initial_exp",
        "final_exp",
        "freq_unit",
        "phase_unit",
        "phase_unwrap",
        "kwargs"
    ],
    bode
);
crate::register_ops! {CHECK,ROOTS,POLES,RESPONSE,BODE}
fn check(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    c.core.control_plot_check(&c.convert(&a.value(0))?)?;
    Ok(Value::None)
}
fn numeric(c: &Ctx<'_>, value: Value, real: bool) -> Result<Value> {
    let name = if real { "float" } else { "complex" };
    let constructor = global(c, "builtins", name)?;
    if !c.host.exports_containers() && matches!(&constructor,Value::Class(n) if n.as_ref()==name) {
        if real {
            return Ok(Value::Float(c.host.float(&value)?));
        }
        // The C value algebra already owns complex numerical expressions;
        // only runtime callers need an interpreter's builtin complex object.
        return Ok(Value::Expr(
            c.core
                .evalf(
                    &expr(c, &value)?,
                    15,
                    &bela_core::build::evalf::EvalfOptions::default(),
                )
                .map_err(crate::ops::basic::evalf::evalf_error)?,
        ));
    }
    base::construct(c, &constructor, vec![value], vec![])
}
fn roots(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let poly = a.value(0);
    let domain = attr::get(c, &poly, "domain")?;
    let qq = base::global_value(
        c,
        "sympy.polys.domains",
        "QQ",
        Value::Domain(bela_polys::domain::Dom::QQ),
    )?;
    let exact = c.host.eq(&domain, &qq)?
        || c.host.eq(
            &domain,
            &base::global_value(
                c,
                "sympy.polys.domains",
                "ZZ",
                Value::Domain(bela_polys::domain::Dom::ZZ),
            )?,
        )?;
    let roots = attr::call(c, &poly, if exact { "all_roots" } else { "nroots" }, vec![])?;
    let mut out = vec![];
    let it = c.host.iterator(&roots)?;
    while let Some(root) = c.host.next_object(&it)? {
        let real = c.truthy(&attr::get(c, &root, "is_real")?)?;
        out.push(numeric(c, root, real)?);
    }
    Ok(Value::List(out))
}
fn poles(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let system = c.convert(&a.value(0))?;
    let core = c.core;
    let (zeros, poles) = detached(c, move || core.control_pole_zero(&system))?;
    let values = |roots: Vec<(bela_core::Expr, bool)>| -> Result<Value> {
        Ok(Value::List(
            roots
                .into_iter()
                .map(|(r, real)| numeric(c, Value::Expr(r), real))
                .collect::<Result<Vec<_>>>()?,
        ))
    };
    Ok(Value::Tuple(vec![values(zeros)?, values(poles)?]))
}
fn points(c: &Ctx<'_>, expr: Value, range: Value, kwargs: &Value) -> Result<Value> {
    let args = vec![expr, range];
    let kw = keywords(c, kwargs)?;
    let sampler = base::construct(
        c,
        &global(c, "sympy.plotting.series", "LineOver1DRangeSeries")?,
        args,
        kw,
    )?;
    attr::call(c, &sampler, "get_points", vec![])
}
fn index(c: &Ctx<'_>, v: &Value) -> Result<i64> {
    c.host
        .index_integer(v)?
        .to_i64()
        .ok_or_else(|| Error::Overflow("Python int too large to convert to C long".into()).into())
}
fn response(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    use bela_physics::control::Response;
    let kind = match text(c, &a.value(1))?.as_str() {
        "step" => Response::Step,
        "ramp" => Response::Ramp,
        _ => Response::Impulse,
    };
    let prec = index(c, &a.value(3))?;
    let slope = expr(c, &a.value(2))?;
    let lower = expr(c, &a.value(4))?;
    let system = c.convert(&a.value(0))?;
    let x = c.core.dummy(Some("x"), &[], None)?;
    let core = c.core;
    let variable = x.clone();
    let y = detached(c, move || {
        core.control_response_expr(&system, kind, &slope, &lower, prec, &variable)
    })?;
    points(
        c,
        Value::Expr(y),
        Value::Tuple(vec![Value::Expr(x), a.value(4), a.value(5)]),
        &a.value(6),
    )
}
fn power(c: &Ctx<'_>, n: &Value) -> Result<Value> {
    if let Some(value) = c.host.binary_operator("**", &Value::int(10), n)? {
        return Ok(value);
    }
    Ok(Value::Expr(c.core.pow(&c.core.int(10), &expr(c, n)?)?))
}
fn bode(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let phase = c.truthy(&a.value(1))?;
    let freq = c.string_value(&a.value(4)).unwrap_or_default();
    let unit = c.string_value(&a.value(5)).unwrap_or_default();
    let system = c.convert(&a.value(0))?;
    let w = c
        .core
        .dummy(Some("w"), &[(bela_core::assume::Fact::Real, true)], None)?;
    let value = c.core.control_bode_expr(&system, phase, &freq, &unit, &w)?;
    let range = Value::Tuple(vec![
        Value::Expr(w),
        power(c, &a.value(2))?,
        power(c, &a.value(3))?,
    ]);
    let kwargs = a.value(7);
    if c.host.mapping_contains(&kwargs, &Value::str("xscale"))? {
        return Err(Error::Type(
            "LineOver1DRangeSeries() got multiple values for keyword argument 'xscale'".into(),
        )
        .into());
    }
    let mut kw = keywords(c, &kwargs)?;
    kw.push(("xscale".into(), Value::str("log")));
    let sampler = base::construct(
        c,
        &global(c, "sympy.plotting.series", "LineOver1DRangeSeries")?,
        vec![Value::Expr(value), range],
        kw,
    )?;
    let xy = attr::call(c, &sampler, "get_points", vec![])?;
    let x = slot::get_item(c, &xy, &Value::int(0))?;
    let y = slot::get_item(c, &xy, &Value::int(1))?;
    if phase && c.truthy(&a.value(6))? {
        let old = list(c, &y)?
            .iter()
            .map(|v| c.host.float(v))
            .collect::<Result<Vec<_>>>()?;
        let mut new = old.clone();
        bela_physics::control::control_unwrap_phase(&mut new, unit == "deg");
        for (k, (a, b)) in old.iter().zip(new).enumerate() {
            if a.to_bits() != b.to_bits() {
                slot::set_item(c, &y, Value::int_u64(k as u64), Value::Float(b))?;
            }
        }
    }
    Ok(Value::Tuple(vec![x, y]))
}
fn keywords(c: &Ctx<'_>, kwargs: &Value) -> Result<Vec<(String, Value)>> {
    let Some(crate::Items::Mapping(items)) = c.host.items(kwargs)? else {
        return Err(Error::Type("expected a dictionary".into()).into());
    };
    items
        .into_iter()
        .map(|(k, v)| Ok((text(c, &k)?, v)))
        .collect()
}
fn detached<T: Send, F: FnOnce() -> T + Send>(c: &Ctx<'_>, f: F) -> T {
    let mut f = Some(f);
    let mut result = None;
    c.host
        .detach(&mut || result = Some(f.take().expect("single detached call")()));
    result.expect("detached result")
}
