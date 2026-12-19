//! Versioned JSON-compatible transport for a checked justification.
//! Decoding is explicitly bound to the caller's original expressions. No
//! expression text from the wire is parsed or evaluated.

use super::{
    Justification, Justified, Origin, Proof, Reason, affine, request_premises, resolution,
};
use serde_json::{Value, json};
use bela_core::{Expr, Node, display::srepr};

const FORMAT: &str = "abacas.justification/1";
const THEORY: u32 = crate::checked_kernel::context::THEORY_VERSION;

pub(crate) fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

pub(crate) fn binder_keys(binders: &[Expr]) -> Vec<String> {
    let names: Vec<_> = binders
        .iter()
        .map(|b| match b.node() {
            Node::Symbol(s) => s.name(),
            _ => unreachable!("only scalar symbols are admitted"),
        })
        .collect();
    let distinct: std::collections::BTreeSet<_> = names.iter().copied().collect();
    if distinct.len() == names.len() {
        names.into_iter().map(str::to_owned).collect()
    } else {
        // Before the typed-context stage, two distinct Symbol objects can
        // share a name. Number every binder rather than collapse a witness.
        (0..names.len()).map(|i| format!("#{i}")).collect()
    }
}

pub(crate) fn point(keys: &[String], values: impl IntoIterator<Item = String>) -> Value {
    Value::Object(
        keys.iter()
            .cloned()
            .zip(values.into_iter().map(Value::String))
            .collect(),
    )
}

impl Justified {
    /// Convert the result to the shared Python/C JSON-compatible record.
    pub fn to_json(&self) -> Value {
        match self {
            Self::Proved { justification, .. } | Self::Inconsistent { justification } => {
                justification.to_json()
            }
            Self::Unjustified {
                dialect_answer,
                reason,
            } => json!({
                "format": FORMAT,
                "theory_version": THEORY,
                "status": "unjustified",
                "dialect_answer": dialect_answer,
                "reason": match reason {
                    Reason::HandlerOnly => "handler-only",
                    Reason::Underdetermined => "underdetermined",
                    Reason::Unsupported => "unsupported-fragment",
                    Reason::Budget => "budget",
                },
            }),
        }
    }
}

impl Justification {
    /// Encode this certificate and the exact expression identities it proves.
    pub fn to_json(&self) -> Value {
        let (symbols, sort, rules, witness, trace) = match &self.proof {
            Proof::Resolution(p) => (
                p.binders(),
                "ExtComplex",
                p.rules_json(),
                p.witness_json(),
                p.trace_json(&self.query, &self.premises, &self.core, self.answer),
            ),
            Proof::Farkas(p) => (
                p.binders.as_slice(),
                "R",
                json!([]),
                p.witness_json(),
                p.trace_json(&self.query, &self.premises, &self.core, self.answer),
            ),
        };
        let binders: Vec<_> = binder_keys(symbols)
            .into_iter()
            .zip(symbols)
            .map(|(name, expr)| {
                json!({
                    "name": name, "sort": sort, "symbol": srepr(expr)
                })
            })
            .collect();
        let premises: Vec<_> = self
            .premises
            .iter()
            .enumerate()
            .map(|(id, p)| {
                let origin = match &p.origin {
                    Origin::Local => json!("local"),
                    Origin::Declared { symbol, predicate } => {
                        json!({"declared": [srepr(symbol), *predicate]})
                    }
                    Origin::Scope { index } => json!({"scope": format!("context:{index}")}),
                };
                json!({"id": id, "fact": srepr(&p.fact), "origin": origin})
            })
            .collect();
        json!({
            "format": FORMAT, "theory_version": THEORY,
            "status": if self.answer.is_some() { "proved" } else { "inconsistent" },
            "query": srepr(&self.query), "answer": self.answer,
            "binders": binders, "premises": premises, "rules": rules,
            "core": self.core, "minimal": self.minimal, "proof": trace, "witness": witness,
        })
    }

    /// Decode and replay a receipt against the exact supplied request, with
    /// no proof search. Unknown versions, changed premises or any inconsistent
    /// field fail closed. Inconclusive records are not certificates.
    pub fn from_json(
        query: &Expr,
        assumptions: &Expr,
        context: &[Expr],
        record: &Value,
    ) -> Option<Self> {
        if record["format"].as_str()? != FORMAT
            || record["theory_version"].as_u64()? != u64::from(THEORY)
        {
            return None;
        }
        let answer = match record["status"].as_str()? {
            "proved" => Some(record["answer"].as_bool()?),
            "inconsistent" if record["answer"].is_null() => None,
            _ => return None,
        };
        let trace = &record["proof"];
        let witness = record.get("witness")?;
        let mut premises =
            request_premises(&query.context(), query, assumptions, context, &[]).ok()??;
        let proof = match trace["kind"].as_str()? {
            "resolution" => Proof::Resolution(resolution::Proof::from_json(
                query,
                &mut premises,
                trace,
                witness,
            )?),
            "farkas" => Proof::Farkas(affine::Certificate::from_json(
                query,
                &mut premises,
                trace,
                witness,
            )?),
            _ => return None,
        };
        let raw = record["core"].as_array()?;
        if raw.len() > premises.len() {
            return None;
        }
        let core = raw.iter().map(index).collect::<Option<Vec<_>>>()?;
        let result = Self {
            query: query.clone(),
            premises,
            answer,
            core,
            minimal: record["minimal"].as_bool()?,
            proof,
        };
        (result.replay() && result.to_json() == *record).then_some(result)
    }
}

impl std::fmt::Display for Justification {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(answer) = self.answer {
            writeln!(out, "{}: {answer}", self.query)?;
        } else {
            writeln!(out, "The assumptions contradict one another.")?;
        }
        for &id in &self.core {
            writeln!(out, "  assumption {}: {}", id + 1, self.premises[id].fact)?;
        }
        Ok(())
    }
}
