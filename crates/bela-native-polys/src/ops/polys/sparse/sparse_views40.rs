//! Source term views and expression conversion for general sparse owners.
//! Scaffolded with `just new-op --class sympy.polys.rings.PolyElement`.
pub use super::sparse_element_general14::{
    POLYELEMENT_COEFFS, POLYELEMENT_LEADING_EXPV, POLYELEMENT_MONOMS, POLYELEMENT_SORT_KEY,
    POLYELEMENT_TERMS,
};
use crate::object::{attr, base};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Ctx, Result, Value};
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

pub static POLYELEMENT_AS_EXPR: Op = Op::method(
    "PolyElement.as_expr",
    "sympy.polys.rings.PolyElement.as_expr",
    "PolyElement",
    &[pos("self", Ty::Any), varargs("symbols", Ty::Any)],
    Ty::Any,
    as_expr,
)
.borrow_objects();
fn source_len(c: &Ctx<'_>, values: &Value) -> Result<Value> {
    let function = base::global_value(c, "sympy.polys.rings", "len", Value::Builtin("len"))?;
    if matches!(function, Value::Builtin("len")) {
        Ok(Value::int_u64(c.host.sequence_len(values)? as u64))
    } else {
        base::construct(c, &function, vec![values.clone()], vec![])
    }
}
fn as_expr(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let this = super::sparse_element_general14::source_owner(c, a.value(0))?;
    let mut symbols = Value::Tuple(a.varargs.clone());
    if a.varargs.is_empty() {
        symbols = attr::get(c, &attr::get(c, &this, "ring")?, "symbols")?;
    } else {
        let length = source_len(c, &symbols)?;
        let size = attr::get(c, &attr::get(c, &this, "ring")?, "ngens")?;
        if c.truthy(&c.host.rich_compare("!=", &length, &size)?)? {
            let expected = attr::get(c, &attr::get(c, &this, "ring")?, "ngens")?;
            let actual = source_len(c, &symbols)?;
            return Err(bela_core::Error::InvalidArgument(format!(
                "Wrong number of symbols, expected {} got {}",
                c.host.format_object(&expected)?,
                c.host.format_object(&actual)?,
            ))
            .into());
        }
    }
    // Resolve the global before the method call; expand *symbols only after
    // its result exists. Caller helpers, iterables and returned values stay live.
    let helper = base::global_value(
        c,
        "sympy.polys.rings",
        "expr_from_dict",
        Value::Builtin("expr_from_dict"),
    )?;
    let representation = attr::call(c, &this, "as_expr_dict", vec![])?;
    let mut arguments = vec![representation];
    arguments.extend(base::star_items(c, &helper, &symbols)?);
    if matches!(helper, Value::Builtin("expr_from_dict")) {
        let op = &super::polyutils::EXPR_FROM_DICT;
        op.run(
            c,
            &crate::bind(op, arguments, Vec::<(String, Value)>::new())?,
        )
    } else {
        base::construct(c, &helper, arguments, vec![])
    }
}
crate::register_ops! {
    POLYELEMENT_TERMS, POLYELEMENT_COEFFS, POLYELEMENT_MONOMS,
    POLYELEMENT_LEADING_EXPV, POLYELEMENT_SORT_KEY, POLYELEMENT_AS_EXPR,
}
