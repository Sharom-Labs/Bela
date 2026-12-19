//! Source all-variable degree wrappers over general object protocols.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
use crate::object::{attr, base, generator, iter};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
use bela_core::Error;
pub const MODULE: &str = "sympy.polys.rings";
pub static POLYELEMENT_DEGREES: Op = Op::method(
    "PolyElement.degrees",
    "sympy.polys.rings.PolyElement.degrees",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |c, a| degrees(c, a, "max", ">"),
)
.borrow_objects();
pub static POLYELEMENT_TAIL_DEGREES: Op = Op::method(
    "PolyElement.tail_degrees",
    "sympy.polys.rings.PolyElement.tail_degrees",
    "PolyElement",
    &[pos("f", Ty::Any)],
    Ty::Any,
    |c, a| degrees(c, a, "min", "<"),
)
.borrow_objects();
pub fn global(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, MODULE, name, Value::Builtin(name))
}
pub fn degrees(
    c: &Ctx<'_>,
    a: &Args,
    name: &'static str,
    comparison: &'static str,
) -> Result<Value> {
    let f = super::sparse_element_general14::source_owner(c, a.value(0))?;
    if !c.host.truthy(&f)? {
        let ninf = base::global_value(c, MODULE, "ninf", Value::Float(f64::NEG_INFINITY))?;
        let tuple = Value::Tuple(vec![ninf]);
        let count = attr::get(c, &attr::get(c, &f, "ring")?, "ngens")?;
        if let Some(result) = c.host.binary_object("*", &tuple, &count)? {
            return Ok(result);
        }
        if !c.host.supports_index(&count)? {
            return Err(Error::Type(format!(
                "can't multiply sequence by non-int of type '{}'",
                c.host.type_name(&count)
            ))
            .into());
        }
        let n = c.host.index_integer(&count)?.to_i64().ok_or_else(|| {
            Error::Overflow(format!(
                "cannot fit '{}' into an index-sized integer",
                c.host.type_name(&count)
            ))
        })?;
        let Value::Tuple(values) = tuple else {
            unreachable!()
        };
        let mut repeated = Vec::new();
        repeated
            .try_reserve_exact(n.max(0) as usize)
            .map_err(|_| crate::NativeError::Memory)?;
        repeated.resize(n.max(0) as usize, values[0].clone());
        return Ok(Value::Tuple(repeated));
    }
    // Resolve callable expressions left-to-right, before evaluating arguments.
    let tuple = global(c, "tuple")?;
    let map = global(c, "map")?;
    let function = global(c, name)?;
    let list = global(c, "list")?;
    let zip = global(c, "zip")?;
    let monomials = attr::call(c, &f, "itermonoms", vec![])?;
    let zipped = zip_call(c, &zip, &monomials)?;
    let columns = if matches!(list, Value::Builtin("list")) {
        Value::List(iter::items(c, &zipped)?)
    } else {
        base::construct(c, &list, vec![zipped], vec![])?
    };
    let mapped = if matches!(map, Value::Builtin("map")) {
        let iterator = iter::of(c, &columns)?;
        generator::generator(vec![function, iterator], move |c, locals| {
            let Some(column) = c.host.next_object(&locals[1])? else {
                return Ok(None);
            };
            if matches!(locals[0], Value::Builtin(actual) if actual == name) {
                let values = iter::of(c, &column)?;
                super::sparse_degree43::reduce(c, &values, name, comparison).map(Some)
            } else {
                base::construct(c, &locals[0], vec![column], vec![]).map(Some)
            }
        })
    } else {
        base::construct(c, &map, vec![function, columns], vec![])?
    };
    if matches!(tuple, Value::Builtin("tuple")) {
        Ok(Value::Tuple(iter::items(c, &mapped)?))
    } else {
        base::construct(c, &tuple, vec![mapped], vec![])
    }
}
pub fn zip_call(c: &Ctx<'_>, zip: &Value, monomials: &Value) -> Result<Value> {
    if let Some(result) = c
        .host
        .call_expanded(zip, vec![], monomials, &Value::Dict(vec![]))?
    {
        return Ok(result);
    }
    let arguments = base::star_items(c, zip, monomials)?;
    if matches!(zip, Value::Builtin("zip")) {
        let iterators = arguments
            .iter()
            .map(|v| iter::of(c, v))
            .collect::<Result<Vec<_>>>()?;
        Ok(generator::generator(iterators, |c, locals| {
            if locals.is_empty() {
                return Ok(None);
            }
            let mut row = Vec::with_capacity(locals.len());
            for iterator in locals {
                let Some(item) = c.host.next_object(iterator)? else {
                    return Ok(None);
                };
                row.push(item);
            }
            Ok(Some(Value::Tuple(row)))
        }))
    } else {
        base::construct(c, zip, arguments, vec![])
    }
}
crate::register_ops! { POLYELEMENT_DEGREES, POLYELEMENT_TAIL_DEGREES, }
