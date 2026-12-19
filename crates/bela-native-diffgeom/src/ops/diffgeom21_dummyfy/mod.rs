//! Source dummyfy: live as_dummy calls and shared Rust substitution.
use super::{diffgeom21_legacy_helpers::column, diffgeom21_model as model};
use crate::bind::Args;
use crate::object::{attr, iter};
use crate::op::{Op, Ty, pos};
use crate::{Ctx, Result, Value};

static SYMBOL_DUMMY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("Symbol.as_dummy");
static BASIC_DUMMY: crate::operation_ref::OperationRef =
    crate::operation_ref::OperationRef::new("Basic.as_dummy");

pub static DUMMYFY: Op = Op::function(
    "dummyfy",
    "sympy.diffgeom.diffgeom.dummyfy",
    &[pos("args", Ty::Any), pos("exprs", Ty::Any)],
    Ty::Any,
    dummyfy,
)
.borrow_objects();
fn dummyfy(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut dummies = Vec::new();
    for argument in iter::items(c, &a.value(0))? {
        let value = if c.host.exports_containers() {
            attr::call(c, &argument, "as_dummy", vec![])?
        } else if let Some(node) = c.host.basic_expr(&argument)? {
            let op = if matches!(node.node(), bela_core::Node::Symbol(_)) {
                &*SYMBOL_DUMMY
            } else {
                &*BASIC_DUMMY
            };
            c.host.call_operation(c, op, vec![argument])?
        } else {
            return Err(bela_core::Error::Attribute(format!(
                "'{}' object has no attribute 'as_dummy'",
                c.host.type_name(&argument)
            ))
            .into());
        };
        dummies.push(value);
    }
    // Source iterates args again to build its dict: one-shot inputs are spent.
    let pairs = Value::Dict(
        iter::items(c, &a.value(0))?
            .into_iter()
            .zip(dummies.iter().cloned())
            .collect(),
    );
    let mut results = Vec::new();
    for expression in iter::items(c, &a.value(1))? {
        let expression = model::sympified_argument(c, &expression)?;
        let value = if c.host.exports_containers() {
            attr::call(c, &expression, "subs", vec![pairs.clone()])?
        } else {
            c.host
                .call_operation(c, &super::basic::SUBS, vec![expression, pairs.clone()])?
        };
        results.push(c.convert(&value)?);
    }
    let dummies = dummies
        .iter()
        .map(|v| c.convert(v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Tuple(vec![column(c, dummies), column(c, results)]))
}
crate::register_ops! { DUMMYFY }
