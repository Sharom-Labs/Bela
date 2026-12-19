//! Source-exact fp-group convenience factories (Python method-value dialect).
use crate::object::{attr, base};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Ctx, Result, Value};
use bela_core::Error;

const MODULE: &str = "sympy.combinatorics.fp_groups";
fn group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = c
        .host
        .module_value(MODULE, "FpGroup", Value::Class("FpGroup".into()))?;
    base::construct(c, &constructor, vec![a.value(0), a.value(1)], vec![])
}
fn fp_group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let group = group(c, a)?;
    let tuple = c
        .host
        .module_value(MODULE, "tuple", Value::Builtin("tuple"))?;
    // Intentionally no call: SymPy 1.14 tries to iterate this method value.
    let generators = attr::get(c, &group, "_generators")?;
    let generators = base::construct(c, &tuple, vec![generators], vec![])?;
    c.host
        .binary_object("+", &Value::Tuple(vec![group]), &generators)?
        .ok_or_else(|| Error::NotImplemented("runtime fp_group tuple concatenation".into()).into())
}
fn xfp_group(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let group = group(c, a)?;
    let generators = attr::get(c, &group, "_generators")?;
    Ok(Value::Tuple(vec![group, generators]))
}
macro_rules! factory {
    ($id:ident, $name:literal, $kernel:ident) => {
        pub static $id: Op = Op::function(
            $name,
            concat!("sympy.combinatorics.fp_groups.", $name),
            &[
                pos("fr_grp", Ty::Any),
                opt("relators", Ty::Any, Lit::EmptyTuple),
            ],
            Ty::Any,
            $kernel,
        )
        .borrow_objects();
    };
}
factory!(FP_GROUP, "fp_group", fp_group);
factory!(XFP_GROUP, "xfp_group", xfp_group);
crate::register_ops! { FP_GROUP, XFP_GROUP, }
