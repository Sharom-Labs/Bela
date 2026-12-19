//! Source tensor-order classification, preserving live recursive helpers.
use super::diffgeom21_model as model;
use crate::bind::Args;
use crate::object::{attr, base, iter, set};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Arith, Ctx, Result, Value};
use bela_core::Error;

pub static CONTRAVARIANT_ORDER: Op = Op::function(
    "contravariant_order",
    "sympy.diffgeom.diffgeom.contravariant_order",
    &[
        pos("expr", Ty::Any),
        opt("_strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    contravariant_order,
)
.borrow_objects();
pub static COVARIANT_ORDER: Op = Op::function(
    "covariant_order",
    "sympy.diffgeom.diffgeom.covariant_order",
    &[
        pos("expr", Ty::Any),
        opt("_strict", Ty::Any, Lit::Bool(false)),
    ],
    Ty::Any,
    covariant_order,
)
.borrow_objects();
fn contravariant_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    order(c, &a.value(0), &a.value(1), true)
}
fn covariant_order(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    order(c, &a.value(0), &a.value(1), false)
}

pub fn call(c: &Ctx<'_>, contra: bool, args: Vec<Value>) -> Result<Value> {
    let op = if contra {
        &CONTRAVARIANT_ORDER
    } else {
        &COVARIANT_ORDER
    };
    base::call_helper(c, model::MODULE, op.name, args, |c, args| {
        c.host.call_operation(c, op, args)
    })
}
fn is(c: &Ctx<'_>, value: &Value, name: &str) -> Result<bool> {
    if !c.host.exports_containers() {
        let node = crate::object::instance::basic(value)
            .map(|(_, node)| node)
            .or(c.host.basic_expr(value)?);
        if let Some(node) = node {
            use bela_core::Node;
            use bela_diffgeom::Role;
            return Ok(match name {
                "Add" => matches!(node.node(), Node::Add(_)),
                "Mul" => matches!(node.node(), Node::Mul(_)),
                "Pow" => matches!(node.node(), Node::Pow(_)),
                "BaseScalarField" => model::role(&node) == Some(Role::BaseScalarField),
                "BaseVectorField" => model::role(&node) == Some(Role::BaseVectorField),
                "Differential" => model::role(&node) == Some(Role::Differential),
                "TensorProduct" => matches!(
                    model::role(&node),
                    Some(Role::TensorProduct | Role::WedgeProduct)
                ),
                _ => false,
            });
        }
    }
    let default = match name {
        "BaseScalarField" | "BaseVectorField" | "Differential" | "TensorProduct" => {
            model::resolve(c, name)?
        }
        _ => c
            .host
            .module_value(model::MODULE, name, Value::Class(name.into()))?,
    };
    c.host.instance_of(value, &default)
}
fn args(c: &Ctx<'_>, value: &Value) -> Result<Vec<Value>> {
    iter::items(c, &attr::get(c, value, "args")?)
}
fn fail(message: &str) -> Result<Value> {
    Err(Error::InvalidArgument(format!("Misformed expression containing {message}.")).into())
}
fn order(c: &Ctx<'_>, value: &Value, strict: &Value, contra: bool) -> Result<Value> {
    c.host.check_runtime_signals()?;
    if is(c, value, "Add")? {
        let mut orders = Vec::new();
        for arg in args(c, value)? {
            orders.push(call(c, contra, vec![arg])?);
        }
        let unique = set::from_items(c, set::Flavor::Set, orders.clone())?;
        if set::len(c, &unique)? != 1 {
            return fail(if contra {
                "contravariant fields of varying order"
            } else {
                "form fields of varying order"
            });
        }
        return orders
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()).into());
    }
    if is(c, value, "Mul")? {
        let mut nonzero = Vec::new();
        for arg in args(c, value)? {
            let order = call(c, contra, vec![arg])?;
            if c.truthy(&c.host.rich_compare("!=", &order, &Value::int(0))?)? {
                nonzero.push(order);
            }
        }
        if nonzero.len() > 1 {
            return fail(if contra {
                "multiplication between vectors"
            } else {
                "multiplication between forms"
            });
        }
        return Ok(nonzero.into_iter().next().unwrap_or_else(|| Value::int(0)));
    }
    if is(c, value, "Pow")? {
        // Source deliberately uses covariant_order for BOTH power checks,
        // including contravariant_order; do not 'correct' that asymmetry.
        let base = attr::get(c, value, "base")?;
        if c.truthy(&call(c, false, vec![base])?)? {
            return fail(if contra {
                "a power of a vector"
            } else {
                "a power of a form"
            });
        }
        let exponent = attr::get(c, value, "exp")?;
        if c.truthy(&call(c, false, vec![exponent])?)? {
            return fail(if contra {
                "a power of a vector"
            } else {
                "a power of a form"
            });
        }
        return Ok(Value::int(0));
    }
    if contra && is(c, value, "BaseVectorField")? {
        return Ok(Value::int(1));
    }
    if !contra && is(c, value, "Differential")? {
        let result = call(c, false, args(c, value)?)?;
        return crate::raw_ops::binary(c, Arith::Add, &result, &Value::int(1));
    }
    if is(c, value, "TensorProduct")? {
        let mut total = Value::int(0);
        for arg in args(c, value)? {
            total = crate::raw_ops::binary(c, Arith::Add, &total, &call(c, contra, vec![arg])?)?;
        }
        return Ok(total);
    }
    if !c.truthy(strict)? {
        return Ok(Value::int(0));
    }
    let atoms = if !c.host.exports_containers() {
        if let Some((_, node)) = crate::object::instance::basic(value) {
            c.host.call_operation(
                c,
                &super::basic::ATOMS,
                vec![
                    Value::Expr(node),
                    Value::ClassIdentity(model::BASESCALARFIELD.identity()),
                ],
            )?
        } else {
            let scalar = model::resolve(c, "BaseScalarField")?;
            attr::call(c, value, "atoms", vec![scalar])?
        }
    } else {
        let scalar = model::resolve(c, "BaseScalarField")?;
        attr::call(c, value, "atoms", vec![scalar])?
    };
    Ok(Value::int(if c.truthy(&atoms)? { 0 } else { -1 }))
}
crate::register_ops! { CONTRAVARIANT_ORDER, COVARIANT_ORDER }
