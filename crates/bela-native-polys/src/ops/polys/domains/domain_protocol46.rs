//! Source Domain representation, inequality and numerical alias protocols.
//! Scaffolded with `just new-op --class sympy.polys.domains.domain.Domain`.
use crate::object::{attr, base, compare};
use crate::op::{Lit, Op, Ty, opt, pos, varkw};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static DOMAIN_DUNDER_REPR: Op = Op::method(
    "Domain.__repr__",
    "sympy.polys.domains.domain.Domain.__repr__",
    "Domain",
    &[pos("self", Ty::Any)],
    Ty::Any,
    repr,
)
.borrow_objects();
pub static DOMAIN_DUNDER_NE: Op = Op::method(
    "Domain.__ne__",
    "sympy.polys.domains.domain.Domain.__ne__",
    "Domain",
    &[pos("self", Ty::Any), pos("other", Ty::Any)],
    Ty::Any,
    not_equal,
)
.borrow_objects();
pub static DOMAIN_N: Op = Op::method(
    "Domain.n",
    "sympy.polys.domains.domain.Domain.n",
    "Domain",
    &[
        pos("self", Ty::Any),
        pos("a", Ty::Any),
        opt("prec", Ty::Any, Lit::None),
        varkw("options"),
    ],
    Ty::Any,
    numerical,
)
.borrow_objects();
pub fn repr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let function = base::global_value(
        c,
        "sympy.polys.domains.domain",
        "str",
        Value::Builtin("str"),
    )?;
    if matches!(function, Value::Builtin("str")) {
        Ok(Value::str(&c.host.to_str(&a.value(0))?))
    } else {
        base::construct(c, &function, vec![a.value(0)], vec![])
    }
}
pub fn not_equal(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    Ok(Value::Bool(!c.truthy(&compare::rich_equal(
        c,
        &a.value(0),
        &a.value(1),
    )?)?))
}
pub fn numerical(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let expression = attr::call(c, &a.value(0), "to_sympy", vec![a.value(1)])?;
    attr::call_kw(c, &expression, "evalf", vec![a.value(2)], a.varkw.clone())
}
crate::register_ops! { DOMAIN_DUNDER_REPR, DOMAIN_DUNDER_NE, DOMAIN_N, }
