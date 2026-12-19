//! Native KB/PropKB identity and protocols, using existing CNF/SAT kernels.
use crate::objects::geometry_methods::{D, bind_method, p};
use crate::objects::{KnowledgeBaseValue, Value, to_expr};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Compound, Context, Error, Expr, Node, Result};
use std::sync::{Arc, Mutex};
#[allow(unused_imports)]
use bela_logic::prelude::*;

fn sentence(c: &Context, value: &Value) -> Result<Vec<Option<Expr>>> {
    if matches!(value, Value::List(_)) {
        return Err(Error::Type(
            if crate::cpython::minor() >= 14 {
                "cannot use 'list' as a set element (unhashable type: 'list')"
            } else {
                "unhashable type: 'list'"
            }
            .into(),
        ));
    }
    let Some(expr) = to_expr(c, value)? else {
        return Ok(vec![None]);
    };
    let cnf = c.to_cnf(&expr, false, false)?;
    Ok(if matches!(cnf.node(), Node::Compound(Compound::And, _)) {
        cnf.args().iter().cloned().map(Some).collect()
    } else {
        vec![Some(cnf)]
    })
}
fn update(c: &Context, kb: &KnowledgeBaseValue, value: &Value, retract: bool) -> Result<Value> {
    if !kb.propositional {
        return Err(Error::NotImplemented(String::new()));
    }
    let terms = sentence(c, value)?;
    let mut clauses = kb.lock()?;
    for term in terms {
        if retract {
            clauses.retain(|e| e != &term);
        } else if !clauses.contains(&term) {
            clauses.push(term);
        }
    }
    Ok(Value::None)
}
fn clauses(kb: &KnowledgeBaseValue) -> Result<Value> {
    let snapshot = kb.lock()?.clone();
    let mut expressions: Vec<_> = snapshot.iter().flatten().cloned().collect();
    crate::order::ordered(&mut expressions);
    let mut values: Vec<_> = expressions.iter().cloned().map(Value::expression).collect();
    if snapshot.contains(&None) {
        // None has one node and a class key before all symbolic classes.
        let index = expressions
            .iter()
            .position(|e| crate::order::node_count(e) >= 1.0)
            .unwrap_or(values.len());
        values.insert(index, Value::None);
    }
    Ok(Value::List(values))
}
pub(in crate::objects) fn call(
    c: &Context,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Option<Value>> {
    if !matches!(name, "KB" | "PropKB") {
        return Ok(None);
    }
    let args = bind_method(c, "KB.__init__", &[p("sentence", D::None)], args, kw)?;
    let kb = Arc::new(KnowledgeBaseValue {
        owner: c.zero(),
        propositional: name == "PropKB",
        clauses: Mutex::new(Vec::new()),
    });
    if crate::objects::sat::truth(&args[0])? {
        update(c, &kb, &args[0], false)?;
    }
    Ok(Some(Value::KnowledgeBase(kb)))
}
pub(in crate::objects) fn method(
    c: &Context,
    kb: &KnowledgeBaseValue,
    name: &str,
    args: &[Value],
    kw: &[(String, Value)],
) -> Result<Value> {
    if name == "clauses" {
        if !args.is_empty() || !kw.is_empty() {
            return Err(Error::Type("'list' object is not callable".into()));
        }
        return clauses(kb);
    }
    let (display, param) = match (kb.propositional, name) {
        (true, "tell") => ("PropKB.tell", "sentence"),
        (false, "tell") => ("KB.tell", "sentence"),
        (true, "retract") => ("PropKB.retract", "sentence"),
        (false, "retract") => ("KB.retract", "sentence"),
        (true, "ask") => ("PropKB.ask", "query"),
        (false, "ask") => ("KB.ask", "query"),
        _ => {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute '{name}'",
                if kb.propositional { "PropKB" } else { "KB" }
            )));
        }
    };
    let args = bind_method(c, display, &[p(param, D::Required)], args, kw)?;
    if name != "ask" {
        return update(c, kb, &args[0], name == "retract");
    }
    if !kb.propositional {
        return Err(Error::NotImplemented(String::new()));
    }
    let snapshot = kb.lock()?.clone();
    let query = to_expr(c, &args[0])?
        .ok_or_else(|| Error::Attribute("'NoneType' object has no attribute 'is_Not'".into()))?;
    let negated = c.not(&query)?;
    let mut formulas: Vec<_> = snapshot
        .into_iter()
        .map(|e| e.ok_or_else(|| Error::Sympify("SympifyError: None".into())))
        .collect::<Result<_>>()?;
    formulas.push(negated);
    let conjunction = c.and_or(true, formulas)?;
    let has_model = matches!(
        crate::inference_sat::Models::new(c, &conjunction, false)?.next_model(),
        Some(Some(_))
    );
    Ok(Value::Bool(!has_model))
}
