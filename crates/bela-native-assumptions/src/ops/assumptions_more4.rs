//! Query combiners over the shared ask and SAT operations.
use crate::{
    Value,
    bind::{Args, bind},
    context::Ctx,
    error::Result,
    op::{Kind, Op, Param, Ty, pos, varargs},
};
fn combine(c: &Ctx<'_>, a: &Args) -> Result<Value> {
    let any = a.op.name == "ask_any";
    let mut unknown = false;
    let op = &super::assumptions::ASK;
    for query in &a.varargs {
        let v = op.run(
            c,
            &bind::<String>(op, vec![query.clone(), a.value(1)], vec![])?,
        )?;
        match v {
            Value::Bool(b) if b == any => return Ok(Value::Bool(any)),
            Value::Bool(_) => {}
            _ => unknown = true,
        }
    }
    Ok(if unknown {
        Value::None
    } else {
        Value::Bool(!any)
    })
}
const QUERIES: &[Param] = &[
    varargs("queries", Ty::Any),
    Param {
        name: "assumptions",
        ty: Ty::Any,
        kind: Kind::KeywordOnly,
        default: None,
    },
];
pub static ASK_ALL: Op = Op::function(
    "ask_all",
    "sympy.assumptions.handlers.common.ask_all",
    QUERIES,
    Ty::Any,
    combine,
);
pub static ASK_ANY: Op = Op::function(
    "ask_any",
    "sympy.assumptions.handlers.common.ask_any",
    QUERIES,
    Ty::Any,
    combine,
);
pub static FULL_INFERENCE: Op = Op::function(
    "ask_full_inference",
    "sympy.assumptions.facts.ask_full_inference",
    &[
        pos("proposition", Ty::Any),
        pos("assumptions", Ty::Any),
        pos("known_facts_cnf", Ty::Any),
    ],
    Ty::Any,
    |c, a| {
        let p = c.sympify_expr(&a.value(0))?;
        let asm = c.sympify_expr(&a.value(1))?;
        let facts = c.sympify_expr(&a.value(2))?;
        let op = &super::logic_sat::SATISFIABLE;
        for result in [false, true] {
            let term = if result { c.core.not(&p)? } else { p.clone() };
            let e = c
                .core
                .and_or(true, vec![facts.clone(), asm.clone(), term])?;
            let sat = op.run(c, &bind::<String>(op, vec![Value::Expr(e)], vec![])?)?;
            if !c.truthy(&sat)? {
                return Ok(Value::Bool(result));
            }
        }
        Ok(Value::None)
    },
);
