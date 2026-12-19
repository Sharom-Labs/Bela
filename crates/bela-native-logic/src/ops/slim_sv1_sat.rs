//! SV1: CNF transport and lazy integer SAT models over shared native values.
use crate::object::iter;
use crate::op::{Op, Ty, pos};
use crate::{Args, Ctx, Result, Value};
use bela_assumptions::cnf::Cnf;
use bela_core::Error;
use bela_logic::prelude::*;
use bela_logic::sat::dpll2::SatSolver;

fn clauses(c: &Ctx<'_>, value: &Value) -> Result<Cnf> {
    let mut result = Cnf::default();
    for clause in iter::items(c, value)? {
        let mut literals = std::collections::BTreeSet::new();
        for literal in iter::items(c, &clause)? {
            let pair = iter::items(c, &literal)?;
            if pair.len() != 2 {
                return Err(Error::InvalidArgument("expected a literal pair".into()).into());
            }
            literals.insert((c.convert(&pair[0])?, c.truthy(&pair[1])?));
        }
        result.clauses.insert(literals);
    }
    Ok(result)
}

fn compose(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let op = c.string(&a.value(0), "op")?;
    let inputs = iter::items(c, &a.value(1))?
        .iter().map(|value| clauses(c, value)).collect::<Result<Vec<_>>>()?;
    let result = bela_assumptions::slim_sv1_cnf::compose(&op, &inputs)?;
    Ok(Value::List(result.clauses.into_iter().map(|clause| {
        Value::List(clause.into_iter().map(|(literal, negated)| {
            Value::Tuple(vec![Value::Expr(literal), Value::Bool(negated)])
        }).collect())
    }).collect()))
}

fn integer_models(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let mut clauses = Vec::new();
    for clause in iter::items(c, &a.value(0))? {
        let row = iter::items(c, &clause)?.iter()
            .map(|value| c.index(value, "literal")).collect::<Result<Vec<_>>>()?;
        clauses.push(row);
    }
    let variables = usize::try_from(a.int(c, 1)?)
        .map_err(|_| Error::Overflow("can't convert negative int to unsigned".into()))?;
    let mut solver = SatSolver::new(clauses, variables, None);
    // No detached region: the old PySatModels.__next__ retained the GIL.
    // The native iterator's cell owns the solver, so C observes the same
    // laziness and independent iterator states as Python.
    Ok(Value::iter(move || {
        Ok(solver.next_model().map(|model| {
            Value::List(model.into_iter().map(Value::int).collect())
        }))
    }))
}

pub static CNF_COMPOSE: Op = Op::function(
    "slim_sv1_cnf_compose", "sympy_bela._runtime.slim_sv1_cnf_compose",
    &[pos("op", Ty::Str), pos("cnfs", Ty::Any)], Ty::Any, compose,
);
pub static CNF_CLAUSES: Op = Op::function(
    "slim_sv1_cnf_clauses", "sympy_bela._runtime.slim_sv1_cnf_clauses",
    &[pos("expr", Ty::Basic)], Ty::Any,
    |c, a| {
        let (atoms, clauses) = c.core.cnf_clauses(&a.expr(c, 0)?)?;
        Ok(Value::Tuple(vec![
            Value::List(atoms.into_iter().map(Value::Expr).collect()),
            Value::List(clauses.into_iter().map(|clause| {
                Value::List(clause.into_iter().map(Value::int).collect())
            }).collect()),
        ]))
    },
);
pub static SAT_MODELS: Op = Op::function(
    "slim_sv1_sat_models", "sympy_bela._runtime.slim_sv1_sat_models",
    &[pos("clauses", Ty::Any), pos("nvars", Ty::Int)], Ty::Any, integer_models,
);

crate::register_ops! { CNF_COMPOSE, CNF_CLAUSES, SAT_MODELS, }
