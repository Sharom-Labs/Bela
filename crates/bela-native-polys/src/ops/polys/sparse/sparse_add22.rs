//! Source sparse addition, scaffolded with `just new-op --class`.
use crate::object::{attr, base, compare, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
const MODULE: &str = "sympy.polys.rings";
pub static POLYELEMENT_DUNDER_ADD: Op = Op::method(
    "PolyElement.__add__",
    "sympy.polys.rings.PolyElement.__add__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    add,
)
.borrow_objects();
pub static POLYELEMENT_DUNDER_RADD: Op = Op::method(
    "PolyElement.__radd__",
    "sympy.polys.rings.PolyElement.__radd__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("n", Ty::Any)],
    Ty::Any,
    radd,
)
.borrow_objects();
crate::register_ops! { POLYELEMENT_DUNDER_ADD, POLYELEMENT_DUNDER_RADD }

/// PRIVATE_FUNCTIONS: existing canonical carriers enter the genuine source
/// owner; arbitrary caller owners and hosted receivers retain their identity.
pub fn owner(c: &Ctx<'_>, value: Value) -> Result<Value> {
    super::sparse_element_general14::source_owner(c, value)
}
/// PRIVATE_FUNCTIONS: preserve the source's sole caught exception class and
/// its live module binding, rather than suppressing arbitrary coercion errors.
pub fn domain_new(c: &Ctx<'_>, ring: &Value, value: Value) -> Result<Option<Value>> {
    match attr::call(c, ring, "domain_new", vec![value]) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let class = base::global_value(
                c,
                MODULE,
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
/// PRIVATE_FUNCTIONS: source nominal isinstance lookup, retaining the module's
/// class binding and arbitrary caller class metadata.
pub fn is_class(c: &Ctx<'_>, value: &Value, name: &'static str) -> Result<bool> {
    let class = base::global_value(c, MODULE, name, Value::Class(name.into()))?;
    c.host.instance_of(value, &class)
}
/// PRIVATE_FUNCTIONS: the source's two nested-polynomial-domain branches.
/// None means scalar coercion; Some is the exact reflected result or NotImplemented.
pub fn nested(
    c: &Ctx<'_>,
    ring: &Value,
    other: &Value,
    this: &Value,
    reflected: &str,
) -> Result<Option<Value>> {
    if !is_class(c, other, "PolyElement")? {
        return Ok(None);
    }
    let domain = attr::get(c, ring, "domain")?;
    let other_ring = attr::get(c, other, "ring")?;
    if is_class(c, &domain, "PolynomialRing")?
        && compare::equal(c, &attr::get(c, &domain, "ring")?, &other_ring)?
    {
        return Ok(None);
    }
    let other_domain = attr::get(c, &other_ring, "domain")?;
    if is_class(c, &other_domain, "PolynomialRing")?
        && compare::equal(c, &attr::get(c, &other_domain, "ring")?, ring)?
    {
        return attr::call(c, other, reflected, vec![this.clone()]).map(Some);
    }
    Ok(Some(Value::NotImplemented))
}
/// PRIVATE_FUNCTIONS: source items iterator, with no snapshot of its receiver.
pub fn items(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    iter::of(c, &attr::call(c, value, "items", vec![])?)
}
/// PRIVATE_FUNCTIONS: add the already coerced scalar at the zero monomial,
/// preserving the source equality, negation, deletion and in-place callbacks.
fn scalar(
    c: &Ctx<'_>,
    original: &Value,
    output: Value,
    ring: &Value,
    coefficient: Value,
    comparison: Value,
) -> Result<Value> {
    let zero = attr::get(c, ring, "zero_monom")?;
    let keys = attr::call(c, original, "keys", vec![])?;
    if !slot::contains(c, &keys, &zero)? {
        slot::set_item(c, &output, zero, coefficient)?;
    } else {
        let current = slot::get_item(c, &output, &zero)?;
        if compare::equal(c, &comparison, &crate::raw_ops::negate(c, &current)?)? {
            slot::del_item(c, &output, &zero)?;
        } else {
            let current = slot::get_item(c, &output, &zero)?;
            let value = if let Some(value) = c.host.inplace_operator("+", &current, &coefficient)? {
                value
            } else {
                crate::raw_ops::binary(c, Arith::Add, &current, &coefficient)?
            };
            slot::set_item(c, &output, zero, value)?;
        }
    }
    Ok(output)
}
fn add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = owner(c, a.value(0))?;
    let right = a.value(1);
    if !c.truthy(&right)? {
        return attr::call(c, &left, "copy", vec![]);
    }
    let ring = attr::get(c, &left, "ring")?;
    if c.truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)? {
        let output = attr::call(c, &left, "copy", vec![])?;
        let get = attr::get(c, &output, "get")?;
        let zero = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
        let iterator = items(c, &owner(c, right)?)?;
        while let Some(pair) = c.host.next_object(&iterator)? {
            let [key, coefficient] = super::ddm_object10::unpack_shape(c, &pair)?;
            let old = base::construct(c, &get, vec![key.clone(), zero.clone()], vec![])?;
            let value = crate::raw_ops::binary(c, Arith::Add, &old, &coefficient)?;
            if c.truthy(&value)? {
                slot::set_item(c, &output, key, value)?;
            } else {
                slot::del_item(c, &output, &key)?;
            }
        }
        return Ok(output);
    }
    if let Some(value) = nested(c, &ring, &right, &left, "__radd__")? {
        return Ok(value);
    }
    let Some(coefficient) = domain_new(c, &ring, right.clone())? else {
        return Ok(Value::NotImplemented);
    };
    let output = attr::call(c, &left, "copy", vec![])?;
    if !c.truthy(&coefficient)? {
        return Ok(output);
    }
    scalar(c, &left, output, &ring, coefficient, right)
}
fn radd(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = owner(c, a.value(0))?;
    let output = attr::call(c, &left, "copy", vec![])?;
    let right = a.value(1);
    if !c.truthy(&right)? {
        return Ok(output);
    }
    let ring = attr::get(c, &left, "ring")?;
    let Some(coefficient) = domain_new(c, &ring, right)? else {
        return Ok(Value::NotImplemented);
    };
    scalar(c, &left, output, &ring, coefficient.clone(), coefficient)
}

/// PRIVATE_FUNCTIONS: the actual builtin list constructor uses its shared
/// container initializer. A replaced module binding remains an ordinary call.
pub fn source_list(c: &Ctx<'_>, function: Value, iterable: Value) -> Result<Value> {
    if matches!(function, Value::Builtin("list")) {
        let output = Value::Shared(crate::object::list::new(vec![]).object());
        crate::object::init::builtin_init(c, &output, &[iterable], &[])?;
        Ok(output)
    } else {
        base::construct(c, &function, vec![iterable], vec![])
    }
}
