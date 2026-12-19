//! Source tensor application and partial contraction over real fields.
use super::{diffgeom21_model as model, diffgeom21_orders as orders, recursive_call};
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::Error;

pub static TENSORPRODUCT_DUNDER_CALL: Op = Op::method(
    "DiffgeomTensorProduct.__call__",
    "sympy.diffgeom.diffgeom.TensorProduct.__call__",
    "DiffgeomTensorProduct",
    &[pos("self", Ty::Any), varargs("fields", Ty::Any)],
    Ty::Any,
    tensorproduct_dunder_call,
)
.borrow_objects();
/// PRIVATE_FUNCTIONS: tensor degree reads both live order functions.
pub fn total(c: &Ctx<'_>, value: &Value) -> Result<Value> {
    let co = orders::call(c, false, vec![value.clone()])?;
    let contra = orders::call(c, true, vec![value.clone()])?;
    crate::raw_ops::binary(c, Arith::Add, &co, &contra)
}
/// PRIVATE_FUNCTIONS: caller rcall overrides remain actual bound calls.
pub fn rcall(c: &Ctx<'_>, value: Value, arguments: Vec<Value>) -> Result<Value> {
    if c.host.exports_containers() {
        attr::call(c, &value, "rcall", arguments)
    } else {
        c.host.call_operation(
            c,
            &recursive_call::BASIC_RCALL,
            std::iter::once(value).chain(arguments).collect(),
        )
    }
}
/// PRIVATE_FUNCTIONS: Python index normalization at repetition/slice use.
fn index(c: &Ctx<'_>, value: &Value) -> Result<usize> {
    let value = c.host.index_integer(value)?;
    if value.is_negative() {
        return Ok(0);
    }
    value
        .to_i64()
        .and_then(|i| usize::try_from(i).ok())
        .ok_or_else(|| {
            Error::Overflow("cannot fit 'int' into an index-sized integer".into()).into()
        })
}
fn tensorproduct_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let degree = total(c, &a.value(0))?;
    let mut fields = a.varargs.clone();
    let count = Value::int_u64(fields.len() as u64);
    if c.truthy(&c.host.rich_compare("!=", &count, &degree)?)? {
        let difference = crate::raw_ops::binary(c, Arith::Sub, &degree, &count)?;
        let padding = index(c, &difference)?;
        fields.extend(std::iter::repeat_n(Value::None, padding));
    }
    let arguments = attr::get(
        c,
        &a.value(0),
        if c.host.exports_containers() {
            "_args"
        } else {
            "args"
        },
    )?;
    let mut degrees = Vec::new();
    for factor in iter::items(c, &arguments)? {
        degrees.push(total(c, &factor)?);
    }
    let mut boundaries = vec![0];
    let mut sum = Value::int(0);
    for degree in degrees.iter().take(degrees.len().saturating_sub(1)) {
        sum = crate::raw_ops::binary(c, Arith::Add, &sum, degree)?;
        boundaries.push(index(c, &sum)?.min(fields.len()));
    }
    boundaries.push(fields.len());
    let arguments = attr::get(
        c,
        &a.value(0),
        if c.host.exports_containers() {
            "_args"
        } else {
            "args"
        },
    )?;
    let mut multipliers = Vec::new();
    for (i, factor) in iter::items(c, &arguments)?
        .into_iter()
        .enumerate()
        .take(boundaries.len() - 1)
    {
        let start = boundaries[i];
        let end = boundaries[i + 1].max(start);
        multipliers.push(rcall(c, factor, fields[start..end].to_vec())?);
    }
    model::construct(c, "TensorProduct", multipliers)
}
crate::register_ops! { TENSORPRODUCT_DUNDER_CALL }
