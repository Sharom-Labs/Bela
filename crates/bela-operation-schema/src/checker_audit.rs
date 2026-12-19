//! reference audits. These document the campaign slice, not a claim
//! that the offline SymPy/Arb oracle is linked into the native server.
use serde_json::{Value, json};

type Promotion = (&'static str, &'static str, &'static [(&'static str, u32)]);

pub(crate) fn provenance(id: &str) -> Option<Value> {
    let promotion: Option<Promotion> = match id {
        "polys.factor_list" => Some((
            "poly_hunt/audit.py",
            "poly_cert::tests::polynomial_hunt_mutation_audit",
            &[("unit", 24), ("reducible-factor", 24)],
        )),
        "polys.sqf_list" => Some((
            "poly_hunt/audit.py",
            "poly_cert::tests::polynomial_hunt_mutation_audit",
            &[("unit", 24), ("repeated-block", 24)],
        )),
        "polys.cofactors" | "polys.gcd" => Some((
            "poly_hunt/audit.py",
            "poly_cert::tests::polynomial_hunt_mutation_audit",
            &[("nonmaximal-gcd", 24), ("wrong-cofactor", 24)],
        )),
        "polys.resultant" => Some((
            "poly_hunt/audit.py",
            "poly_cert::tests::polynomial_hunt_mutation_audit",
            &[("resultant-sign", 24)],
        )),
        "matrix.inv" | "matrix.eigenvals" | "matrix.lu" | "matrix.cholesky" => Some((
            "matrix_hunt/audit.py",
            "matrix::coverage_audit::matrix_hunt_mutation_audit",
            &[("wrong-result", 1024)],
        )),
        "matrix.jordan_form" => Some((
            "exact_matrix_hunt/audit.py",
            "matrix::coverage_audit::matrix_hunt_mutation_audit",
            &[("wrong-jordan-form", 6)],
        )),
        "solvers.linear_solve" => Some((
            "matrix_hunt/audit.py",
            "families::rank_nullity_hunt_mutation_audit",
            &[("rank", 1024), ("nullity", 1024), ("particular", 1024)],
        )),
        "simplify.check_equivalence" => Some((
            "simplify_hunt/audit.py",
            "point_checks::branch_hunt_mutation_audit",
            &[
                ("real-delta", 368),
                ("imaginary-delta", 368),
                ("power-merge", 10),
                ("power-split", 10),
                ("log-merge", 10),
                ("log-split", 10),
                ("domain-or-nonfinite", 5),
            ],
        )),
        "calculus.series" => Some((
            "series_hunt/audit.py",
            "local::coverage_audit::analytic_hunt_mutation_audit",
            &[("coefficient", 48), ("order", 48), ("side", 48)],
        )),
        "calculus.limit" => Some((
            "limit_hunt/replay.py",
            "local::coverage_audit::analytic_hunt_mutation_audit",
            &[
                ("pole-direction", 170),
                ("finite-shift", 170),
                ("wrong-infinity", 170),
            ],
        )),
        _ => None,
    };
    if let Some((source, test, kinds)) = promotion {
        let counts = kinds
            .iter()
            .map(|(k, n)| ((*k).to_owned(), json!(n)))
            .collect::<serde_json::Map<_, _>>();
        let n = kinds.iter().map(|(_, n)| n).sum::<u32>();
        return Some(
            json!({"source":format!("just/fuzzing/{source}"),"native":{"crate":"bela-result-checkers","test":test,"mutants":n,"rejected":n,"kinds":counts},"scope":"Rust promotion audit for admitted certificate fragment"}),
        );
    }
    if id == "units.convert_to" {
        return Some(
            json!({"native":{"crate":"bela-physics","test":"unit_conversion_mutations","mutants":337,"rejected":337,"kinds":{"shifted_scale":112,"opposite_sign":112,"wrong_dimension":112,"dropped_affine_offset":1}},"scope":"exact scale and dimension vectors on the admitted units grammar"}),
        );
    }
    let (source, kinds): (&str, &[(&str, u32)]) = match id {
        "solvers.solve" => (
            "solve_hunt/audit.py",
            &[
                ("insert-cancelled-pole", 96),
                ("positive-assumption", 1),
                ("ball-nonzero", 1),
            ],
        ),
        "solvers.solveset" => (
            "solve_hunt/audit.py",
            &[
                ("drop-real-root", 96),
                ("duplicate-for-missing", 96),
                ("shift-root", 96),
                ("nonreal-in-real-domain", 96),
                ("drop-complex-root", 96),
            ],
        ),
        "polys.roots" => ("solve_hunt/audit.py", &[("wrong-multiplicity", 96)]),
        "calculus.limit" => (
            "limit_hunt/replay.py",
            &[
                ("shift finite limit", 168),
                ("reverse side", 168),
                ("wrong infinity", 168),
                ("false convergence", 2),
            ],
        ),
        "calculus.series" => (
            "limit_hunt/replay.py",
            &[
                ("lower coefficient", 168),
                ("flat term invented", 1),
                ("false remainder order", 1),
                ("wrong expansion point", 1),
            ],
        ),
        "calculus.integrate_definite" => (
            "calculus_hunt/audit.py",
            &[
                ("offset", 250),
                ("reversed", 250),
                ("endpoint", 250),
                ("missing", 250),
            ],
        ),
        "calculus.integrate" | "calculus.diff" | "simplify.simplify" | "simplify.trigsimp"
        | "algebra.expand" | "polys.factor" => (
            "calculus_hunt/audit.py",
            &[
                ("missing", 250),
                ("reversed", 250),
                ("scale", 250),
                ("spurious", 250),
            ],
        ),
        "simplify.full_simplify" => return native(id).map(|run| json!({"native": run})),
        _ => return None,
    };
    let mutants: u32 = kinds.iter().map(|(_, n)| n).sum();
    let kinds: serde_json::Map<String, Value> = kinds
        .iter()
        .map(|(k, n)| (k.to_string(), json!(n)))
        .collect();
    let mut audit = json!({"source":format!("just/fuzzing/{source}"), "revision":"bb1a3cf5f",
        "mutants":mutants,"rejected":mutants,"reject_rate":1.0,"kinds":kinds,
        "scope":"offline reference oracle; native checker admits only independently certified fragments"});
    audit["native"] = native(id).expect("native audit for every published fragment");
    Some(audit)
}

fn native(id: &str) -> Option<Value> {
    static GRID: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let kinds = GRID
        .get_or_init(|| {
            serde_json::from_str(include_str!("native_audit.json")).expect("valid native audit")
        })
        .get(id)?;
    let mutants: u64 = kinds
        .as_object()?
        .values()
        .map(|n| n.as_u64().expect("mutation count"))
        .sum();
    Some(
        json!({"source":"historical external-claim audit", "interface":"retired local server", "kinds":kinds, "mutants":mutants, "rejected":mutants, "reject_rate":1.0}),
    )
}
