//! Presentation and reconstruction policy; runtime hooks supply only metadata,
//! actual method overrides and string conversion.
use super::operators::invoke;
use crate::op::{Ty, pos};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use crate::{Op, Value};

pub static REPR: Op = Op::method(
    "DMP.__repr__",
    "sympy.polys.polyclasses.DMP.__repr__",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        let class = ctx.host.get_attr(&f, "__class__")?;
        let name = ctx.host.get_attr(&class, "__name__")?;
        let rep = invoke(ctx, &f, &super::TO_LIST, vec![], vec![])?;
        let domain = ctx.host.get_attr(&f, "dom")?;
        let mut name = ctx.host.to_str(&name)?;
        if name == "DMP_Python" && flint_univariate(ctx, &f, &domain)? {
            name = "DUP_Flint".into();
        }
        Ok(Value::Str(
            format!(
                "{}({}, {})",
                name,
                ctx.host.to_str(&rep)?,
                ctx.host.to_str(&domain)?
            )
            .into(),
        ))
    },
)
.borrow_objects();

/// Whether SymPy (1.14, FLINT ground types) would hold `f` as a `DUP_Flint`:
/// a univariate polynomial over `ZZ`, `QQ` or a prime field.
fn flint_univariate(ctx: &crate::Ctx<'_>, f: &Value, domain: &Value) -> crate::Result<bool> {
    use bela_polys::domain::Dom;
    if !ctx.host.flint_ground_types() {
        return Ok(false);
    }
    let lev = ctx.host.get_attr(f, "lev")?;
    if ctx.host.to_str(&lev)? != "0" {
        return Ok(false);
    }
    Ok(match ctx.domain(domain)? {
        Some(Dom::ZZ | Dom::QQ) => true,
        Some(Dom::FF(ff)) => ff.is_field(),
        _ => false,
    })
}

pub static HASH: Op = Op::method(
    "DMP.__hash__",
    "sympy.polys.polyclasses.DMP.__hash__",
    "DMP",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        let class = ctx.host.get_attr(&f, "__class__")?;
        let name = ctx.host.get_attr(&class, "__name__")?;
        let rep = invoke(ctx, &f, &super::shape::TO_TUPLE, vec![], vec![])?;
        let level = ctx.host.get_attr(&f, "lev")?;
        let domain = ctx.host.get_attr(&f, "dom")?;
        Ok(Value::int(ctx.host.hash_value(&Value::Tuple(vec![
            name, rep, level, domain,
        ]))?))
    },
)
.borrow_objects();

pub static GETNEWARGS: Op = Op::method(
    "DMP.__getnewargs__",
    "sympy.polys.polyclasses.DMP.__getnewargs__",
    "DMP",
    &[pos("self", Ty::Any)],
    Ty::Any,
    |ctx, a| {
        let f = a.value(0);
        let rep = invoke(ctx, &f, &super::TO_LIST, vec![], vec![])?;
        let domain = ctx.host.get_attr(&f, "dom")?;
        let level = ctx.host.get_attr(&f, "lev")?;
        Ok(Value::Tuple(vec![rep, domain, level]))
    },
)
.borrow_objects();
