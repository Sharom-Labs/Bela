//! Portable report handles. A view retains the same immutable report; only
//! indexing a sequence creates a handle for an individual step or rewrite.

use std::sync::Arc;

use bela_core::Error;
use bela_native_base::{
    Ctx, Result, Value,
    payload::{
        Attempt, Exposure, Payload, PayloadSpec, PayloadType, Render, ValueFlags, ValueProtocols,
    },
};
use bela_result_checkers::{CompletenessCertificate, Point};

use bela_result_traces::Condition;
use bela_result_traces::report::{
    Report,
    evidence::{Certificate, Detail, Evidence, Level},
};

#[derive(Clone, Copy, Debug)]
enum View {
    Report,
    Steps,
    Step(usize),
    Rewrites(usize),
    Rewrite(usize, usize),
    Evidence(Option<usize>),
}

#[derive(Clone)]
struct Handle {
    report: Arc<Report<Evidence>>,
    result: Option<Arc<(Value, String)>>,
    view: View,
}

impl Handle {
    fn view(&self, view: View) -> Value {
        let kind = if matches!(view, View::Steps | View::Rewrites(_)) {
            &SEQUENCE
        } else {
            &RECORD
        };
        kind.value(Arc::new(Self {
            report: self.report.clone(),
            result: self.result.clone(),
            view,
        }))
    }

    fn evidence(&self, step: Option<usize>) -> Option<&Evidence> {
        match step {
            None => self.report.evidence.as_ref(),
            Some(i) => self.report.steps[i].evidence(),
        }
    }

    fn evidence_view(&self, step: Option<usize>) -> Value {
        self.evidence(step)
            .map_or(Value::None, |_| self.view(View::Evidence(step)))
    }
}

pub fn value(report: Report<Evidence>) -> Value {
    with_result(report, None)
}

/// Adapt a report whose result is a runtime-free native record rather than
/// an exact expression. `report.result` still anchors the expression context.
pub fn value_result(report: Report<Evidence>, result: Value, summary: String) -> Value {
    with_result(report, Some(Arc::new((result, summary))))
}

fn with_result(report: Report<Evidence>, result: Option<Arc<(Value, String)>>) -> Value {
    RECORD.value(Arc::new(Handle {
        report: Arc::new(report),
        result,
        view: View::Report,
    }))
}

/// The owner class of this value, where recognized. Adapters use this only
/// to choose the mechanical view; the engine owns every field and index.
pub fn class(v: &Value) -> Option<&'static str> {
    RECORD.get(v).or_else(|| SEQUENCE.get(v)).map(class_of)
}

fn handle(p: &Payload) -> &Handle {
    RECORD
        .borrow(p)
        .or_else(|| SEQUENCE.borrow(p))
        .expect("selected report owner")
}

fn class_of(h: &Handle) -> &'static str {
    match h.view {
        View::Report => "Report",
        View::Steps => "ReportSteps",
        View::Step(_) => "Step",
        View::Rewrites(_) => "StepRewrites",
        View::Rewrite(_, _) => "Rewrite",
        View::Evidence(_) => "Evidence",
    }
}

fn render(p: &Payload, _: Render) -> Result<String> {
    Ok(format!("<native {}>", class_of(handle(p))))
}

const fn spec(key: &'static str, protocols: &'static ValueProtocols) -> PayloadSpec {
    PayloadSpec {
        legacy_mro: None,
        fallible_conversion: false,
        key,
        exposure: Exposure::Public,
        protocols,
        legacy_render: render,
        debug: |p, f| f.write_str(class_of(handle(p))),
        legacy_expr: |_| None,
        legacy_truth: None,
        context: |p, c| Ok(c.check(&handle(p).report.result)?),
        runtime_free: |_| true,
        trace_unique: |_, _| true,
        clear_unique: None,
        stream: None,
        legacy_type_name: |_| None,
    }
}

static RECORD: PayloadType<Handle> = PayloadType::new(spec("report.record", &RECORD_PROTOCOLS));
static SEQUENCE: PayloadType<Handle> =
    PayloadType::new(spec("report.sequence", &SEQUENCE_PROTOCOLS));

const RECORD_PROTOCOLS: ValueProtocols = ValueProtocols {
    mro: None,
    flags: ValueFlags::NATIVE_RESULT,
    type_name: |p| class_of(handle(p)),
    class: |_| None,
    identity: |_| None,
    c_kind: |_| 183, // BELA_VAL_RUNTIME_OBJECT
    render: |p, _, mode| render(p, mode),
    to_expr: |_, _| Ok(None),
    truth: None,
    hash: None,
    compare: None,
    binary: None,
    unary: None,
    len: None,
    item: None,
    iter: None,
    get_attr: Some(attribute),
    call_method: None,
    copy: |p, _, _, _| Ok(Value::Payload(p.clone())),
};

const SEQUENCE_PROTOCOLS: ValueProtocols = ValueProtocols {
    flags: ValueFlags::NATIVE_RESULT
        .union(ValueFlags::SEQUENCE)
        .union(ValueFlags::ITERABLE)
        .union(ValueFlags::SUPPORTS_ITERATION),
    len: Some(|p, _| Ok(len(handle(p)))),
    item: Some(|p, c, key| {
        let h = handle(p);
        let i = bela_native_base::indexed::axis_index(c, key, len(h), false)?;
        Ok(item(h, i))
    }),
    iter: Some(|p, _| {
        let h = handle(p).clone();
        let mut i = 0..len(&h);
        Ok(Value::iter(move || Ok(i.next().map(|i| item(&h, i)))))
    }),
    ..RECORD_PROTOCOLS
};

fn len(h: &Handle) -> usize {
    match h.view {
        View::Steps => h.report.steps.len(),
        View::Rewrites(i) => h.report.steps[i].rewrites().len(),
        _ => unreachable!("only sequence views have a length"),
    }
}

fn item(h: &Handle, index: usize) -> Value {
    h.view(match h.view {
        View::Steps => View::Step(index),
        View::Rewrites(i) => View::Rewrite(i, index),
        _ => unreachable!("only sequence views support indexing"),
    })
}

fn conditions(conditions: &[Condition]) -> Value {
    Value::Tuple(
        conditions
            .iter()
            .map(|c| match c {
                Condition::Defined(e) => Value::Expr(e.clone()),
                Condition::RulePreconditions(rule) => Value::str(rule),
            })
            .collect(),
    )
}

fn attr(h: &Handle, key: &str) -> Option<Value> {
    let integer = |n: usize| Value::int_u64(n as u64);
    Some(match h.view {
        View::Report => match key {
            "result" => h
                .result
                .as_ref()
                .map_or_else(|| Value::Expr(h.report.result.clone()), |r| r.0.clone()),
            "steps" => h.view(View::Steps),
            "seconds" => Value::Float(h.report.elapsed.as_secs_f64()),
            "evidence" => h.evidence_view(None),
            "text" => Value::str(&text(&h.report, h.result.as_deref())),
            "json" => Value::str(&json(&h.report, h.result.as_deref())),
            "work_done" => h.report.work_done.map_or(Value::None, Value::int_u64),
            _ => return None,
        },
        View::Step(i) => {
            let step = &h.report.steps[i];
            match key {
                "method" => Value::str(step.method),
                "rule" => Value::str(step.rule),
                "before" => Value::Expr(step.before.clone()),
                "after" => step.after().cloned().map_or(Value::None, Value::Expr),
                "size_before" => integer(step.size_before),
                "size_after" => integer(step.size_after()),
                "seconds" => Value::Float(step.elapsed.as_secs_f64()),
                "accepted" => Value::Bool(step.after().is_some()),
                "conditions" => conditions(&step.conditions),
                "rewrites" => h.view(View::Rewrites(i)),
                "evidence" => h.evidence_view(Some(i)),
                _ => return None,
            }
        }
        View::Rewrite(i, j) => {
            let rewrite = &h.report.steps[i].rewrites()[j];
            match key {
                "rule" => Value::str(rewrite.rule),
                "position" => Value::Tuple(rewrite.position.iter().map(|&i| integer(i)).collect()),
                "bindings" => Value::Dict(
                    rewrite
                        .bindings
                        .iter()
                        .map(|(name, e)| (Value::str(name), Value::Expr(e.clone())))
                        .collect(),
                ),
                "before" => Value::Expr(rewrite.before.clone()),
                "after" => Value::Expr(rewrite.after.clone()),
                "conditions" => conditions(&rewrite.conditions),
                _ => return None,
            }
        }
        View::Evidence(index) => {
            let e = h.evidence(index).expect("existing evidence view");
            match key {
                "level" => Value::str(e.level.as_str()),
                "scope" => Value::str(e.scope),
                "method" => Value::str(e.method),
                "conditions" => {
                    Value::Tuple(e.conditions.iter().cloned().map(Value::Expr).collect())
                }
                "is_complete" => e.is_complete.map_or_else(
                    || bela_native_base::unknown::value("whether the result is complete", None),
                    Value::Bool,
                ),
                "detail" => detail(&e.detail),
                "certificate" => e.certificate.as_ref().map_or(Value::None, certificate),
                "seconds" => Value::Float(e.elapsed.as_secs_f64()),
                _ => return None,
            }
        }
        View::Steps | View::Rewrites(_) => return None,
    })
}

fn text(report: &Report<Evidence>, result: Option<&(Value, String)>) -> String {
    use std::fmt::Write;
    let mut out = if let Some((value, summary)) = result {
        format!(
            "Result: {}\n{summary}\n",
            value.py_str().unwrap_or_else(|_| "<unprintable>".into())
        )
    } else {
        format!("Result: {}\n", report.result)
    };
    for step in &report.steps {
        let disposition = match step.after() {
            Some(after) => format!("{} -> {after}", step.before),
            None => format!("rejected (size {})", step.size_after()),
        };
        writeln!(out, "{} ({}): {disposition}", step.method, step.rule).expect("write to String");
    }
    if let Some(e) = &report.evidence {
        writeln!(out, "Evidence: {} ({})", e.level.as_str(), e.scope).expect("write to String");
    }
    out
}

fn json(report: &Report<Evidence>, result: Option<&(Value, String)>) -> String {
    use serde_json::json;
    let steps: Vec<_> = report.steps.iter().map(|step| {
        let rewrites: Vec<_> = step.rewrites().iter().map(|rewrite| json!({
           "rule": rewrite.rule, "position": rewrite.position,
           "before": rewrite.before.to_string(), "after": rewrite.after.to_string(),
           "conditions": wire(conditions(&rewrite.conditions)),
           "bindings": rewrite.bindings.iter().map(|(key, value)| (*key, value.to_string())).collect::<std::collections::BTreeMap<_, _>>(),
        })).collect();
        json!({
            "method": step.method, "rule": step.rule, "before": step.before.to_string(),
            "after": step.after().map(ToString::to_string), "accepted": step.after().is_some(),
            "size_before": step.size_before, "size_after": step.size_after(), "seconds": step.elapsed.as_secs_f64(),
            "conditions": wire(conditions(&step.conditions)), "rewrites": rewrites,
            "evidence": step.evidence().map(evidence_json),
        })
    }).collect();
    let mut document = json!({ "result": report.result.to_string(), "seconds": report.elapsed.as_secs_f64(),
            "steps": steps, "work_done": report.work_done,
            "evidence": report.evidence.as_ref().map(evidence_json) });
    if let Some((result, summary)) = result {
        document["result"] = wire(result.clone());
        document["summary"] = json!(summary);
    }
    document.to_string()
}

fn evidence_json(evidence: &Evidence) -> serde_json::Value {
    serde_json::json!({
         "level": evidence.level.as_str(), "scope": evidence.scope, "method": evidence.method,
         "is_complete": evidence.is_complete, "seconds": evidence.elapsed.as_secs_f64(),
         "conditions": evidence.conditions.iter().map(ToString::to_string).collect::<Vec<_>>(),
         "detail": wire(detail(&evidence.detail)), "certificate": evidence.certificate.as_ref().map(|c| wire(certificate(c))),
    })
}

// JSON is diagnostic. Expressions and any non-string mapping keys (for
// example point substitutions) use their printable values.
fn wire(value: Value) -> serde_json::Value {
    use serde_json::{Value as Json, json};
    match value {
        Value::None => Json::Null,
        Value::Bool(x) => json!(x),
        Value::Int(x) => x
            .to_i64()
            .map_or_else(|| json!(x.to_string()), |v| json!(v)),
        Value::Float(x) => json!(x),
        Value::Str(x) => json!(&*x),
        Value::Tuple(xs) => Json::Array(xs.into_iter().map(wire).collect()),
        Value::Dict(xs) => Json::Object(
            xs.into_iter()
                .map(|(k, v)| {
                    (
                        match k {
                            Value::Str(s) => s.to_string(),
                            key => key.py_str().unwrap_or_else(|_| "<unprintable>".into()),
                        },
                        wire(v),
                    )
                })
                .collect(),
        ),
        x => json!(x.py_str().unwrap_or_else(|_| "<unprintable>".into())),
    }
}

fn attribute(p: &Payload, _: &Ctx<'_>, key: &str) -> Result<Attempt<Value>> {
    let h = handle(p);
    if let View::Step(i) = h.view
        && key == "replay"
    {
        return Ok(Attempt::Handled(
            h.report.steps[i].replay()?.map_or(Value::None, Value::Expr),
        ));
    }
    Ok(attr(h, key).map_or(Attempt::Declined, Attempt::Handled))
}

/// Obtain one named field of a retained report, step, rewrite or evidence.
pub fn field(c: &Ctx<'_>, v: &Value, key: &str) -> Result<Value> {
    let Some(name) = class(v) else {
        return Err(Error::Type("expected a report view".into()).into());
    };
    if let Some(result) = bela_native_base::payload::get_attr(c, v, key)
        && let Attempt::Handled(value) = result?
    {
        return Ok(value);
    }
    Err(Error::Attribute(format!("{name} has no field {key:?}")).into())
}

pub fn context(v: &Value) -> Option<bela_core::Context> {
    RECORD
        .get(v)
        .or_else(|| SEQUENCE.get(v))
        .map(|h| h.report.result.context())
}

pub fn minimum(c: &Ctx<'_>, value: &Value) -> Result<Option<Level>> {
    if value.is_none() {
        return Ok(None);
    }
    let name = c.string(value, "minimum_evidence")?;
    name.parse()
        .ok()
        .filter(|level| *level != Level::Failed)
        .map(Some)
        .ok_or_else(|| {
            Error::InvalidArgument(format!(
        "unknown evidence level {name:?}; choose proved, checked, inconclusive or unsupported"
    )).into()
        })
}

/// Enforce the floor on the whole result. A failure exposes evidence but
/// never returns a report that also retains an unverified result.
pub fn finish(
    c: &Ctx<'_>,
    op: &'static str,
    report: Report<Evidence>,
    minimum: Option<Level>,
) -> Result<Value> {
    if let Some(minimum) = minimum {
        let evidence = report.evidence.as_ref().expect("report checker requested");
        if minimum == Level::Failed || !evidence.level.meets(minimum) {
            let message = format!(
                "{op} verification: {:?} (minimum {:?})",
                evidence.level, minimum
            );
            let packet = bela_native_base::NativeError::raised(
                c,
                "sympy_bela",
                "VerificationError",
                vec![Value::str(&message)],
            );
            let details = dictionary([
                ("scope", Value::str(evidence.scope)),
                ("method", Value::str(evidence.method)),
                ("detail", detail(&evidence.detail)),
            ]);
            return Err(bela_native_base::error::with_attributes(
                packet,
                vec![
                    ("operation", Value::str(op)),
                    ("minimum_evidence", Value::str(minimum.as_str())),
                    ("evidence", Value::str(evidence.level.as_str())),
                    ("evidence_detail", details),
                    (
                        "certificate",
                        evidence
                            .certificate
                            .as_ref()
                            .map_or(Value::None, certificate),
                    ),
                ],
            ));
        }
    }
    Ok(value(report))
}

fn dictionary<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Dict(
        fields
            .into_iter()
            .map(|(name, value)| (Value::str(name), value))
            .collect(),
    )
}

fn point(p: &Point) -> Value {
    dictionary([
        (
            "substitutions",
            Value::Dict(
                p.substitutions
                    .iter()
                    .map(|(sym, val)| (Value::Expr(sym.clone()), Value::Expr(val.clone())))
                    .collect(),
            ),
        ),
        ("left", Value::Expr(p.left.clone())),
        ("right", Value::Expr(p.right.clone())),
        (
            "bits",
            p.bits.map_or(Value::None, |n| Value::int_u64(n.into())),
        ),
        (
            "bounds",
            p.bounds.as_ref().map_or(Value::None, |pairs| {
                Value::Tuple(
                    pairs
                        .iter()
                        .map(|pair| Value::Tuple(pair.iter().cloned().map(Value::Expr).collect()))
                        .collect(),
                )
            }),
        ),
    ])
}

fn detail(detail: &Detail) -> Value {
    use bela_result_checkers::PointPredicate;
    match detail {
        Detail::None => Value::Dict(Vec::new()),
        Detail::Samples {
            seed,
            predicate,
            points,
        } => dictionary([
            ("seed", Value::int_u64(*seed)),
            (
                "predicate",
                Value::str(match predicate {
                    PointPredicate::ExactEquality => "exact equality",
                    PointPredicate::TightEnclosureOverlap => "tight enclosure overlap",
                    PointPredicate::SolutionResidualAndConditions => {
                        "solution residual and conditions"
                    }
                }),
            ),
            ("points", Value::Tuple(points.iter().map(point).collect())),
        ]),
        Detail::Counterexample(p) => dictionary([("counterexample", point(p))]),
    }
}

fn certificate(certificate: &Certificate) -> Value {
    let n = |i: usize| Value::int_u64(i as u64);
    match certificate {
        Certificate::Completeness(CompletenessCertificate::PolynomialDegree {
            degree,
            multiplicity,
        }) => dictionary([
            ("kind", Value::str("polynomial degree")),
            ("degree", n(*degree)),
            ("multiplicity", n(*multiplicity)),
        ]),
        Certificate::Completeness(CompletenessCertificate::RealSturm {
            degree,
            distinct_roots,
            intervals,
        }) => dictionary([
            ("kind", Value::str("real Sturm")),
            ("degree", n(*degree)),
            ("distinct_roots", n(*distinct_roots)),
            (
                "intervals",
                Value::Tuple(
                    intervals
                        .iter()
                        .map(|(a, b)| Value::Tuple(vec![Value::str(a), Value::str(b)]))
                        .collect(),
                ),
            ),
        ]),
        Certificate::Completeness(CompletenessCertificate::LinearRank {
            rank,
            augmented_rank,
            nullity,
        }) => dictionary([
            ("kind", Value::str("linear rank")),
            ("rank", n(*rank)),
            ("augmented_rank", n(*augmented_rank)),
            ("nullity", n(*nullity)),
        ]),
        Certificate::Completeness(CompletenessCertificate::FiniteEnumeration {
            domain_size,
            matches,
        }) => dictionary([
            ("kind", Value::str("finite enumeration")),
            ("domain_size", n(*domain_size)),
            ("matches", n(*matches)),
        ]),
        Certificate::AnalyticRemainder {
            radius,
            exponent,
            bound,
        } => dictionary([
            ("kind", Value::str("analytic remainder")),
            ("radius", Value::str(radius)),
            ("exponent", n(*exponent)),
            ("bound", Value::str(bound)),
        ]),
    }
}
