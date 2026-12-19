//! Component-wise additive coefficients for vectors and dyadics.
#[allow(unused_imports)]
use bela_vector::prelude::*;
use crate::object::{attr, iter, slot};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};

pub static BASISDEPENDENT_AS_COEFF_ADD: Op = Op::method(
    "BasisDependent.as_coeff_add",
    "sympy.vector.basisdependent.BasisDependent.as_coeff_add",
    "BasisDependent",
    &[pos("self", Ty::Any), varargs("deps", Ty::Any)],
    Ty::Any,
    basisdependent_as_coeff_add,
)
.borrow_objects();

fn basisdependent_as_coeff_add(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let mut terms = Vec::new();
    if let Value::Expr(e) = &this
        && bela_vector::family(e).is_some()
    {
        for (base, measure) in c.core.components(e)? {
            terms.push(Value::Expr(c.core.mul([base, measure])?));
        }
    } else {
        // Preserve a caller's component descriptor and mapping protocols,
        // including repeated descriptor reads inside the source comprehension.
        let components = attr::get(c, &this, "components")?;
        let keys = iter::of(c, &components)?;
        while let Some(key) = c.host.next_item(&keys)? {
            let components = attr::get(c, &this, "components")?;
            let measure = slot::get_item(c, &components, &key)?;
            terms.push(c.host.mul(c.core, &key, &measure)?);
        }
    }
    Ok(Value::Tuple(vec![Value::int(0), Value::Tuple(terms)]))
}

crate::register_ops! {
    BASISDEPENDENT_AS_COEFF_ADD,
}
