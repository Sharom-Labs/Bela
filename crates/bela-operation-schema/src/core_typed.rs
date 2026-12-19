//! Bounded typed projections of existing core operations. No claim is admitted
//! on the strength of an underlying compatibility registration alone.
pub use crate::core_checker_audit::Checker;
use crate::{Evidence, core_checker_audit, identifier};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Expr,
    Symbol,
    Text,
    Size,
    Matrix,
    List,
    Approx,
}
impl Ty {
    fn read(value: &str) -> Result<Self, String> {
        Ok(match value {
            "Expr" => Self::Expr,
            "Symbol" => Self::Symbol,
            "Text" => Self::Text,
            "Size" => Self::Size,
            "Matrix" => Self::Matrix,
            "List" => Self::List,
            "Approx" => Self::Approx,
            _ => return Err(format!("unknown portable type {value}")),
        })
    }
}
#[derive(Debug)]
pub struct Row {
    pub id: &'static str,
    pub legacy: &'static str,
    pub name: &'static str,
    pub args: Vec<(&'static str, Ty)>,
    pub result: Ty,
    pub adapter: &'static str,
    pub domain: &'static str,
    pub fixtures: Vec<&'static str>,
    pub expected: &'static str,
    pub python: &'static str,
    pub weight: f64,
    pub checker: Option<Checker>,
}
static ROWS: OnceLock<Result<Vec<Row>, String>> = OnceLock::new();
const SOURCE: &str = include_str!("core_typed.tsv");
const WEIGHTS: &str = include_str!("../../../just/native/native_coverage_weights.json");
impl Row {
    pub fn summary(&self) -> String {
        format!("Run {} on the declared native fragment.", self.name)
    }
    pub fn manifest(&self) -> Value {
        let mut value = json!({"id": self.id, "revision":1, "name":self.name, "legacy_registration":self.legacy,
          "owner_lane":self.id.split('.').next().unwrap(), "parameters":self.args.iter().map(|(name, t)|json!({"name":name,"type":format!("{t:?}"),"required":true})).collect::<Vec<_>>(),
          "result":format!("{:?}", self.result), "domain":self.domain,"side_conditions":self.domain,
          "summary": self.summary(), "usage_weight":self.weight,"example":{"args":self.fixtures,"result":self.expected,"python":self.python},
          "surfaces":["rust","c_schema_v1"], "status":"typed_core", "checker":"None", "evidence":{"levels":["unsupported","failed"],"highest":"unsupported","default_minimum":"unsupported","minimum_parameter":"minimum_evidence","fails_closed":true,"check_supported":false}});
        if self.adapter.starts_with("handover_") {
            value["surfaces"] = json!(["rust", "python_native", "c_schema_v1"]);
        }
        if let Some(checker) = self.checker {
            value["checker"] = json!(format!("{checker:?}"));
            value["claim"] = json!(checker.scope());
            value["side_conditions"] = json!(checker.side_conditions());
            value["evidence"]["levels"] =
                json!(["proved", "inconclusive", "unsupported", "failed"]);
            value["evidence"]["highest"] = json!("proved");
            value["evidence"]["audit"] = checker.provenance();
        }
        value
    }
    pub fn permits(&self, minimum: Evidence) -> bool {
        minimum == Evidence::Unsupported || (self.checker.is_some() && minimum != Evidence::Failed)
    }
}
fn read(source: &'static str, weights: &Value) -> Result<Vec<Row>, String> {
    let mut rows = vec![];
    let mut ids: BTreeSet<_> = crate::OPERATIONS
        .iter()
        .map(|r| r.id)
        .chain(crate::agent_rows::OPERATIONS.iter().map(|r| r.id))
        .collect();
    let mut names: BTreeSet<_> = ["add", "mul", "parse", "symbol", "rational", "pow_u32"]
        .into_iter()
        .chain(crate::OPERATIONS.iter().map(|r| r.name))
        .chain(
            crate::agent_rows::OPERATIONS
                .iter()
                .map(|r| r.id.rsplit('.').next().unwrap()),
        )
        .collect();
    let legacy: BTreeSet<_> = crate::Shard::ALL
        .into_iter()
        .flat_map(crate::Shard::rows)
        .map(|r| r.qualified)
        .collect();
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let cols: Vec<_> = line.split('\t').collect();
        let [
            id,
            registration,
            signature,
            result,
            adapter,
            domain,
            inputs,
            expected,
            python,
            checker,
        ] = cols[..]
        else {
            return Err(format!("bad typed row: {line}"));
        };
        let reject = |why| format!("{id}: {why}");
        let Some((_, name)) = id.rsplit_once('.') else {
            return Err(reject("missing namespace"));
        };
        if !id.split('.').all(identifier) || !ids.insert(id) || !names.insert(name) {
            return Err(reject("invalid or duplicate public name"));
        }
        if !legacy.contains(registration)
            && !matches!(
                adapter,
                "parse" | "matrix" | "lambdify" | "codegen" | "evalf"
            )
        {
            return Err(reject("no reviewed compatibility registration"));
        }
        if domain.trim().is_empty() || expected.is_empty() || python.is_empty() {
            return Err(reject("missing side conditions or example"));
        }
        let mut keys = BTreeSet::new();
        let args = signature
            .split(',')
            .map(|arg| {
                let (key, t) = arg
                    .split_once(':')
                    .ok_or_else(|| reject("missing argument type"))?;
                if !identifier(key) || ["ctx", "mode", "out"].contains(&key) || !keys.insert(key) {
                    return Err(reject("bad argument name"));
                }
                Ok((key, Ty::read(t)?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let fixtures: Vec<_> = inputs.split('|').collect();
        let result = Ty::read(result)?;
        if args.len() != fixtures.len() || args.len() > 4 || matches!(result, Ty::Symbol | Ty::Size)
        {
            return Err(reject("unrepresentable signature or fixture"));
        }
        let types: Vec<_> = args.iter().map(|(_, t)| *t).collect();
        use Ty::*;
        let admitted = match (adapter, types.as_slice(), result) {
            ("scalar", ts, Expr) => ts.iter().all(|t| matches!(t, Expr | Symbol)),
            ("print", [Expr], Text) => true,
            ("parse", [Text], Expr) | ("matrix", [Matrix], Matrix) => true,
            ("rref", [Matrix], Matrix) | ("matrix_solve", [Matrix, Matrix], Matrix) => true,
            ("matrix_fill", [Size, Size], Matrix) | ("eye", [Size], Matrix) => true,
            ("linsolve" | "nonlinsolve", [List, List], List) => true,
            ("xreplace", [Expr, Expr, Expr], Expr) | ("evalf", [Expr, Size], Approx) => true,
            ("lambdify", [Symbol, Expr], Text) | ("codegen", [Expr], Text) => true,
            ("handover_diff", [Expr, Symbol], Expr) => true,
            ("handover_expand", [Expr], Expr) => true,
            ("handover_subs", [Expr, Symbol, Expr], Expr) => true,
            ("handover_simplify", [Expr], Expr) => true,
            ("handover_series", [Expr, Symbol, Expr, Size], Expr) => true,
            ("handover_leading", [Expr, Symbol], Expr) => true,
            ("handover_matrix_diff", [Matrix, Symbol], Matrix) => true,
            ("handover_matrix_subs", [Matrix, Symbol, Expr], Matrix) => true,
            ("handover_poly_diff", [Expr, Symbol], Expr) => true,
            ("handover_symbols", [Text], List) => true,
            ("handover_pretty", [Matrix], Text) => true,
            ("handover_array_diff", [List, Symbol], List) => true,
            ("handover_quaternion_diff", [List, Symbol], List) => true,
            _ => false,
        };
        if !admitted {
            return Err(reject("adapter/signature not admitted"));
        }
        let approved = core_checker_audit::approved(id, adapter, &args, result);
        let admission = approved.map_or_else(|| "None".into(), |c| format!("{c:?}"));
        if checker != admission {
            return Err(reject(
                "checker link does not match the audited operation and output shape",
            ));
        }
        let weight = weights[registration].as_f64().unwrap_or_default();
        rows.push(Row {
            id,
            legacy: registration,
            name,
            args,
            result,
            adapter,
            domain,
            fixtures,
            expected,
            python,
            weight,
            checker: approved,
        });
    }
    rows.sort_by(|a, b| b.weight.total_cmp(&a.weight).then_with(|| a.id.cmp(b.id)));
    Ok(rows)
}
fn checked() -> &'static Result<Vec<Row>, String> {
    ROWS.get_or_init(|| {
        read(
            SOURCE,
            &serde_json::from_str::<Value>(WEIGHTS).expect("usage weights")["weights"],
        )
    })
}
pub fn validate() -> Result<(), String> {
    checked().as_ref().map(|_| ()).map_err(Clone::clone)
}
pub fn rows() -> &'static [Row] {
    checked()
        .as_ref()
        .expect("typed operation admission")
        .as_slice()
}
pub fn declaration(id: &str) -> Option<&'static Row> {
    rows().iter().find(|r| r.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checker_admission_binds_the_output_shape() {
        for r in rows().iter().filter(|r| r.checker.is_some()) {
            let line = SOURCE
                .lines()
                .find(|s| s.split('\t').next() == Some(r.id))
                .unwrap();
            let cols: Vec<_> = line.split('\t').collect();
            let wrong_result = if r.result == Ty::Text { "Expr" } else { "Text" };
            for (col, replacement) in [
                (9, "None"),
                (9, "Unreviewed"),
                (3, wrong_result),
                (4, "magic"),
                (2, "invented:Expr"),
            ] {
                let mut bad = cols.clone();
                bad[col] = replacement;
                assert!(
                    read(Box::leak(bad.join("\t").into_boxed_str()), &json!({})).is_err(),
                    "{} col {col}",
                    r.id
                );
            }
        }
        for (id, checker) in [
            ("core.count_ops", "ScalarObligation"),
            ("calculus.expr_diff", "None"),
        ] {
            let line = SOURCE
                .lines()
                .find(|line| line.split('\t').next() == Some(id))
                .unwrap();
            let bad = line.strip_suffix(checker).unwrap().to_owned() + "ExactRewrite";
            assert!(read(Box::leak(bad.into_boxed_str()), &json!({})).is_err());
        }
    }
    #[test]
    fn default_denies_unreviewed_shapes_and_missing_fixtures() {
        let mut good = SOURCE
            .lines()
            .find(|l| l.starts_with("core.parse_expr\t"))
            .unwrap()
            .to_owned();
        let mut inputs = vec![
            good.replace("\tparse\t", "\tmagic\t"),
            good.replace("source:Text", "source:Expr"),
            good.replace("source:Text", "source:Other"),
        ];
        good.push('\t');
        inputs.push(good);
        for bad in inputs {
            assert!(
                read(Box::leak(bad.clone().into_boxed_str()), &json!({})).is_err(),
                "admitted mutation: {bad}"
            );
        }
    }
}
