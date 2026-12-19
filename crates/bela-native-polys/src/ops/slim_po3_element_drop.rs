//! Sparse element dimension removal, through live source fields and helpers.
use crate::object::{attr, base, compare, instance, iter, list, slot};
use crate::op::{Ty, pos};
use crate::{Args, Ctx, Op, Result, Value};
use std::sync::Arc;
#[allow(unused_imports)]
use crate::ValueExt as _;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_polys::domain::{Coef, Dom};

pub static DROP_PARENT: Op = Op::method(
    "PolyElement._drop",
    "sympy.polys.rings.PolyElement._drop",
    "PolyElement",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    drop_parent,
)
.borrow_objects();
pub static DROP: Op = Op::method(
    "PolyElement.drop",
    "sympy.polys.rings.PolyElement.drop",
    "PolyElement",
    &[pos("self", Ty::Any), pos("gen", Ty::Any)],
    Ty::Any,
    drop_generator,
)
.borrow_objects();
fn make_list(c: &Ctx<'_>, value: impl FnOnce() -> Result<Value>) -> Result<Value> {
    let function = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
    let value = value()?;
    if matches!(function, Value::Builtin("list")) {
        Ok(Value::Shared(list::new(iter::items(c, &value)?).object()))
    } else {
        base::construct(c, &function, vec![value], vec![])
    }
}
fn one(c: &Ctx<'_>, ring: &Value) -> Result<bool> {
    c.host.truthy(&compare::rich_equal(
        c,
        &attr::get(c, ring, "ngens")?,
        &Value::int(1),
    )?)
}
fn drop_parent(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let ring = attr::get(c, &a.value(0), "ring")?;
    let index = attr::call(c, &ring, "index", vec![a.value(1)])?;
    let parent = if one(c, &ring)? {
        attr::get(c, &ring, "domain")?
    } else {
        let symbols = make_list(c, || attr::get(c, &ring, "symbols"))?;
        slot::del_item(c, &symbols, &index)?;
        attr::call_kw(c, &ring, "clone", vec![], vec![("symbols".into(), symbols)])?
    };
    Ok(Value::Tuple(vec![index, parent]))
}
fn cannot_drop(c: &Ctx<'_>, generator: &Value) -> crate::NativeError {
    match c.host.to_str(generator) {
        Ok(generator) => crate::NativeError::raised(
            c,
            "sympy.polys.rings",
            "ValueError",
            vec![Value::str(&format!("Cannot drop {generator}"))],
        ),
        Err(error) => error,
    }
}
fn drop_generator(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let generator = a.value(1);
    let shared = match &this {
        Value::Shared(owner) => Some(owner.clone()),
        _ => c.host.shared_object(&this)?,
    };
    if !shared.is_some_and(|owner| instance::of(&Value::Shared(owner)).is_some()) {
        return detached(c, &this, &generator);
    }
    let dropped = attr::call(c, &this, "_drop", vec![generator.clone()])?;
    let dropped = super::slim_po3_monomials::unpack(c, &dropped, 2)?;
    let index = &dropped[0];
    if one(c, &attr::get(c, &this, "ring")?)? {
        return if c.host.truthy(&attr::get(c, &this, "is_ground")?)? {
            attr::call(c, &this, "coeff", vec![Value::int(1)])
        } else {
            Err(cannot_drop(c, &generator))
        };
    }
    let poly = attr::get(c, &dropped[1], "zero")?;
    let entries = iter::of(c, &attr::call(c, &this, "items", vec![])?)?;
    while let Some(entry) = c.host.next_object(&entries)? {
        let entry = super::slim_po3_monomials::unpack(c, &entry, 2)?;
        let exponent = slot::get_item(c, &entry[0], index)?;
        if !c
            .host
            .truthy(&compare::rich_equal(c, &exponent, &Value::int(0))?)?
        {
            return Err(cannot_drop(c, &generator));
        }
        let monomial = make_list(c, || Ok(entry[0].clone()))?;
        slot::del_item(c, &monomial, index)?;
        let tuple = base::global_value(c, "sympy.polys.rings", "tuple", Value::Builtin("tuple"))?;
        let key = if matches!(tuple, Value::Builtin("tuple")) {
            Value::Tuple(iter::items(c, &monomial)?)
        } else {
            base::construct(c, &tuple, vec![monomial], vec![])?
        };
        slot::set_item(c, &poly, key, entry[1].clone())?;
    }
    Ok(poly)
}
fn detached(c: &Ctx<'_>, this: &Value, generator: &Value) -> Result<Value> {
    let (ring, _) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    let index = super::slim_po3_parents::index(c, &ring, Some(generator))? as usize;
    // Generator-index callbacks run before the binding reads its terms.
    let (_, poly) = super::slim_po3_evaluate::small_snapshot(c, this)?;
    if ring.ngens() == 1 {
        return if poly.is_ground() {
            Ok(Value::element(&ring.dom, poly.constant()))
        } else {
            Err(cannot_drop(c, generator))
        };
    }
    let poly = poly
        .drop_gen(index)
        .map_err(|_| cannot_drop(c, generator))?;
    Ok(Value::element(
        &Dom::Poly(poly.ring.clone()),
        Coef::Poly(Arc::new(poly)),
    ))
}
crate::register_ops! { DROP_PARENT, DROP }
