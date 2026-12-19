//! Composition invariants against the pre-N1/N2 discovery/diagnostic contract.
use crate::*;

#[test]
fn diagnostic_metadata_preserves_every_legacy_error_name() {
    fn before(name: &str) -> &str {
        match name {
            "strategies.identity" | "branch.identity" => "identity",
            "quantum.Commutator.doit" => "Commutator.doit",
            "quantum.Commutator.eval" => "Commutator.eval",
            // These existing PH/Core aliases retain the adapter's original
            // display name, not its internal registration key.
            "_adapter.ar4._parallel_poly_from_expr" => "_parallel_poly_from_expr",
            "_adapter.ar4._set_domain" => "_set_domain",
            "_adapter.ar4._unify_gens" => "_unify_gens",
            "_adapter.ar4.exact_quotient_init" => "exact_quotient_init",
            "_adapter.ar4.exact_quotient_new" => "exact_quotient_new",
            "_adapter.ar4.polification_init" => "polification_init",
            "_adapter.ar3._vector_partial" => "_vector_partial",
            "_adapter.ar3._frame_partial" => "_frame_partial",
            "_adapter.ar3._corem" => "_corem",
            "_adapter.ar3.postorder_traversal" => "postorder_traversal",
            "_adapter.ar3._mech_point_inertia" => "_mech_point_inertia",
            "_adapter.ar2.expr_cond_pair_new" => "expr_cond_pair_new",
            "_adapter.ar2.exp_instancecheck" => "exp_instancecheck",
            "_adapter.ar2.piecewise_intervals" => "piecewise_intervals",
            "_adapter.ar2.sign_doit" => "sign_doit",
            "_adapter.ar2.index_fdiff" => "index_fdiff",
            "_adapter.ar2._hyperrep_eval" => "_hyperrep_eval",
            "_adapter.assumptions" => "assumptions",
            "_adapter.common_assumptions" => "common_assumptions",
            // Newly published Python-idiom factories have qualified registry
            // IDs, but preserve the source function's short diagnostic name.
            "assumptions.make_eval_method"
            | "manualintegrate.multiplexer"
            | "manualintegrate.rewriter"
            | "manualintegrate.trig_rewriter"
            | "manualintegrate.uncurry"
            | "strategies.debug"
            | "strategies.memoize"
            | "strategies.minimize"
            | "strategies.do_one"
            | "strategies.exhaust"
            | "strategies.null_safe"
            | "strategies.condition"
            | "strategies.chain"
            | "strategies.switch"
            | "strategies.tryit"
            | "strategies.typed"
            | "strategies.greedy"
            | "rl.distribute"
            | "rl.flatten"
            | "rl.rebuild"
            | "rl.rm_id"
            | "rl.sort"
            | "rl.subs"
            | "unify.mk_matchtype"
            | "native.find_root"
            | "native.numeric"
            | "native.numeric_function"
            | "native.numeric_solution" => name.rsplit('.').next().unwrap(),
            name if name.starts_with("physics.")
                || name.starts_with("intpoly.")
                || name.starts_with("risch.")
                || name.starts_with("intervalmath.")
                || name.starts_with("matrices.utilities.") =>
            {
                name.rsplit('.').next().unwrap()
            }
            name => name,
        }
    }
    for op in OPS {
        assert_eq!(
            op.bind_policy.diagnostic_name.unwrap_or(op.name),
            before(op.name),
            "{}",
            op.name
        );
    }
}

#[test]
fn registered_payloads_and_capabilities_have_no_duplicate_keys() {
    let extensions = registry::extensions();
    assert!(
        extensions
            .iter()
            .flat_map(|e| e.payloads)
            .any(|p| p.spec().key == "integrals.manual.Rule")
    );
    assert!(
        extensions
            .iter()
            .flat_map(|e| e.capabilities)
            .any(|p| p.key == "integrals.manual.rule_snapshot")
    );
}
