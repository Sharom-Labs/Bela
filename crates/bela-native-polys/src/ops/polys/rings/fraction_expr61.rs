//! Source fraction expression and ground-conversion wrappers.
//! Scaffolded with just new-op --class sympy.polys.fields.FracElement.
#[allow(unused_imports)]
use crate::ValueExt as _;
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `as_expr(self, *symbols)`
pub static FRACELEMENT_AS_EXPR: Op = Op::method(
    "FracElement.as_expr",
    "sympy.polys.fields.FracElement.as_expr",
    "FracElement",
    &[pos("self", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    fracelement_as_expr,
)
.borrow_objects();
fn fracelement_as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    let symbols = Value::Tuple(a.varargs.clone());
    let component =
        super::sparse_element_general14::source_owner(c, attr::get(c, &this, "numer")?)?;
    let method = attr::get(c, &component, "as_expr")?;
    let numer = base::call_star(c, &method, &symbols, vec![])?;
    let component =
        super::sparse_element_general14::source_owner(c, attr::get(c, &this, "denom")?)?;
    let method = attr::get(c, &component, "as_expr")?;
    let denom = base::call_star(c, &method, &symbols, vec![])?;
    super::agca_data16::divide(c, &numer, &denom)
}

/// `_extract_ground(self, element)`
pub static FRACELEMENT_EXTRACT_GROUND: Op = Op::method(
    "FracElement._extract_ground",
    "sympy.polys.fields.FracElement._extract_ground",
    "FracElement",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    fracelement_extract_ground,
)
.borrow_objects();
fn convert(c: &Ctx<'_>, domain: &Value, element: Value) -> Result<Option<Value>> {
    match attr::call(c, domain, "convert", vec![element]) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let class = base::global_value(
                c,
                "sympy.polys.fields",
                "CoercionFailed",
                Value::Class("CoercionFailed".into()),
            )?;
            if c.host.exception_matches(&error, &class)? {
                Ok(None)
            } else {
                Err(error)
            }
        }
    }
}
fn fracelement_extract_ground(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::fraction_views60::source_owner(c, a.value(0))?;
    let domain = attr::get(c, &attr::get(c, &this, "field")?, "domain")?;
    let element = a.value(1);
    if let Some(value) = convert(c, &domain, element.clone())? {
        return Ok(Value::Tuple(vec![Value::int(1), value, Value::None]));
    }
    if !c.truthy(&attr::get(c, &domain, "is_Field")?)?
        && c.truthy(&attr::get(c, &domain, "has_assoc_Field")?)?
    {
        let field = attr::call(c, &domain, "get_field", vec![])?;
        if let Some(value) = convert(c, &field, element)? {
            let numer = attr::call(c, &field, "numer", vec![value.clone()])?;
            let denom = attr::call(c, &field, "denom", vec![value])?;
            return Ok(Value::Tuple(vec![Value::int(-1), numer, denom]));
        }
    }
    Ok(Value::Tuple(vec![Value::int(0), Value::None, Value::None]))
}
crate::register_ops! { FRACELEMENT_AS_EXPR, FRACELEMENT_EXTRACT_GROUND, }

// Intrinsic field definitions expose their existing immutable ground domain.
// Source/general owners still resolve their actual instance fields normally.
static FIELD_DATA: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "FracField",
    attrs: &[("domain", |c, value| {
        let (ring, _) = c
            .poly_ring(value)?
            .filter(|(_, field)| *field)
            .ok_or_else(|| bela_core::Error::Type("expected a fraction field".into()))?;
        Ok(Value::Domain(ring.dom.clone()))
    })],
};

static DOMAIN_FLAGS: crate::object::value::ValueAttrs = crate::object::value::ValueAttrs {
    class: "Domain",
    attrs: &[("has_assoc_Field", |c, value| {
        let domain = c
            .domain(value)?
            .ok_or_else(|| bela_core::Error::Type("expected a domain".into()))?;
        Ok(Value::Bool(domain.has_assoc_field()))
    })],
};
crate::register_value_attrs! { FIELD_DATA, DOMAIN_FLAGS, }
