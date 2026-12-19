use super::*;
use bela_core::Func;
use bela_result_traces::{capture, check, recorder_entries};
fn setup() -> (Context, Expr) {
    crate::test_support::install_subsystems();
    let c = Context::new();
    let x = c.symbol("x");
    (c, x)
}
#[test]
fn disabled_path_never_enters_recorder_even_inside_active_session() {
    let (c, x) = setup();
    let e = c.add_(vec![
        c.pow_(&c.func_(Func::Sin, vec![x.clone()]), &c.integer(2)),
        c.pow_(&c.func_(Func::Cos, vec![x]), &c.integer(2)),
    ]);
    let trace = capture(&e, || {
        crate::build::clear_memos();
        let before = recorder_entries();
        let _ = c.fu(&e)?;
        let _ = c.trigsimp(&e, "matching", false)?;
        let r = c.simplify(&e, SimplifyOpts::default())?;
        assert_eq!(
            recorder_entries(),
            before,
            "disabled path consulted recorder/TLS"
        );
        Ok(r)
    })
    .unwrap();
    assert!(trace.steps.is_empty());
}
#[test]
fn fu_rules_and_strategies_are_observed_and_checked() {
    let (c, x) = setup();
    let tan = c.func_(Func::Tan, vec![x]);
    let trace = rule(&c, &tan, "TR2").unwrap();
    assert_eq!(trace.result, c.fu_rule("TR2", &tan, 4, false).unwrap());
    assert!(trace.steps.iter().any(|s| s.rule == "fu.TR2"));
    let report = check::check(&c, &trace, check::Options::default()).unwrap();
    assert!(
        report.steps.iter().all(|s| s.status == "consistent"),
        "{report:?}"
    );
    let trace = fu(&c, &tan).unwrap();
    assert_eq!(trace.result, c.fu(&tan).unwrap());
}
#[test]
fn simplify_and_trigsimp_match_standard_paths_and_record_candidates() {
    let (c, x) = setup();
    let sx = c.func_(Func::Sin, vec![x.clone()]);
    let cx = c.func_(Func::Cos, vec![x]);
    let e = c.add_(vec![c.pow_(&sx, &c.integer(2)), c.pow_(&cx, &c.integer(2))]);
    for (trace, result) in [
        (
            simplify(&c, &e).unwrap(),
            c.simplify(&e, SimplifyOpts::default()).unwrap(),
        ),
        (
            trigsimp(&c, &e).unwrap(),
            c.trigsimp(&e, "matching", false).unwrap(),
        ),
    ] {
        assert_eq!(trace.result, result);
        assert!(!trace.steps.is_empty());
        assert!(!trace.truncated);
        assert!(trace.text(&c).contains("Trace v1"));
    }
    let e = c.div_(
        &c.sub_(&c.pow_(&c.symbol("z"), &c.integer(2)), &c.integer(1)),
        &c.sub_(&c.symbol("z"), &c.integer(1)),
    );
    let trace = simplify(&c, &e).unwrap();
    assert!(
        trace
            .steps
            .iter()
            .any(|s| s.rule == "simplify.cancel" || s.rule == "simplify.factor_terms")
    );
}
