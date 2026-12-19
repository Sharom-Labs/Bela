//! Assumptions CNF materialization and its form-preserving Boolean projection.
#[allow(unused_imports)]
use bela_assumptions::prelude::*;

use crate::object::{attr, base, iter, set};
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};

pub const HOME: &str = "sympy.assumptions.cnf";

pub static CNF_TO_CNF: Op = Op::method(
    "CNF.to_CNF",
    "sympy.assumptions.cnf.CNF.to_CNF",
    "CNF",
    &[pos("cls", Ty::Any), pos("expr", Ty::Any)],
    Ty::Any,
    to_cnf,
)
.classmethod()
.borrow_objects();
pub static CNF_CNF_TO_CNF: Op = Op::method(
    "CNF.CNF_to_cnf",
    "sympy.assumptions.cnf.CNF.CNF_to_cnf",
    "CNF",
    &[pos("cls", Ty::Any), pos("cnf", Ty::Any)],
    Ty::Any,
    to_boolean,
)
.classmethod()
.borrow_objects();

pub fn to_cnf(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let constructor = base::global_value(
        c,
        HOME,
        "CNF",
        Value::ClassIdentity(super::cnf_object::CNF.identity()),
    )?;
    let value = base::call_global(c, HOME, "sympify", vec![a.value(1)], vec![], |c, values| {
        c.host
            .call_operation(c, crate::ops::n11_assumptions_calls::sympify(), values)
    })?;
    let expression = c.sympify_expr(&value)?;
    // The public Literal CNF preserves Boolean constants as atoms. The
    // engine's solving CNF instead simplifies True to no clauses and False
    // to an empty clause; those differ observably when encoded for SAT.
    let clauses = if matches!(
        expression.node(),
        bela_core::Node::Special(bela_core::Special::True | bela_core::Special::False)
    ) {
        std::collections::BTreeSet::from([std::collections::BTreeSet::from([(expression, false)])])
    } else {
        c.core.assume_cnf(&expression)?.clauses
    };
    let mut result = Vec::new();
    for clause in clauses {
        let mut literals = Vec::new();
        for (literal, negated) in clause {
            let constructor = base::global_value(
                c,
                HOME,
                "Literal",
                Value::ClassIdentity(super::literal_object::LITERAL.identity()),
            )?;
            literals.push(base::construct(
                c,
                &constructor,
                vec![Value::Expr(literal), Value::Bool(negated)],
                vec![],
            )?);
        }
        result.push(Value::Shared(
            set::from_items(c, set::Flavor::FrozenSet, literals)?.object(),
        ));
    }
    let clauses = Value::Shared(set::from_items(c, set::Flavor::Set, result)?.object());
    base::construct(c, &constructor, vec![clauses], vec![])
}
pub fn boolean_function(c: &Ctx<'_>, name: &'static str) -> Result<Value> {
    base::global_value(c, HOME, name, Value::Builtin(name))
}
pub fn invoke(c: &Ctx<'_>, function: &Value, args: Vec<Value>) -> Result<Value> {
    if let Value::Builtin(name @ ("And" | "Or" | "Not")) = function {
        let expressions = args
            .iter()
            .map(|value| c.sympify_expr(value))
            .collect::<Result<Vec<_>>>()?;
        return Ok(Value::Expr(if *name == "Not" {
            c.core.not(&expressions[0])?
        } else {
            c.core.and_or(*name == "And", expressions)?
        }));
    }
    base::construct(c, function, args, vec![])
}
pub fn to_boolean(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let and = boolean_function(c, "And")?;
    let clauses = attr::get(c, &a.value(1), "clauses")?;
    let iterator = iter::of(c, &clauses)?;
    let mut result = Vec::new();
    while let Some(clause) = c.host.next_object(&iterator)? {
        let or = boolean_function(c, "Or")?;
        let iterator = iter::of(c, &clause)?;
        let mut literals = Vec::new();
        while let Some(literal) = c.host.next_object(&iterator)? {
            let negated = c.truthy(&attr::get(c, &literal, "is_Not")?)?;
            let value = if negated {
                let not = boolean_function(c, "Not")?;
                let value = attr::get(c, &literal, "lit")?;
                invoke(c, &not, vec![value])?
            } else {
                attr::get(c, &literal, "lit")?
            };
            literals.push(value);
        }
        result.push(invoke(c, &or, literals)?);
    }
    invoke(c, &and, result)
}

crate::register_ops! { CNF_TO_CNF, CNF_CNF_TO_CNF, }
