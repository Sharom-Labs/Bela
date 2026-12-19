//! Polynomial application: source method dispatch and detached carrier fallback.
use crate::object::{attr, base, generator, instance, iter};
use crate::op::{Ty, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

pub static CALL: Op = Op::method(
    "PolyElement.__call__",
    "sympy.polys.rings.PolyElement.__call__",
    "PolyElement",
    &[pos("self", Ty::Any), varargs("values", Ty::Any)],
    Ty::Any,
    apply,
)
.borrow_objects();

fn apply(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let shared = match &this {
        Value::Shared(owner) => Some(owner.clone()),
        _ => c.host.shared_object(&this)?,
    };
    if !shared.is_some_and(|owner| instance::of(&Value::Shared(owner)).is_some()) {
        return detached(c, &this, &a.varargs);
    }
    let values = Value::Tuple(a.varargs.clone());
    let length = || {
        let function = base::global_value(c, "sympy.polys.rings", "len", Value::Builtin("len"))?;
        if matches!(function, Value::Builtin("len")) {
            Ok(Value::int(a.varargs.len() as i64))
        } else {
            base::construct(c, &function, vec![values.clone()], vec![])
        }
    };
    let count = length()?;
    let valid = if !c
        .host
        .truthy(&c.host.rich_compare("<", &Value::int(0), &count)?)?
    {
        false
    } else {
        let ngens = attr::get(c, &attr::get(c, &this, "ring")?, "ngens")?;
        c.host.truthy(&c.host.rich_compare("<=", &count, &ngens)?)?
    };
    if !valid {
        let ngens = attr::get(c, &attr::get(c, &this, "ring")?, "ngens")?;
        let count = length()?;
        return Err(bela_core::Error::InvalidArgument(format!(
            "expected at least 1 and at most {} values, got {}",
            c.host.to_str(&ngens)?,
            c.host.to_str(&count)?,
        ))
        .into());
    }
    // Capture the bound method before evaluating the list(zip(...)) argument.
    let evaluate = attr::get(c, &this, "evaluate")?;
    let list = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
    let zip = base::global_value(c, "sympy.polys.rings", "zip", Value::Builtin("zip"))?;
    let gens = attr::get(c, &attr::get(c, &this, "ring")?, "gens")?;
    let zipped = if matches!(zip, Value::Builtin("zip")) {
        let left = iter::of(c, &gens)?;
        let right = iter::of(c, &values)?;
        generator::generator(vec![left, right], |c, locals| {
            let Some(left) = c.host.next_object(&locals[0])? else {
                return Ok(None);
            };
            let Some(right) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            Ok(Some(Value::Tuple(vec![left, right])))
        })
    } else {
        base::construct(c, &zip, vec![gens, values], vec![])?
    };
    let pairs = if matches!(list, Value::Builtin("list")) {
        Value::List(iter::items(c, &zipped)?)
    } else {
        base::construct(c, &list, vec![zipped], vec![])?
    };
    base::construct(c, &evaluate, vec![pairs], vec![])
}

fn detached(c: &Ctx<'_>, this: &Value, values: &[Value]) -> Result<Value> {
    let Some((Dom::Poly(ring), coefficient)) = crate::elements::element_of(c, this)? else {
        return Err(bela_core::Error::Type("expected a polynomial".into()).into());
    };
    let n = ring.ngens();
    if values.is_empty() || values.len() > n {
        return Err(bela_core::Error::InvalidArgument(format!(
            "expected at least 1 and at most {n} values, got {}",
            values.len(),
        ))
        .into());
    }
    let Coef::Poly(poly) = coefficient else {
        return Err(bela_core::Error::NotImplemented(
            "this polynomial operation requires machine-word exponents".into(),
        )
        .into());
    };
    let mut poly = (*poly).clone();
    for value in values {
        let coefficient = crate::elements::convert(c, value, &poly.ring.dom)?;
        if poly.ring.ngens() == 1 {
            return Ok(Value::element(
                &poly.ring.dom,
                poly.evaluate_univariate(&coefficient),
            ));
        }
        poly = poly.evaluate_in(0, &coefficient);
    }
    Ok(Value::element(
        &Dom::Poly(poly.ring.clone()),
        Coef::Poly(std::sync::Arc::new(poly)),
    ))
}

crate::register_ops! { CALL }
