//! Shared continuum schematic policy; rendering uses the actual runtime backend.
pub mod arch;
pub mod cable;
pub mod truss;
use super::slim_ph3_draw_builtins::builtin;
use super::slim_ph3_objects::{Object as Obj, kw, new_list, tuple};
use crate::{Ctx, NativeError, Result, Value};
use bela_core::Error;
fn fl<'c>(c: &'c Ctx<'c>, value: f64) -> Result<Obj<'c>> {
    c.host.float_value(value).map(|value| Obj::new(c, value))
}
fn it<'c>(c: &'c Ctx<'c>, value: i64) -> Obj<'c> {
    Obj::new(c, Value::int(value))
}
fn s<'c>(c: &'c Ctx<'c>, value: &str) -> Obj<'c> {
    Obj::new(c, Value::str(value))
}
fn value_error(value: impl Into<String>) -> NativeError {
    Error::InvalidArgument(value.into()).into()
}
fn dict<'c>(c: &'c Ctx<'c>, items: &[(&str, Obj<'c>)]) -> Result<Obj<'c>> {
    kw(c, items)
}
fn pair<'c>(a: Obj<'c>, b: Obj<'c>) -> Result<Obj<'c>> {
    tuple(a.context(), vec![a, b])
}
fn point_args<'c>(x: Obj<'c>, y: Obj<'c>) -> Result<Obj<'c>> {
    let c = x.context();
    new_list(c, vec![new_list(c, vec![x])?, new_list(c, vec![y])?])
}
fn global<'c>(c: &'c Ctx<'c>, module: &str, name: &str) -> Result<Obj<'c>> {
    if !c.host.exports_containers()
        && matches!(module, "math" | "cmath" | "numpy" | "sympy.plotting.plot")
    {
        return Err(Error::Unsupported(format!(
            "continuum rendering requires runtime module {module}"
        ))
        .into());
    }
    super::slim_ph3_objects::global(c, module, name)
}
fn sy<'c>(c: &'c Ctx<'c>, name: &str) -> Result<Obj<'c>> {
    global(c, "sympy", name)
}
fn symbol<'c>(c: &'c Ctx<'c>, name: &str) -> Result<Obj<'c>> {
    crate::object::base::call_global(
        c,
        "sympy",
        "Symbol",
        vec![Value::str(name)],
        vec![],
        |c, _| Ok(Value::Expr(c.core.symbol(name))),
    )
    .map(|value| Obj::new(c, value))
}
fn str_of(value: &Obj<'_>) -> Result<String> {
    value.str()
}
fn le<'c>(a: &Obj<'c>, b: &Obj<'c>) -> Result<Obj<'c>> {
    a.le(b)
}
fn piecewise<'c>(c: &'c Ctx<'c>, pairs: Vec<(Obj<'c>, Obj<'c>)>) -> Result<Obj<'c>> {
    let args = pairs
        .into_iter()
        .map(|(value, condition)| tuple(c, vec![value, condition]))
        .collect::<Result<Vec<_>>>()?;
    let values = args.into_iter().map(|value| value.value).collect();
    crate::object::base::call_global(c, "sympy", "Piecewise", values, vec![], |c, args| {
        let pairs = args
            .iter()
            .map(|pair| {
                let expr = crate::object::slot::get_item(c, pair, &Value::int(0))?;
                let condition = crate::object::slot::get_item(c, pair, &Value::int(1))?;
                Ok((c.convert(&expr)?, c.convert(&condition)?))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Value::Expr(c.core.piecewise(pairs, true)))
    })
    .map(|value| Obj::new(c, value))
}
fn subs<'c>(e: &Obj<'c>, old: &Obj<'c>, new: &Obj<'c>) -> Result<Obj<'c>> {
    e.call_method1("subs", (old, new))
}
fn pmin<'c>(a: &Obj<'c>, b: &Obj<'c>) -> Result<Obj<'c>> {
    builtin(a.context(), "min")?.call1((a, b))
}
fn pmax<'c>(a: &Obj<'c>, b: &Obj<'c>) -> Result<Obj<'c>> {
    builtin(a.context(), "max")?.call1((a, b))
}
fn f1<'c>(name: &str, x: &Obj<'c>) -> Result<Obj<'c>> {
    super::slim_ph1_protocol::call(x.context(), "sympy", name, vec![x.value.clone()])
        .map(|value| Obj::new(x.context(), value))
}
fn fmt(value: &Obj<'_>) -> Result<String> {
    builtin(value.context(), "format")?
        .call1((value,))?
        .string()
}
fn plot<'c>(c: &'c Ctx<'c>, args: Vec<Obj<'c>>, opts: &[(&str, Obj<'c>)]) -> Result<Obj<'c>> {
    let kwargs = kw(c, opts)?;
    kwargs.set_item("show", false)?;
    global(c, "sympy.plotting.plot", "plot")?.call(tuple(c, args)?, Some(&kwargs))
}
fn arrowprops<'c>(
    c: &'c Ctx<'c>,
    width: Obj<'c>,
    head: Obj<'c>,
    color: &str,
    edge: bool,
) -> Result<Obj<'c>> {
    let mut items = vec![
        ("width", width),
        ("headlength", head.clone()),
        ("headwidth", head),
        ("facecolor", s(c, color)),
    ];
    if edge {
        items.push(("edgecolor", s(c, color)));
    }
    dict(c, &items)
}
