//! Source sparse square, scaffolded with `just new-op --class`.
use super::sparse_add22::{items, owner};
use crate::object::{attr, base, iter, slot};
use crate::op::{Op, Ty, pos};
use crate::{Args, Arith, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
pub static POLYELEMENT_SQUARE: Op = Op::method(
    "PolyElement.square",
    "sympy.polys.rings.PolyElement.square",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    square,
)
.borrow_objects();
crate::register_ops! { POLYELEMENT_SQUARE }
pub fn square(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = owner(c, a.value(0))?;
    let ring = attr::get(c, &this, "ring")?;
    let output = owner(c, attr::get(c, &ring, "zero")?)?;
    let get = attr::get(c, &output, "get")?;
    let list = base::global_value(c, "sympy.polys.rings", "list", Value::Builtin("list"))?;
    let keys = attr::call(c, &this, "keys", vec![])?;
    let keys = super::sparse_add22::source_list(c, list, keys)?;
    let zero = attr::get(c, &attr::get(c, &ring, "domain")?, "zero")?;
    let monomial_mul = attr::get(c, &ring, "monomial_mul")?;
    let range = base::global_value(c, "sympy.polys.rings", "range", Value::Builtin("range"))?;
    let len = base::global_value(c, "sympy.polys.rings", "len", Value::Builtin("len"))?;
    let length = if matches!(len, Value::Builtin("len")) {
        Value::int_u64(slot::len(c, &keys)? as u64)
    } else {
        base::construct(c, &len, vec![keys.clone()], vec![])?
    };
    let indexes = source_range(c, range, length)?;
    while let Some(i) = c.host.next_object(&indexes)? {
        let k1 = slot::get_item(c, &keys, &i)?;
        let pk = slot::get_item(c, &this, &k1)?;
        let range = base::global_value(c, "sympy.polys.rings", "range", Value::Builtin("range"))?;
        let inner = source_range(c, range, i)?;
        while let Some(j) = c.host.next_object(&inner)? {
            let k2 = slot::get_item(c, &keys, &j)?;
            let exponent = base::construct(c, &monomial_mul, vec![k1.clone(), k2.clone()], vec![])?;
            let old = base::construct(c, &get, vec![exponent.clone(), zero.clone()], vec![])?;
            let value = slot::get_item(c, &this, &k2)?;
            let value = crate::raw_ops::binary(c, Arith::Mul, &pk, &value)?;
            let value = crate::raw_ops::binary(c, Arith::Add, &old, &value)?;
            slot::set_item(c, &output, exponent, value)?;
        }
    }
    let output = attr::call(c, &output, "imul_num", vec![Value::int(2)])?;
    let get = attr::get(c, &output, "get")?;
    let iterator = items(c, &this)?;
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [key, value] = super::ddm_object10::unpack_shape(c, &pair)?;
        let key = base::construct(c, &monomial_mul, vec![key.clone(), key], vec![])?;
        let old = base::construct(c, &get, vec![key.clone(), zero.clone()], vec![])?;
        let value = crate::raw_ops::natural_power(c, &value, 2)?;
        let value = crate::raw_ops::binary(c, Arith::Add, &old, &value)?;
        slot::set_item(c, &output, key, value)?;
    }
    attr::call(c, &output, "strip_zero", vec![])?;
    Ok(output)
}

/// PRIVATE_FUNCTIONS: captured source range binding; only the actual builtin
/// uses an intrinsic integer iterator, retaining arbitrary replacement calls.
pub fn source_range(c: &Ctx<'_>, function: Value, stop: Value) -> Result<Value> {
    if !matches!(function, Value::Builtin("range")) {
        return iter::of(c, &base::construct(c, &function, vec![stop], vec![])?);
    }
    let stop = c.host.index_integer(&stop)?.to_big();
    let mut index = num_bigint::BigInt::from(0);
    Ok(Value::iter(move || {
        if index >= stop {
            return Ok(None);
        }
        let value = Value::Int(bela_core::Integer::from_big(index.clone()));
        index += 1;
        Ok(Some(value))
    }))
}
