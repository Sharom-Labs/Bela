//! Linear substitutions of discrete summation and product indices.

use crate::object::{attr, iter, slot};
use crate::op::{Lit, Op, Ty, opt, pos};
use crate::{Args, Arith, Ctx, NativeError, Result, Value, raw_ops};
use bela_core::{Compound, Error, Node};

pub static EXPRWITHINTLIMITS_CHANGE_INDEX: Op = Op::method(
    "ExprWithIntLimits.change_index",
    "sympy.concrete.expr_with_intlimits.ExprWithIntLimits.change_index",
    "ExprWithIntLimits",
    &[
        pos("self", Ty::Any),
        pos("var", Ty::Any),
        pos("trafo", Ty::Any),
        opt("newvar", Ty::Any, Lit::None),
    ],
    Ty::Any,
    change_index,
)
.borrow_objects();

pub fn change_index(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let value = a.value(0);
    let variable = a.value(1);
    let transformation = a.value(2);
    let new_variable = a.value(3);
    let new_variable = if new_variable.is_none() || c.host.same_object(&new_variable, &Value::None)
    {
        variable.clone()
    } else {
        new_variable
    };
    let one = Value::Expr(c.core.integer(1));
    let negative_one = Value::Expr(c.core.integer(-1));
    let mut coefficients = None;
    let mut limits = Vec::new();
    for limit in iter::items(c, &super::limit_reversal::field(c, &value, "limits")?)? {
        if c.host
            .eq(&slot::get_item(c, &limit, &Value::int(0))?, &variable)?
        {
            let polynomial =
                if !c.host.exports_containers() && matches!(transformation, Value::Expr(_)) {
                    c.host.call_operation(
                        c,
                        &super::core_poly4::EXPR_AS_POLY,
                        vec![transformation.clone(), variable.clone()],
                    )?
                } else {
                    attr::call(c, &transformation, "as_poly", vec![variable.clone()])?
                };
            let degree = attr::call(c, &polynomial, "degree", vec![])?;
            if c.truthy(&c.host.rich_compare("!=", &degree, &Value::int(1))?)? {
                return Err(
                    Error::InvalidArgument("Index transformation is not linear".into()).into(),
                );
            }
            let alpha = attr::call(c, &polynomial, "coeff_monomial", vec![variable.clone()])?;
            let beta = attr::call(c, &polynomial, "coeff_monomial", vec![one.clone()])?;
            let reverse = if c.truthy(&attr::get(c, &alpha, "is_number")?)? {
                if c.host.eq(&alpha, &one)? {
                    false
                } else if c.host.eq(&alpha, &negative_one)? {
                    true
                } else {
                    return Err(Error::InvalidArgument(
                        "Linear transformation results in non-linear summation stepsize".into(),
                    )
                    .into());
                }
            } else {
                true
            };
            let positions = if reverse { [2, 1] } else { [1, 2] };
            let mut new_limit = vec![new_variable.clone()];
            for position in positions {
                let bound = slot::get_item(c, &limit, &Value::int(position))?;
                let product = raw_ops::binary(c, Arith::Mul, &alpha, &bound)?;
                new_limit.push(raw_ops::binary(c, Arith::Add, &product, &beta)?);
            }
            limits.push(Value::Tuple(new_limit));
            coefficients = Some((alpha, beta));
        } else {
            limits.push(limit);
        }
    }
    let function = super::limit_reversal::field(c, &value, "function")?;
    let subs = attr::get(c, &function, "subs")?;
    let Some((alpha, beta)) = coefficients else {
        return Err(NativeError::raised(
            c,
            "builtins",
            "UnboundLocalError",
            vec![Value::str(
                "cannot access local variable 'beta' where it is not associated with a value",
            )],
        ));
    };
    let numerator = raw_ops::binary(c, Arith::Sub, &variable, &beta)?;
    let inverse = c.host.div(c.core, &numerator, &alpha)?;
    let function = c.call_value(&subs, vec![variable.clone(), inverse])?;
    let function = attr::call(c, &function, "subs", vec![variable, new_variable])?;
    if !c.host.exports_containers()
        && let Value::Expr(expr) = &value
    {
        let Node::Compound(
            kind @ (Compound::Sum
            | Compound::Product
            | Compound::Integral
            | Compound::NonElementaryIntegral),
            _,
        ) = expr.node()
        else {
            return Err(Error::Type("expected an expression with limits".into()).into());
        };
        let function = c.sympify_expr(&function)?;
        let limits = limits
            .iter()
            .map(|limit| c.sympify_expr(limit))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(c.core.limits_new_evaluate(
            *kind,
            &function,
            &limits,
            1,
            bela_core::parameters::evaluate(),
        )?));
    }
    let factory = attr::get(c, &value, "func")?;
    let mut args = vec![function];
    args.extend(limits);
    c.call_value(&factory, args)
}

crate::register_ops! { EXPRWITHINTLIMITS_CHANGE_INDEX, }
