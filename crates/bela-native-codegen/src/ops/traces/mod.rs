//! Portable native trace packets: one codec and argument table for Python/C.
use crate::op::{Lit, Op, Ty, kwonly, pos};
use crate::{Ctx, Result, Value};
use std::{collections::HashMap, sync::Arc};
use bela_core::{Error, Expr};
use bela_result_traces::{Condition, SCHEMA, Step, Trace, check};
fn bad() -> crate::NativeError {
    Error::InvalidArgument("invalid version-1 trace packet".into()).into()
}
fn dict(fields: Vec<(&str, Value)>) -> Value {
    Value::Dict(
        fields
            .into_iter()
            .map(|(k, v)| (Value::str(k), v))
            .collect(),
    )
}
fn text(c: &Ctx<'_>, v: &Value) -> Result<String> {
    c.string(v, "trace text")
}
fn field(c: &Ctx<'_>, v: &Value, key: &str) -> Result<Value> {
    let fields = match c.items(v)? {
        Some(crate::Items::Mapping(fields)) => fields,
        _ => {
            return Err(Error::InvalidArgument(format!(
                "expected trace mapping for {key}, got {}",
                c.host.type_name(v)
            ))
            .into());
        }
    };
    fields
        .into_iter()
        .find_map(|(k, v)| {
            if c.string(&k, "trace key").ok().as_deref() == Some(key) {
                Some(v)
            } else {
                None
            }
        })
        .ok_or_else(bad)
}
fn list(c: &Ctx<'_>, v: &Value) -> Result<Vec<Value>> {
    match c.items(v)? {
        Some(crate::Items::Sequence(values)) => Ok(values),
        _ => Err(bad()),
    }
}
fn expression(c: &Ctx<'_>, v: &Value) -> Result<Expr> {
    c.convert(v)
}
fn encode(t: Trace) -> Value {
    let json = t.json();
    // Trace nodes stay alive until both views are rendered. Key by node
    // identity: equal expressions can have distinct presentation details.
    let mut displays = HashMap::<usize, Arc<str>>::new();
    let mut render = |expr: &Expr| {
        displays
            .entry(expr.id())
            .or_insert_with(|| Arc::from(expr.to_string()))
            .clone()
    };
    let readable = t.text_with(&mut render);
    let steps = t
        .steps
        .iter()
        .enumerate()
        .map(|(id, s)| {
            dict(vec![
                ("id", Value::int(id as i64)),
                ("rule", Value::str(&s.rule)),
                ("pass", Value::str(&s.pass)),
                ("before", Value::Expr(s.before.clone())),
                ("after", Value::Expr(s.after.clone())),
                ("before_text", Value::Str(render(&s.before))),
                ("after_text", Value::Str(render(&s.after))),
                (
                    "justification",
                    Value::str("implementation-contract; symbolic obligations unproved"),
                ),
                ("scope", Value::str("local-equality-candidate")),
                (
                    "parameters",
                    Value::Dict(
                        s.parameters
                            .iter()
                            .map(|(k, v)| (Value::str(k), Value::str(v)))
                            .collect(),
                    ),
                ),
                (
                    "conditions",
                    Value::List(
                        s.conditions
                            .iter()
                            .map(|condition| match condition {
                                Condition::Defined(e) => dict(vec![
                                    ("kind", Value::str("defined")),
                                    ("expression", Value::Expr(e.clone())),
                                ]),
                                Condition::RulePreconditions(rule) => dict(vec![
                                    ("kind", Value::str("rule-preconditions")),
                                    ("rule", Value::str(rule)),
                                    ("proof", Value::None),
                                ]),
                            })
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();
    Value::Tuple(vec![
        Value::Expr(t.result.clone()),
        dict(vec![
            ("schema", Value::int(i64::from(SCHEMA))),
            ("completeness", Value::str("unknown")),
            ("original", Value::Expr(t.original)),
            ("result", Value::Expr(t.result)),
            ("steps", Value::List(steps)),
            ("truncated", Value::Bool(t.truncated)),
            ("text", Value::str(&readable)),
            ("json", Value::str(&json)),
        ]),
    ])
}
fn decode(c: &Ctx<'_>, v: &Value) -> Result<Trace> {
    if c.index(&field(c, v, "schema")?, "schema")? != i64::from(SCHEMA) {
        return Err(bad());
    }
    let raw = list(c, &field(c, v, "steps")?)?;
    if raw.len() > bela_result_traces::MAX_STEPS {
        return Err(bad());
    }
    let steps = raw
        .iter()
        .map(|s| {
            let raw_conditions = list(c, &field(c, s, "conditions")?)?;
            if raw_conditions.len() > 16 {
                return Err(bad());
            }
            let conditions = raw_conditions
                .iter()
                .map(
                    |condition| match text(c, &field(c, condition, "kind")?)?.as_str() {
                        "defined" => Ok(Condition::Defined(expression(
                            c,
                            &field(c, condition, "expression")?,
                        )?)),
                        "rule-preconditions" => Ok(Condition::RulePreconditions(text(
                            c,
                            &field(c, condition, "rule")?,
                        )?)),
                        _ => Err(bad()),
                    },
                )
                .collect::<Result<Vec<_>>>()?;
            Ok(Step {
                rule: text(c, &field(c, s, "rule")?)?,
                pass: text(c, &field(c, s, "pass")?)?,
                before: expression(c, &field(c, s, "before")?)?,
                after: expression(c, &field(c, s, "after")?)?,
                conditions,
                parameters: vec![],
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Trace {
        original: expression(c, &field(c, v, "original")?)?,
        result: expression(c, &field(c, v, "result")?)?,
        steps,
        truncated: c.truthy(&field(c, v, "truncated")?)?,
    })
}
fn trace(c: &Ctx<'_>, a: &crate::bind::Args, kind: &str) -> Result<Value> {
    let e = a.expr(c, 0)?;
    let t = match kind {
        "simplify" => bela_simplify::traces::simplify(c.core, &e)?,
        "fu" => bela_simplify::traces::fu(c.core, &e)?,
        "trigsimp" => bela_simplify::traces::trigsimp(c.core, &e)?,
        _ => bela_simplify::traces::rule(c.core, &e, &text(c, &a.value(1))?)?,
    };
    if a.truthy(c, if kind == "rule" { 2 } else { 1 })? {
        return Ok(Value::Tuple(vec![
            Value::Expr(t.result.clone()),
            Value::str(&t.json()),
        ]));
    }
    Ok(encode(t))
}
pub static SIMPLIFY: Op = Op::function(
    "trace_simplify",
    "sympy_bela.ext.trace_simplify",
    &[
        pos("expr", Ty::Expr),
        kwonly("json_only", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| trace(c, a, "simplify"),
);
pub static FU: Op = Op::function(
    "trace_fu",
    "sympy_bela.ext.trace_fu",
    &[
        pos("expr", Ty::Expr),
        kwonly("json_only", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| trace(c, a, "fu"),
);
pub static TRIG: Op = Op::function(
    "trace_trigsimp",
    "sympy_bela.ext.trace_trigsimp",
    &[
        pos("expr", Ty::Expr),
        kwonly("json_only", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| trace(c, a, "trigsimp"),
);
pub static RULE: Op = Op::function(
    "trace_fu_rule",
    "sympy_bela.ext.trace_fu_rule",
    &[
        pos("expr", Ty::Expr),
        pos("rule", Ty::Str),
        kwonly("json_only", Ty::Truthy, Lit::Bool(false)),
    ],
    Ty::Any,
    |c, a| trace(c, a, "rule"),
);
pub static CHECK: Op = Op::function(
    "check_trace",
    "sympy_bela.ext.check_trace",
    &[
        pos("trace", Ty::Any),
        kwonly("samples", Ty::Int, Lit::Int(4)),
        kwonly("seed", Ty::Int, Lit::Int(1729)),
        kwonly("max_bits", Ty::Int, Lit::Int(512)),
    ],
    Ty::Any,
    |c, a| {
        let t = decode(c, &a.value(0))?;
        let options = check::Options {
            samples: u32::try_from(a.int(c, 1)?).map_err(|_| bad())?,
            seed: u64::try_from(a.int(c, 2)?).map_err(|_| bad())?,
            max_bits: u32::try_from(a.int(c, 3)?).map_err(|_| bad())?,
        };
        let report = check::check(c.core, &t, options)?;
        let status = if report.steps.iter().any(|s| s.status == "counterexample") {
            "counterexample"
        } else if !report.truncated
            && !report.steps.is_empty()
            && report.steps.iter().all(|s| s.status == "consistent")
        {
            "consistent"
        } else {
            "unknown"
        };
        Ok(dict(vec![
            ("status", Value::str(status)),
            ("proof", Value::Bool(false)),
            ("completeness", Value::str("unknown")),
            ("seed", Value::int_u64(report.seed)),
            ("samples", Value::int(i64::from(report.samples))),
            ("max_bits", Value::int(i64::from(report.max_bits))),
            ("truncated", Value::Bool(report.truncated)),
            (
                "steps",
                Value::List(
                    report
                        .steps
                        .into_iter()
                        .map(|step| {
                            dict(vec![
                                ("index", Value::int(step.index as i64)),
                                ("status", Value::str(step.status)),
                                (
                                    "samples",
                                    Value::List(
                                        step.samples
                                            .into_iter()
                                            .map(|s| {
                                                dict(vec![
                                                    ("status", Value::str(s.status)),
                                                    ("bits", Value::int(i64::from(s.bits))),
                                                    ("reason", Value::str(&s.reason)),
                                                    (
                                                        "substitutions",
                                                        Value::List(
                                                            s.substitutions
                                                                .into_iter()
                                                                .map(|(k, v)| {
                                                                    Value::Tuple(vec![
                                                                        Value::Expr(k),
                                                                        Value::Expr(v),
                                                                    ])
                                                                })
                                                                .collect(),
                                                        ),
                                                    ),
                                                ])
                                            })
                                            .collect(),
                                    ),
                                ),
                            ])
                        })
                        .collect(),
                ),
            ),
        ]))
    },
);
crate::register_ops! {SIMPLIFY,FU,TRIG,RULE,CHECK}
