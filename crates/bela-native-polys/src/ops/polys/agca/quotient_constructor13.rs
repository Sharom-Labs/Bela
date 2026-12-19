//! Source quotient-ring construction, not general-domain coercion.
//! Scaffolded with just new-op --class QuotientRing.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Ty, pos, varargs};
use crate::{Args, Ctx, Op, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
pub static QUOTIENTRING_DUNDER_CALL: Op = Op::method(
    "QuotientRing.__call__",
    "sympy.polys.domains.quotientring.QuotientRing.__call__",
    "QuotientRing",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    |c: &Ctx<'_>, a: &Args| attr::call(c, &a.value(0), "new", a.varargs.clone()),
)
.borrow_objects();
pub static QUOTIENTRING_NEW: Op = Op::method(
    "QuotientRing.new",
    "sympy.polys.domains.quotientring.QuotientRing.new",
    "QuotientRing",
    &[pos("self", Ty::Any), pos("a", Ty::Any)],
    Ty::Any,
    quotientring_new,
)
.borrow_objects();
fn quotientring_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    // A raw C mathematical domain has no source object fields. Reuse its
    // existing numeric constructor; do not synthesize a class/state profile.
    if !c.host.exports_containers()
        && let Some(domain) = crate::models::transport::domain(&(&this))
        && let Some(ring @ bela_polys::agca::AgcaRing::Quot(q)) = domain.agca()
    {
        let coefficient = super::dense::coef_in(c, &a.value(1), &q.base)?;
        return Ok(Value::element(
            domain,
            ring.quot_new(q, coefficient).map_err(super::dense::perr)?,
        ));
    }
    let mut data = a.value(1);
    let ring = attr::get(c, &this, "ring")?;
    if !c.host.instance_of(&data, &attr::get(c, &ring, "dtype")?)? {
        let ring = attr::get(c, &this, "ring")?;
        data = base::construct(c, &ring, vec![data], vec![])?;
    }
    let dtype = attr::get(c, &this, "dtype")?;
    let ideal = attr::get(c, &this, "base_ideal")?;
    let data = attr::call(c, &ideal, "reduce_element", vec![data])?;
    let canonical = base::global_value(
        c,
        "sympy_bela._sympy_bela.polys.agca",
        "QuotientRingElement",
        Value::Class("QuotientRingElement".into()),
    )?;
    if c.host.same_object(&dtype, &canonical)
        || matches!((&dtype,&canonical),(Value::Class(x),Value::Class(y)) if x==y)
    {
        // Allocate the existing immutable mathematical carrier, not another
        // owner of mutable class state. Custom dtype constructors stay live.
        let domain = super::domains::dom(c, &this)?;
        let Some(bela_polys::agca::AgcaRing::Quot(q)) = domain.agca() else {
            return Err(Error::Type("expected a quotient ring".into()).into());
        };
        let coefficient = super::dense::coef_in(c, &data, &q.base)?;
        return Ok(Value::element(
            &domain,
            bela_polys::domain::Coef::Quot(std::sync::Arc::new(coefficient)),
        ));
    }
    base::construct(c, &dtype, vec![this, data], vec![])
}
crate::register_ops! {QUOTIENTRING_DUNDER_CALL,QUOTIENTRING_NEW,}
