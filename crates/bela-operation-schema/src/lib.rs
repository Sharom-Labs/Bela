//! Typed declarations for the native pilot. No engine or binding dependency.
use std::collections::BTreeSet;
pub mod agent_rows;
mod checker_audit;
mod core_checker_audit;
mod core_projections;
pub mod core_typed;
pub use core_projections::{python_projections, rust_projections};

/// Each consumer expands the same rows. The signature is Rust syntax; the
/// portable type vocabulary is checked when constructing `Declaration`s.
#[macro_export]
macro_rules! operation_declarations {
    ($project:ident) => {
        $project! {
            gcd(f: Expr, g: Expr) -> Expr {
                id: "polys.gcd", legacy: "sympy.polys.polytools.gcd",
                domain: RationalPolynomial, unknown: RejectOutsideDomain,
                side_conditions: "Both inputs are exact rational univariate polynomials in the same indeterminate (or constants); exact divisibility and cofactor coprimality establish greatestness.", evidence: Proved,
                cost: Polynomial, owner: "polynomials", checker: Greatestness,
                summary: "Compute a GCD of two exact rational univariate polynomials (or integers).",
                example: "gcd(12, 18) -> 6",
                python_example: "assert native.gcd(12, 18) == 6"
            }
            factor(f: Expr) -> Expr {
                id: "polys.factor", legacy: "sympy.polys.polytools.factor",
                domain: RationalPolynomial, unknown: RejectOutsideDomain,
                side_conditions: "Input is an exact rational univariate polynomial; a reconstruction checker exists but is not mutation-qualified.", evidence: Inconclusive,
                cost: Polynomial, owner: "polynomials", checker: Reconstruct,
                summary: "Factor an exact rational univariate polynomial.",
                example: "factor(x**2 - 1) -> (x - 1)*(x + 1)",
                python_example: "x = Symbol(\"x\")\nassert to_native(x**2 - 1).factor() == (x - 1)*(x + 1)"
            }
            integrate(f: Expr, x: Expr) -> Expr {
                id: "calculus.integrate", legacy: "sympy.integrals.integrals.integrate",
                domain: PolynomialInSymbol, unknown: RejectOutsideDomain,
                side_conditions: "The variable is a commutative symbol, and input and result are exact rational polynomials in it; the derivative checker is not mutation-qualified.", evidence: Inconclusive,
                cost: Polynomial, owner: "integrals", checker: Differentiate,
                summary: "Find an indefinite integral of an exact rational polynomial in x.",
                example: "integrate(x**2, x) -> x**3/3",
                python_example: "x = Symbol(\"x\")\nassert native.integrate(x**2, x) == x**3/3"
            }
            simplify(expr: Expr) -> Expr {
                id: "simplify.simplify", legacy: "sympy.simplify.simplify.simplify",
                domain: RationalPolynomial, unknown: KeepInput,
                side_conditions: "Input and candidate are exact rational univariate polynomials with equal expansions.", evidence: Inconclusive,
                cost: Polynomial, owner: "simplification", checker: Reconstruct,
                summary: "Simplify an exact rational univariate polynomial; keep other expressions unchanged.",
                example: "simplify(x**2 + 2*x + 1) -> an equivalent polynomial",
                python_example: "x = Symbol(\"x\")\nf = x**2 + 2*x + 1\nassert expand(to_native(f).simplify()) == f"
            }
        }
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Expr,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Domain {
    RationalPolynomial,
    PolynomialInSymbol,
    ExactI64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    RejectOutsideDomain,
    KeepInput,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    Polynomial,
    FixedWidth,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Checker {
    None,
    Greatestness,
    Reconstruct,
    Differentiate,
    ExtensionExact,
}
pub use bela_evidence::{Completeness, Evidence};

pub const MAX_EXTENSION_ARGS: usize = 8;

/// Entry points for reviewed fixed-width operations. The facade owns coercion,
/// context checks and evidence; the checker never invokes the producer.
#[derive(Clone, Copy, Debug)]
pub struct Extension {
    pub admit: fn(&[i64]) -> bool,
    pub produce: fn(&[i64]) -> Option<i64>,
    pub check: fn(&[i64], i64) -> bool,
    pub condition: &'static str,
    pub claim: &'static str,
    pub budget: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Declaration {
    pub side_conditions: &'static str,
    /// Highest evidence the native implementation can return, not a per-result claim.
    pub evidence: Evidence,
    pub id: &'static str,
    pub name: &'static str,
    pub legacy: &'static str,
    pub parameters: &'static [(&'static str, Type)],
    pub result: Type,
    pub domain: Domain,
    pub unknown: Unknown,
    pub cost: Cost,
    pub owner: &'static str,
    pub checker: Checker,
    pub summary: &'static str,
    pub example: &'static str,
    pub python_example: &'static str,
    pub extension: Option<Extension>,
}

macro_rules! collect {
    ($( $name:ident($($arg:ident: $ty:ident),*) -> $out:ident {
        id: $id:literal, legacy: $legacy:literal, domain: $domain:ident, unknown: $unknown:ident,
        side_conditions: $conditions:literal, evidence: $evidence:ident,
        cost: $cost:ident, owner: $owner:literal, checker: $checker:ident,
        summary: $summary:literal, example: $example:literal, python_example: $python:literal
        $(, extension: { admit: $admit:path, produce: $produce:path, check: $check:path,
            condition: $condition:literal, claim: $claim:literal, budget: $budget:literal })?
    })*) => {
        pub const OPERATIONS: &[Declaration] = &[$(Declaration {
            id: $id, name: stringify!($name), legacy: $legacy,
            parameters: &[$((stringify!($arg), Type::$ty)),*], result: Type::$out,
            domain: Domain::$domain, unknown: Unknown::$unknown,
            side_conditions: $conditions, evidence: Evidence::$evidence, cost: Cost::$cost,
            owner: $owner, checker: Checker::$checker, summary: $summary, example: $example, python_example: $python,
            extension: collect!(@extension $($admit, $produce, $check, $condition, $claim, $budget)?),
        }),*];
    };
    (@extension) => { None };
    (@extension $admit:path, $produce:path, $check:path, $condition:literal, $claim:literal, $budget:literal) => {
        Some(Extension { admit: $admit, produce: $produce, check: $check,
                         condition: $condition, claim: $claim, budget: $budget })
    };
}
operation_declarations!(collect);

pub fn validate(rows: &[Declaration]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut legacy = BTreeSet::new();
    for d in rows {
        let invalid = |field| {
            format!(
                "{}: invalid {field}; see `explain-declaration factor` for an example",
                d.id
            )
        };
        if d.id.split('.').count() < 2
            || !d.id.split('.').all(identifier)
            || d.id.rsplit('.').next() != Some(d.name)
            || !ids.insert(d.id)
        {
            return Err(invalid("operation ID"));
        }
        if !identifier(d.name) || !names.insert(d.name) {
            return Err(invalid("public name"));
        }
        if let Some(ext) = d.extension {
            if !d.id.starts_with("ext.")
                || !d.legacy.is_empty()
                || d.domain != Domain::ExactI64
                || d.unknown != Unknown::RejectOutsideDomain
                || d.cost != Cost::FixedWidth
                || d.checker != Checker::ExtensionExact
                || d.parameters.len() > MAX_EXTENSION_ARGS
                || [ext.condition, ext.claim, ext.budget]
                    .iter()
                    .any(|s| s.trim().is_empty())
            {
                return Err(invalid("extension contract"));
            }
        } else if d.id.starts_with("ext.")
            || d.domain == Domain::ExactI64
            || d.cost == Cost::FixedWidth
            || d.checker == Checker::ExtensionExact
            || !d.legacy.starts_with("sympy.")
            || !d.legacy.split('.').all(identifier)
            || !legacy.insert(d.legacy)
        {
            return Err(invalid("legacy registration"));
        }
        let mut args = BTreeSet::new();
        if d.parameters.is_empty()
            || !d
                .parameters
                .iter()
                .all(|(name, _)| identifier(name) && args.insert(name))
        {
            return Err(invalid("parameter list"));
        }
        if d.domain == Domain::PolynomialInSymbol && d.parameters.len() != 2
            || d.checker == Checker::Differentiate && d.domain != Domain::PolynomialInSymbol
            || d.unknown == Unknown::KeepInput && d.parameters.len() != 1
        {
            return Err(invalid("domain, condition policy or checker signature"));
        }
        // Proof is only available through these exact-checking implementations.
        let exact_proof =
            d.extension.is_some() || (d.id == "polys.gcd" && d.checker == Checker::Greatestness);
        if d.side_conditions.trim().is_empty()
            || (exact_proof && d.evidence != Evidence::Proved)
            || (!exact_proof
                && !matches!(d.evidence, Evidence::Inconclusive | Evidence::Unsupported))
            || (d.checker == Checker::None && d.evidence != Evidence::Unsupported)
        {
            return Err(invalid("side conditions or evidence level"));
        }
        if [d.owner, d.summary, d.example, d.python_example]
            .iter()
            .any(|s| s.trim().is_empty())
        {
            return Err(invalid("owner, summary or example"));
        }
    }
    Ok(())
}

fn identifier(s: &str) -> bool {
    let mut bytes = s.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

pub fn declaration(name: &str) -> Option<&'static Declaration> {
    OPERATIONS.iter().find(|d| d.name == name || d.id == name)
}

impl Declaration {
    pub const fn revision(&self) -> u32 {
        1
    }
}

fn row(d: &Declaration) -> serde_json::Value {
    use serde_json::json;
    let mut value = json!({
        "id": d.id, "revision": d.revision(), "name": d.name, "legacy_registration": d.legacy,
        "parameters": d.parameters.iter().map(|(name, ty)| json!({"name": name, "type": format!("{ty:?}"), "required": true})).collect::<Vec<_>>(),
        "result": format!("{:?}", d.result), "domain": format!("{:?}", d.domain),
        "side_conditions": d.side_conditions, "evidence_level": d.evidence.level(),
        "unknown_conditions": format!("{:?}", d.unknown), "purity": "context_read",
        "determinism": "fixed_context_and_thread_parameters", "context_affinity": "same_context",
        "errors": ["context_mismatch", "unsupported_domain", "budget", "kernel", "verification"],
        "cost": format!("{:?}", d.cost), "owner_lane": d.owner, "checker": format!("{:?}", d.checker),
        "evidence": { "levels": Evidence::ALL.map(Evidence::as_str),
            "completeness_levels": [Completeness::Unknown.as_str()],
            "minimum_parameter": "minimum_evidence", "fails_closed": true,
            "checker": format!("{:?}", d.checker) },
        "trace": d.id == "simplify.simplify", "certificate": d.checker != Checker::None, "summary": d.summary, "example": d.example,
        "surfaces": ["rust", "python_native", "c_schema_v1", "native_docs"], "status": "pilot"
    });
    if d.id == "calculus.integrate" {
        value["evidence"]["additional_verified_domain"] =
            json!("bounded rational arithmetic and entire sin/cos/exp grammar");
    }
    if let Some(audit) = checker_audit::provenance(d.id) {
        value["evidence"]["audit"] = audit;
    }
    if let Some(ext) = d.extension {
        value["status"] = json!("extension");
        value["legacy_registration"] = serde_json::Value::Null;
        value["certificate"] = json!(false);
        value["evidence"]["levels"] = json!(["proved", "unsupported", "failed"]);
        value["side_condition"] = json!(ext.condition);
        value["claim"] = json!(ext.claim);
        value["budget"] = json!(ext.budget);
    }
    value
}

pub fn manifest() -> Result<String, String> {
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(&manifest_value()?).expect("manifest JSON")
    ))
}

/// The validated manifest, for consumers that need its structure rather
/// than the public pretty-printed representation.
pub fn manifest_value() -> Result<serde_json::Value, String> {
    core_typed::validate()?;
    validate(OPERATIONS)?;
    let mut positions = BTreeSet::new();
    for row in Shard::ALL.into_iter().flat_map(Shard::rows) {
        if !positions.insert((row.group, row.slot)) {
            return Err(format!("duplicate registration coordinate: {row:?}"));
        }
    }
    let mut rows: Vec<_> = OPERATIONS
        .iter()
        .map(|d| (d.id, row(d)))
        .chain(agent_rows::OPERATIONS.iter().map(|d| (d.id, d.row())))
        .chain(core_typed::rows().iter().map(|d| (d.id, d.manifest())))
        .collect();
    rows.sort_unstable_by_key(|(id, _)| *id);
    if rows.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err("duplicate operation ID".into());
    }
    Ok(serde_json::json!({
        "schema_version": 1, "operations": rows.into_iter().map(|(_, row)| row).collect::<Vec<_>>(),
        "registrations": Shard::ALL.into_iter().map(|shard| {
            Ok((shard.name(), registrations::manifest_rows(shard.name(), shard.status(), shard.rows())?))
        }).collect::<Result<std::collections::BTreeMap<_, _>, String>>()?,
    }))
}

pub fn explain_declaration(name: &str) -> Result<String, String> {
    if let Some(d) = core_typed::declaration(name) {
        return serde_json::to_string_pretty(&d.manifest()).map_err(|e| e.to_string());
    }
    validate(OPERATIONS)?;
    if let Some(d) = agent_rows::declaration(name) {
        return serde_json::to_string_pretty(&d.row()).map_err(|e| e.to_string());
    }
    let d = declaration(name).ok_or_else(|| {
        format!("unknown declaration {name:?}; try gcd, factor, integrate or simplify")
    })?;
    if d.extension.is_some() {
        return serde_json::to_string_pretty(&row(d)).map_err(|e| e.to_string());
    }
    Ok(format!(
        "{}\n\n{:?}: inputs must share one context. {:?} never authorizes a rewrite on unknown conditions.\nThis native contract is separate from the compatibility registration.\n",
        serde_json::to_string_pretty(&row(d)).expect("declaration JSON"),
        d.domain,
        d.unknown
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorted_manifest_and_diagnostic() {
        let a = manifest().unwrap();
        assert_eq!(a, manifest().unwrap());
        let data: serde_json::Value = serde_json::from_str(&a).unwrap();
        let ids = data["operations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["status"] == "pilot")
            .map(|v| v["id"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(
            ids,
            [
                "calculus.integrate",
                "polys.factor",
                "polys.gcd",
                "simplify.simplify"
            ]
        );
        assert!(
            explain_declaration("polys.factor")
                .unwrap()
                .contains("separate from the compatibility registration")
        );
        assert!(explain_declaration("typo").is_err());
    }

    #[test]
    fn reject_bad_rows_before_export() {
        let first = *declaration("polys.factor").unwrap();
        assert!(
            validate(&[first, first])
                .unwrap_err()
                .contains("operation ID")
        );
        for bogus in [
            Declaration {
                side_conditions: "",
                ..first
            },
            Declaration {
                evidence: Evidence::Failed,
                ..first
            },
            Declaration {
                evidence: Evidence::Proved,
                ..first
            },
            Declaration {
                evidence: Evidence::Checked,
                checker: Checker::Reconstruct,
                ..first
            },
        ] {
            assert!(validate(&[bogus]).unwrap_err().contains("evidence level"));
        }
        let bogus = Declaration {
            parameters: &[("f", Type::Expr), ("f", Type::Expr)],
            ..first
        };
        assert!(validate(&[bogus]).unwrap_err().contains("parameter list"));
        let bogus = Declaration {
            checker: Checker::Differentiate,
            ..first
        };
        assert!(
            validate(&[bogus])
                .unwrap_err()
                .contains("checker signature")
        );
    }
}

mod contributions;
mod registrations;
pub use registrations::{
    INTEGRAL_REGISTRATIONS, POLYNOMIAL_REGISTRATIONS, Registration, RegistrationConditions,
    SIMPLIFY_REGISTRATIONS, Shard,
};

mod surfaces;
pub use surfaces::surfaces;
