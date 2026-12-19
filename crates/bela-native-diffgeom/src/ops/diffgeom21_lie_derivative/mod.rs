//! Source Lie derivatives with retained arguments and live field calls.
use super::{
    diffgeom21_commutator as commutator, diffgeom21_model as model, diffgeom21_orders as orders,
    diffgeom21_tensor_call as tensor,
};
use crate::object::attr;
use crate::op::{Op, Ty, pos, varargs};
use crate::{Args, Arith, Ctx, Result, Value};
use bela_core::Error;
use bela_diffgeom::Role;

pub static LIEDERIVATIVE_DUNDER_NEW: Op = Op::method(
    "LieDerivative.__new__",
    "sympy.diffgeom.diffgeom.LieDerivative.__new__",
    "LieDerivative",
    &[
        pos("cls", Ty::Any),
        pos("v_field", Ty::Any),
        pos("expr", Ty::Any),
    ],
    Ty::Any,
    liederivative_dunder_new,
)
.staticmethod()
.borrow_objects();
pub static LIEDERIVATIVE_DUNDER_CALL: Op = Op::method(
    "LieDerivative.__call__",
    "sympy.diffgeom.diffgeom.LieDerivative.__call__",
    "LieDerivative",
    &[pos("self", Ty::Any), varargs("args", Ty::Any)],
    Ty::Any,
    liederivative_dunder_call,
)
.borrow_objects();
fn liederivative_dunder_new(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = a.value(1);
    let expr = a.value(2);
    let order = orders::call(c, false, vec![expr.clone()])?;
    if !commutator::vector(c, &v)? {
        return Err(Error::InvalidArgument("Lie derivatives are defined only with respect to vector fields. The supplied argument was not a vector field.".into()).into());
    }
    if c.truthy(&c.host.rich_compare(">", &order, &Value::int(0))?)? {
        let owner = model::make(
            c,
            Role::LieDerivative,
            a.value(0),
            vec![v.clone(), expr.clone()],
        )?;
        attr::set(c, &owner, "_v_field", v)?;
        attr::set(c, &owner, "_expr", expr)?;
        return Ok(owner);
    }
    if !commutator::atoms(c, &expr, Role::BaseVectorField, "BaseVectorField")?.is_empty() {
        model::construct(c, "Commutator", vec![v, expr])
    } else {
        tensor::rcall(c, v, vec![expr])
    }
}
/// PRIVATE_FUNCTIONS: captured Add/Mul or their shared Rust algebra default.
pub fn nary(
    c: &Ctx<'_>,
    function: Option<Value>,
    product: bool,
    args: Vec<Value>,
) -> Result<Value> {
    if let Some(function) = function {
        return c.host.call_object(&function, args);
    }
    let values = args
        .iter()
        .map(|v| model::node(c, v))
        .collect::<Result<Vec<_>>>()?;
    Ok(Value::Expr(if product {
        c.core.mul(values)?
    } else {
        c.core.add(values)?
    }))
}
/// PRIVATE_FUNCTIONS: capture a module callable before evaluating its arguments.
pub fn capture(c: &Ctx<'_>, name: &str) -> Result<Option<Value>> {
    if c.host.exports_containers() {
        Ok(Some(c.host.module_value(
            model::MODULE,
            name,
            Value::None,
        )?))
    } else {
        Ok(None)
    }
}
fn liederivative_dunder_call(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let v = attr::get(c, &a.value(0), "v_field")?;
    let expr = attr::get(c, &a.value(0), "expr")?;
    let at_arguments = commutator::call(c, &expr, a.varargs.clone())?;
    let lead = commutator::call(c, &v, vec![at_arguments])?;
    let add = capture(c, "Add")?;
    let mut rest = Vec::new();
    for i in 0..a.varargs.len() {
        let mul = capture(c, "Mul")?;
        let commutator = model::construct(c, "Commutator", vec![v.clone(), a.varargs[i].clone()])?;
        let mut args = a.varargs.clone();
        args[i] = commutator;
        rest.push(nary(c, mul, true, args)?);
    }
    let rest = nary(c, add, false, rest)?;
    crate::raw_ops::binary(c, Arith::Sub, &lead, &rest)
}
crate::register_ops! { LIEDERIVATIVE_DUNDER_NEW, LIEDERIVATIVE_DUNDER_CALL }
