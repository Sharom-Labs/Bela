//! Source coefficient selection and leading-element construction.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_COEFF: Op = Op::method(
    "PolyElement.coeff",
    "sympy.polys.rings.PolyElement.coeff",
    "PolyElement",
    &[pos("self", Ty::Any), pos("element", Ty::Any)],
    Ty::Any,
    coeff,
)
.borrow_objects();
pub static POLYELEMENT_LEADING_MONOM: Op = Op::method(
    "PolyElement.leading_monom",
    "sympy.polys.rings.PolyElement.leading_monom",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    leading_monom,
)
.borrow_objects();
pub static POLYELEMENT_LEADING_TERM: Op = Op::method(
    "PolyElement.leading_term",
    "sympy.polys.rings.PolyElement.leading_term",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    leading_term,
)
.borrow_objects();
pub fn builtin(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, "sympy.polys.rings", name, Value::Builtin(name))
}
pub fn coeff(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let element = a.value(1);
    if c.truthy(&compare::rich_equal(c, &element, &Value::int(1))?)? {
        let method = attr::get(c, &this, "_get_coeff")?;
        let zero = attr::get(c, &attr::get(c, &this, "ring")?, "zero_monom")?;
        return base::construct(c, &method, vec![zero], vec![]);
    }
    let ring = attr::get(c, &this, "ring")?;
    if c.truthy(&attr::call(c, &ring, "is_element", vec![element.clone()])?)? {
        let constructor = builtin(c, "list")?;
        let source = super::sparse_element_general14::source_owner(c, element.clone())?;
        let terms = attr::call(c, &source, "iterterms", vec![])?;
        let terms = if matches!(constructor, Value::Builtin("list")) {
            Value::Shared(crate::object::list::new(iter::items(c, &terms)?).object())
        } else {
            base::construct(c, &constructor, vec![terms], vec![])?
        };
        let length = builtin(c, "len")?;
        let length = if matches!(length, Value::Builtin("len")) {
            Value::int_u64(c.host.sequence_len(&terms)? as u64)
        } else {
            base::construct(c, &length, vec![terms.clone()], vec![])?
        };
        if c.truthy(&compare::rich_equal(c, &length, &Value::int(1))?)? {
            let pair = slot::get_item(c, &terms, &Value::int(0))?;
            let [monomial, coefficient] = super::ddm_object10::unpack_shape(c, &pair)?;
            let one = attr::get(
                c,
                &attr::get(c, &attr::get(c, &this, "ring")?, "domain")?,
                "one",
            )?;
            if c.truthy(&compare::rich_equal(c, &coefficient, &one)?)? {
                return attr::call(c, &this, "_get_coeff", vec![monomial]);
            }
        }
    }
    Err(bela_core::Error::InvalidArgument(format!(
        "expected a monomial, got {}",
        c.host.to_str(&element)?
    ))
    .into())
}
pub fn leading_monom(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let output = super::sparse_element_general14::source_owner(
        c,
        attr::get(c, &attr::get(c, &this, "ring")?, "zero")?,
    )?;
    let exponent = attr::call(c, &this, "leading_expv", vec![])?;
    if c.truthy(&exponent)? {
        let one = attr::get(
            c,
            &attr::get(c, &attr::get(c, &this, "ring")?, "domain")?,
            "one",
        )?;
        slot::set_item(c, &output, exponent, one)?;
    }
    Ok(output)
}
pub fn leading_term(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let output = super::sparse_element_general14::source_owner(
        c,
        attr::get(c, &attr::get(c, &this, "ring")?, "zero")?,
    )?;
    let exponent = attr::call(c, &this, "leading_expv", vec![])?;
    if !exponent.is_none() && !c.host.same_object(&exponent, &Value::None) {
        let coefficient = slot::get_item(c, &this, &exponent)?;
        slot::set_item(c, &output, exponent, coefficient)?;
    }
    Ok(output)
}
crate::register_ops! {
    POLYELEMENT_COEFF, POLYELEMENT_LEADING_MONOM, POLYELEMENT_LEADING_TERM,
}
