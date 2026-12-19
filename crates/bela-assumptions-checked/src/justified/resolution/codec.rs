use super::*;
use crate::justified::codec::{binder_keys, index, point};
use serde_json::{Value, json};

impl Proof {
    pub(in crate::justified) fn binders(&self) -> &[Expr] {
        self.universe.expressions()
    }

    pub(in crate::justified) fn rules_json(&self) -> Value {
        let instances: BTreeSet<_> = self
            .trace
            .sources
            .iter()
            .filter_map(|s| match *s {
                Source::Rule(rule, subject) => Some((rule as u8, subject.index)),
                _ => None,
            })
            .collect();
        json!(
            instances
                .into_iter()
                .map(|(id, subject)| json!({
                    "id": format!("facts.{:?}", Rule::ALL[id as usize]),
                    "version": 1,
                    "instance": {"binder": subject},
                }))
                .collect::<Vec<_>>()
        )
    }

    pub(in crate::justified) fn witness_json(&self) -> Value {
        self.witness.as_ref().map_or(Value::Null, |w| {
            point(&binder_keys(self.binders()), w.iter().map(i8::to_string))
        })
    }

    pub(in crate::justified) fn trace_json(
        &self,
        query: &Expr,
        premises: &[Premise],
        core: &[usize],
        answer: Option<bool>,
    ) -> Value {
        let lowered = lower(&self.universe, premises).expect("checked premises");
        let q = query_literal(&self.universe, query).expect("checked query");
        let rows = self
            .checked_clauses(&lowered, core, opposite(q, answer))
            .expect("checked trace");
        let keys = binder_keys(self.binders());
        let mut steps: Vec<_> = self
            .trace
            .sources
            .iter()
            .map(|s| match s {
                Source::Premise(id, clause) => {
                    json!({"source": "premise", "id": id, "clause": clause})
                }
                Source::Rule(rule, subject) => {
                    json!({"source": "rule", "id": *rule as u8, "binder": subject.index})
                }
                Source::OppositeQuery => json!({"source": "opposite-query"}),
            })
            .collect();
        steps.extend(self.trace.steps.iter().map(|s| {
            json!({
                "source": "resolve", "parents": [s.left, s.right],
                "pivot": {"binder": s.pivot.subject.index, "property": s.pivot.property as u8},
            })
        }));
        for (step, row) in steps.iter_mut().zip(rows) {
            step["literals"] = json!(
                row.iter()
                    .map(|lit| json!({
                        "binder": lit.atom.subject.index,
                        "property": lit.atom.property as u8,
                        "positive": lit.sign == Sign::Positive,
                    }))
                    .collect::<Vec<_>>()
            );
        }
        json!({
            "kind": "resolution", "steps": steps, "end": self.trace.end,
            "deletions": self.deletions.iter().map(|w| point(&keys, w.iter().map(i8::to_string))).collect::<Vec<_>>(),
        })
    }

    pub(in crate::justified) fn from_json(
        query: &Expr,
        premises: &mut Vec<Premise>,
        trace: &Value,
        witness: &Value,
    ) -> Option<Self> {
        let symbols = symbols(query, premises)?;
        add_declarations(premises, &symbols)?;
        if premises.len() > PREMISES {
            return None;
        }
        let universe = Arc::new(Universe::new(symbols));
        let keys = binder_keys(universe.expressions());
        let model = |entry: &Value| {
            keys.iter()
                .map(|key| {
                    let n: i8 = entry.get(key)?.as_str()?.parse().ok()?;
                    (-1..=1).contains(&n).then_some(n)
                })
                .collect::<Option<Vec<_>>>()
        };
        let witness = if witness.is_null() {
            None
        } else {
            Some(model(witness)?)
        };
        let raw = trace["deletions"].as_array()?;
        if raw.len() > PREMISES {
            return None;
        }
        let deletions = raw.iter().map(model).collect::<Option<Vec<_>>>()?;
        let raw = trace["steps"].as_array()?;
        if raw.len() > SEARCH_STEPS + SOURCE_CLAUSES + SYMBOLS * Rule::ALL.len() + 1 {
            return None;
        }
        let mut sources = Vec::new();
        let mut steps = Vec::new();
        let subjects: Vec<_> = universe.subjects().collect();
        for entry in raw {
            let source = match entry["source"].as_str()? {
                "premise" => Source::Premise(index(&entry["id"])?, index(&entry["clause"])?),
                "rule" => Source::Rule(
                    *Rule::ALL.get(index(&entry["id"])?)?,
                    *subjects.get(index(&entry["binder"])?)?,
                ),
                "opposite-query" => Source::OppositeQuery,
                "resolve" => {
                    let [l, r] = entry["parents"].as_array()?.as_slice() else {
                        return None;
                    };
                    let pivot = &entry["pivot"];
                    steps.push(Resolution {
                        left: index(l)?,
                        right: index(r)?,
                        pivot: Atom {
                            subject: *subjects.get(index(&pivot["binder"])?)?,
                            property: *Property::ALL.get(index(&pivot["property"])?)?,
                        },
                    });
                    continue;
                }
                _ => return None,
            };
            if !steps.is_empty() {
                return None;
            }
            sources.push(source);
        }
        Some(Self {
            universe,
            trace: Trace {
                sources,
                steps,
                end: index(&trace["end"])?,
            },
            witness,
            deletions,
        })
    }
}
