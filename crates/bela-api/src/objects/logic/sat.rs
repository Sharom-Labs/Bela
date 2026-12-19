//! Typed SAT models and lazy native generator transport.
use crate::inference_sat::{Model, Models};
use crate::objects::geometry_methods::{D, bind_function, p};
use crate::objects::{Value, indexing, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Context, Error, Node, Result};
use std::sync::{Arc, Mutex};
#[allow(unused_imports)]
use bela_logic::prelude::*;

pub(in crate::objects) fn truth(value: &Value) -> Result<bool> {
    crate::objects::truth::truth(value)
}
pub(in crate::objects) fn model(value: Option<Model>) -> Value {
    match value {
        None => Value::Bool(false),
        Some(pairs) => Value::Dict(
            pairs
                .into_iter()
                .map(|(e, b)| {
                    (
                        if matches!(e.node(), Node::Special(crate::Special::True)) {
                            Value::Bool(true)
                        } else {
                            Value::expression(e)
                        },
                        Value::Bool(b),
                    )
                })
                .collect(),
        ),
    }
}
pub(in crate::objects) fn call(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if name != "satisfiable" {
        return Ok(None);
    }
    let args = bind_function(
        c,
        "satisfiable",
        &[
            p("expr", D::Required),
            p("algorithm", D::None),
            p("all_models", D::Bool(false)),
            p("minimal", D::Bool(false)),
            p("use_lra_theory", D::Bool(false)),
        ],
        args,
        kw,
    )?;
    let lra = truth(&args[4])?;
    let algorithm = match &args[1] {
        Value::None => "dpll2",
        Value::Str(s) => s.as_str(),
        _ => "",
    };
    if lra && !matches!(&args[1], Value::None) && algorithm != "dpll2" {
        let label = match &args[1] {
            Value::Str(s) => s.clone(),
            value => indexing::repr(value)?,
        };
        return Err(Error::InvalidArgument(format!(
            "Currently only dpll2 can handle using lra theory. {label} is not handled."
        )));
    }
    if algorithm == "pycosat" {
        return Err(Error::Import("pycosat module is not present".into()));
    }
    if !matches!(algorithm, "dpll" | "dpll2" | "minisat22" | "z3") {
        return Err(Error::NotImplemented(String::new()));
    }
    let expr = to_expr(c, &args[0])?.ok_or_else(|| Error::Sympify("SympifyError: None".into()))?;
    if algorithm == "dpll" {
        return c.dpll_satisfiable(&expr).map(model).map(Some);
    }
    let all = truth(&args[2])?;
    let mut models = Models::new(c, &expr, lra)?;
    if !all {
        return Ok(Some(model(
            models.next_model().expect("SAT yields a model or False"),
        )));
    }
    let iterator = Value::iterator(Value::None, "generator", c.zero(), None);
    if let Value::Iterator(value) = &iterator {
        value.lock()?.sat_models = Some(Arc::new(Mutex::new(models)));
    }
    Ok(Some(iterator))
}
