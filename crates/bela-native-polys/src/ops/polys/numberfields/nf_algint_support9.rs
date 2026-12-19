//! Object protocols and existing mathematical codecs at utility call sites.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, list};
use crate::{Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub fn get(c: &Ctx<'_>, value: &Value, name: &str) -> Result<Value> {
    // C's expression factory can carry an immutable Poly node. Project it
    // through the same existing codec that the polynomial table consumes.
    if !c.host.exports_containers()
        && matches!(value, Value::Expr(_))
        && let Some((poly, pure)) = c.poly_of(value)?
    {
        return attr::get(
            c,
            &Value::Poly(std::sync::Arc::new(crate::value::PolyValue { poly, pure })),
            name,
        );
    }
    attr::get(c, value, name)
}

pub fn set(c: &Ctx<'_>, value: &Value, name: &str, item: Value) -> Result<()> {
    attr::set(c, value, name, item)
}

pub fn method(c: &Ctx<'_>, value: &Value, name: &str, args: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        return c.host.call_method_preserving(value, name, args, vec![]);
    }
    attr::call(c, value, name, args)
}

pub fn none(c: &Ctx<'_>, value: &Value) -> bool {
    value.is_none() || c.host.same_object(value, &Value::None)
}

pub fn owned(items: Vec<Value>) -> Value {
    Value::Shared(list::new(items).object())
}

pub fn negate(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    if !c.host.exports_containers()
        && let Some(element) = crate::models::transport::elem(&(value))
    {
        return method(
            c,
            &Value::Domain(element.dom.clone()),
            "neg",
            vec![value.clone()],
        );
    }
    crate::raw_ops::negate(c, value)
}
