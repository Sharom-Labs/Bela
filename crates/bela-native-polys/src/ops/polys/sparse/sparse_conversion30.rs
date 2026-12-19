//! Shared-table operations of `sympy.polys.rings` and related.
//!
//! Scaffolded by `just new-op`; registered by `register_ops!` below.

#![allow(clippy::unnecessary_wraps)]

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::object::{attr, base, dict, iter};
use crate::op::{Op, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

/// `to_dense(self)`
pub static POLYELEMENT_TO_DENSE: Op = Op::method(
    "PolyElement.to_dense",
    "sympy.polys.rings.PolyElement.to_dense",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_to_dense,
)
.borrow_objects();

fn polyelement_to_dense(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let helper = base::global_value(
        c,
        "sympy.polys.rings",
        "dmp_from_dict",
        Value::Builtin("dmp_from_dict"),
    )?;
    let this = a.value(0);
    let ngens = attr::get(c, &attr::get(c, &this, "ring")?, "ngens")?;
    let level = crate::raw_ops::binary(c, crate::Arith::Sub, &ngens, &Value::int(1))?;
    let domain = attr::get(c, &attr::get(c, &this, "ring")?, "domain")?;
    let args = vec![this, level, domain];
    if matches!(helper, Value::Builtin("dmp_from_dict")) {
        let op = &super::dense::basic::DMP_FROM_DICT;
        op.run(c, &crate::bind(op, args, Vec::<(String, Value)>::new())?)
    } else {
        base::construct(c, &helper, args, vec![])
    }
}

crate::register_ops! {
    POLYELEMENT_TO_DENSE,
    POLYELEMENT_AS_EXPR_DICT,
}

/// `as_expr_dict(self)`
pub static POLYELEMENT_AS_EXPR_DICT: Op = Op::method(
    "PolyElement.as_expr_dict",
    "sympy.polys.rings.PolyElement.as_expr_dict",
    "PolyElement",
    &[pos("self", Ty::Any)],
    Ty::Any,
    polyelement_as_expr_dict,
)
.borrow_objects();

fn polyelement_as_expr_dict(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = a.value(0);
    let converter = attr::get(
        c,
        &attr::get(c, &attr::get(c, &this, "ring")?, "domain")?,
        "to_sympy",
    )?;
    let terms = attr::call(c, &this, "iterterms", vec![])?;
    let iterator = iter::of(c, &terms)?;
    let result = dict::new(dict::Flavor::Dict);
    while let Some(pair) = c.host.next_object(&iterator)? {
        let [monom, coeff] = super::ddm_object10::unpack_shape(c, &pair)?;
        let converted = base::construct(c, &converter, vec![coeff], vec![])?;
        dict::set_item(c, &result, monom, converted)?;
    }
    Ok(Value::Shared(result.object()))
}
