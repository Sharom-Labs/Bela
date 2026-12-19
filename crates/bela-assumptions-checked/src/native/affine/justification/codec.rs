use super::*;
use crate::justified::codec::{binder_keys, index, point};
use serde_json::{Value, json};

fn rational_field(field: &Value) -> Option<Q> {
    let text = field.as_str()?;
    if text.len() > 624 {
        return None;
    }
    let q = text.parse().ok()?;
    super::super::super::bounded(&q).then_some(q)
}

impl Certificate {
    pub(crate) fn witness_json(&self) -> Value {
        self.witness.as_ref().map_or(Value::Null, |w| {
            point(
                &binder_keys(&self.binders),
                w.point.iter().map(ToString::to_string),
            )
        })
    }

    pub(crate) fn trace_json(
        &self,
        query: &Expr,
        premises: &[Premise],
        core: &[usize],
        answer: Option<bool>,
    ) -> Value {
        let Some(rows) = Problem::new(query, premises).and_then(|p| p.lower(core, answer)) else {
            return Value::Null;
        };
        let branches = rows.iter().zip(&self.branches).map(|((rows, sources), proof)| {
            let basis = rows.iter().zip(sources).map(|(inequality, id)| json!({
                "premise": id, "strict": inequality.strict,
                "normal": inequality.coefficients.iter().map(ToString::to_string).collect::<Vec<_>>(),
                "constant": inequality.constant.to_string(),
            })).collect::<Vec<_>>();
            let weights = proof.sum.iter().map(|(i,w)| json!({"row": i, "coeff": w.to_string()})).collect::<Vec<_>>();
            json!({"strict": proof.strict, "basis": basis, "weights": weights})
        }).collect::<Vec<_>>();
        let keys = binder_keys(&self.binders);
        let deletions = self.deletions.iter().map(|w| json!({
            "branch": w.branch, "witness": point(&keys, w.point.iter().map(ToString::to_string)),
        })).collect::<Vec<_>>();
        json!({"kind": "farkas", "branches": branches, "deletions": deletions,
               "witness_branch": self.witness.as_ref().map(|w| w.branch)})
    }

    pub(crate) fn from_json(
        query: &Expr,
        premises: &mut Vec<Premise>,
        trace: &Value,
        witness: &Value,
    ) -> Option<Self> {
        let binders = Problem::new(query, premises)?
            .binders
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        append_declarations(premises, &binders);
        let keys = binder_keys(&binders);
        let model = |branch: &Value, point: &Value| {
            Some(Feasible {
                branch: index(branch)?,
                point: keys
                    .iter()
                    .map(|key| rational_field(point.get(key)?))
                    .collect::<Option<Vec<_>>>()?,
            })
        };
        let witness = if witness.is_null() {
            None
        } else {
            Some(model(&trace["witness_branch"], witness)?)
        };
        let raw = trace["deletions"].as_array()?;
        if raw.len() > premises.len() {
            return None;
        }
        let deletions = raw
            .iter()
            .map(|w| model(&w["branch"], &w["witness"]))
            .collect::<Option<Vec<_>>>()?;
        let raw = trace["branches"].as_array()?;
        if raw.len() > BRANCHES {
            return None;
        }
        let branches = raw
            .iter()
            .map(|branch| {
                let weights = branch["weights"].as_array()?;
                if weights.len() > linear::PREMISES {
                    return None;
                }
                let sum = weights
                    .iter()
                    .map(|w| Some((index(&w["row"])?, rational_field(&w["coeff"])?)))
                    .collect::<Option<Vec<_>>>()?;
                Some(Refutation {
                    strict: branch["strict"].as_bool()?,
                    sum,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            binders,
            witness,
            branches,
            deletions,
        })
    }
}
