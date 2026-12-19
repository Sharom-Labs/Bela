//! Source sparse multiplication, scaffolded with `just new-op --class`.
use super::sparse_add22::{domain_new, items, nested, owner};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static POLYELEMENT_DUNDER_MUL: Op = Op::method(
    "PolyElement.__mul__",
    "sympy.polys.rings.PolyElement.__mul__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    mul,
)
.borrow_objects();
pub static POLYELEMENT_DUNDER_RMUL: Op = Op::method(
    "PolyElement.__rmul__",
    "sympy.polys.rings.PolyElement.__rmul__",
    "PolyElement",
    &[pos("p1", Ty::Any), pos("p2", Ty::Any)],
    Ty::Any,
    rmul,
)
.borrow_objects();
crate::register_ops! { POLYELEMENT_DUNDER_MUL, POLYELEMENT_DUNDER_RMUL }
fn mul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = owner(c, a.value(0))?;
    let right = a.value(1);
    let ring = attr::get(c, &left, "ring")?;
    let output = owner(c, attr::get(c, &ring, "zero")?)?;
    if !c.truthy(&left)? || !c.truthy(&right)? {
        return Ok(output);
    }
    if c.truthy(&attr::call(c, &ring, "is_element", vec![right.clone()])?)? {
        let get = attr::get(c, &output, "get")?;
        let zero = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
        let monomial_mul = attr::get(c, &ring, "monomial_mul")?;
        let right = owner(c, right)?;
        let list = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
        let right_items = attr::call(c, &right, "items", vec![])?;
        let right_items = super::sparse_add22::source_list(c, list, right_items)?;
        let left_items = items(c, &left)?;
        while let Some(pair) = c.host.next_object(&left_items)? {
            let [key1, value1] = super::ddm_object10::unpack_shape(c, &pair)?;
            let right_iterator = iter::of(c, &right_items)?;
            while let Some(pair) = c.host.next_object(&right_iterator)? {
                let [key2, value2] = super::ddm_object10::unpack_shape(c, &pair)?;
                let key = base::construct(c, &monomial_mul, vec![key1.clone(), key2], vec![])?;
                let old = base::construct(c, &get, vec![key.clone(), zero.clone()], vec![])?;
                let product = crate::raw_ops::binary(c, Arith::Mul, &value1, &value2)?;
                let value = crate::raw_ops::binary(c, Arith::Add, &old, &product)?;
                slot::set_item(c, &output, key, value)?;
            }
        }
        attr::call(c, &output, "strip_zero", vec![])?;
        return Ok(output);
    }
    if let Some(value) = nested(c, &ring, &right, &left, "__rmul__")? {
        return Ok(value);
    }
    let Some(coefficient) = domain_new(c, &ring, right)? else {
        return Ok(Value::NotImplemented);
    };
    let iterator = items(c, &left)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [key, value] = super::ddm_object10::unpack_shape(c, &pair)?;
        let value = crate::raw_ops::binary(c, Arith::Mul, &value, &coefficient)?;
        if c.truthy(&value)? {
            slot::set_item(c, &output, key, value)?;
        }
    }
    Ok(output)
}
fn rmul(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let left = owner(c, a.value(0))?;
    let ring = attr::get(c, &left, "ring")?;
    let output = owner(c, attr::get(c, &ring, "zero")?)?;
    let right = a.value(1);
    if !c.truthy(&right)? {
        return Ok(output);
    }
    let output_ring = attr::get(c, &output, "ring")?;
    let Some(coefficient) = domain_new(c, &output_ring, right)? else {
        return Ok(Value::NotImplemented);
    };
    let iterator = items(c, &left)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [key, value] = super::ddm_object10::unpack_shape(c, &pair)?;
        let value = crate::raw_ops::binary(c, Arith::Mul, &coefficient, &value)?;
        if c.truthy(&value)? {
            slot::set_item(c, &output, key, value)?;
        }
    }
    Ok(output)
}
