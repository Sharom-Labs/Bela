//! Arithmetic between polynomials stays polynomial (and expanded); mixing in
//! anything that is not a polynomial in the variables gives a plain
//! expression, the one ordinary expression arithmetic builds.
use std::sync::Arc;

use bela_core::Expr;

use super::ring::Floor;
use super::view::{self, Polynomial, obstacle};
use crate::payload::{Attempt, BinaryOp, OperandSide, Payload, UnaryOp};
use crate::{Ctx, Result, Value};

/// An operand: its expression, and its variables and floor if it is a view.
pub(super) struct Operand {
    pub expression: Expr,
    pub view: Option<(Arc<[Expr]>, Floor)>,
}

pub(super) fn operand(c: &Ctx<'_>, value: &Value) -> Result<Option<Operand>> {
    if let Some(p) = view::get(value) {
        return Ok(Some(Operand {
            expression: p.expression.clone(),
            view: Some((p.variables.clone(), p.floor)),
        }));
    }
    Ok(view::expression_of(c, value)?.map(|expression| Operand {
        expression,
        view: None,
    }))
}

/// The variables of `left` followed by those of `right` it lacks.
pub(super) fn union(left: &[Expr], right: &[Expr]) -> Arc<[Expr]> {
    let mut out = left.to_vec();
    out.extend(right.iter().filter(|v| !left.contains(v)).cloned());
    out.into()
}

/// The common variables and floor of `this` with another operand, or `None`
/// if the operand is not a polynomial in this view's variables.
pub(super) fn common(
    this: &Polynomial,
    other: &Operand,
    side: OperandSide,
) -> Option<(Arc<[Expr]>, Floor)> {
    match &other.view {
        Some((vars, floor)) => Some((
            match side {
                OperandSide::Left => union(&this.variables, vars),
                OperandSide::Right => union(vars, &this.variables),
            },
            this.floor.join(*floor),
        )),
        None if obstacle(&other.expression, &this.variables).is_none() => {
            Some((this.variables.clone(), this.floor))
        }
        None => None,
    }
}

fn wrap(c: &Ctx<'_>, expression: Expr, variables: Arc<[Expr]>, floor: Floor) -> Result<Value> {
    view::make(c.core, expression, variables, floor)
}

pub(super) fn binary(
    p: &Payload,
    c: &Ctx<'_>,
    other: &Value,
    op: BinaryOp,
    side: OperandSide,
) -> Result<Attempt<Value>> {
    let this = view::POLYNOMIAL.borrow(p).expect("polynomial descriptor");
    let Some(other) = operand(c, other)? else {
        return Ok(Attempt::Declined);
    };
    let (a, b) = match side {
        OperandSide::Left => (&this.expression, &other.expression),
        OperandSide::Right => (&other.expression, &this.expression),
    };
    let cx = c.core;
    let polynomial_operands = common(this, &other, side);
    let (vars, floor) = polynomial_operands
        .clone()
        .unwrap_or_else(|| (this.variables.clone(), this.floor));
    let result = match op {
        BinaryOp::Add => cx.add([a.clone(), b.clone()])?,
        BinaryOp::Sub => cx.sub(a, b)?,
        BinaryOp::Mul => cx.mul([a.clone(), b.clone()])?,
        BinaryOp::TrueDiv => {
            // Division by a constant widens the ring as Python's / does.
            let e = cx.div(a, b)?;
            return Ok(Attempt::Handled(wrap(
                c,
                e,
                vars,
                floor.join(Floor::Rationals),
            )?));
        }
        BinaryOp::Pow => {
            let e = cx.pow(a, b)?;
            return Ok(Attempt::Handled(wrap(
                c,
                e,
                this.variables.clone(),
                this.floor,
            )?));
        }
        BinaryOp::FloorDiv | BinaryOp::Mod => {
            if polynomial_operands.is_none() {
                return Ok(Attempt::Declined);
            }
            let (dividend, divisor) = match side {
                OperandSide::Left => (this.expression.clone(), other.expression.clone()),
                OperandSide::Right => (other.expression.clone(), this.expression.clone()),
            };
            let (q, r) = super::division::divide(c, &dividend, &divisor, &vars, floor)?;
            return Ok(Attempt::Handled(if matches!(op, BinaryOp::FloorDiv) {
                q
            } else {
                r
            }));
        }
        _ => return Ok(Attempt::Declined),
    };
    Ok(Attempt::Handled(match polynomial_operands {
        Some(_) => wrap(c, result, vars, floor)?,
        None => Value::Expr(result),
    }))
}

pub(super) fn unary(p: &Payload, c: &Ctx<'_>, op: UnaryOp) -> Result<Attempt<Value>> {
    let this = view::POLYNOMIAL.borrow(p).expect("polynomial descriptor");
    Ok(match op {
        UnaryOp::Neg => Attempt::Handled(this.same_variables(
            c.core,
            c.core.neg(&this.expression)?,
            this.floor,
        )?),
        UnaryOp::Pos => Attempt::Handled(Value::Payload(p.clone())),
        _ => Attempt::Declined,
    })
}
