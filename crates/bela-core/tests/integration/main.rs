//! bela-core integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Kernel-only tests share this process. Tests that register process-wide
//! providers or hooks re-execute in fresh processes from the same binary.
mod calculus_primitives;
mod f1_uninstalled;
mod indexed_analysis_absent;
mod interner_races;
mod loud_hooks;
mod native_dict_order;
mod old_fact_provider_absent;
mod properties;
mod rewrite_kernel_contract;
mod series_kernel_support;

mod matrix_entry_regions;
mod missing_hook_retry;
mod rewrite_subject_contract;

// These tests change process-wide hooks. Re-enter only the named test in
// a fresh process so the kernel-only tests continue to see absent providers.
fn run_with_hooks_in_child(name: &str, body: fn()) {
    const CHILD_TEST: &str = "BELA_CORE_ISOLATED_INTEGRATION";
    if std::env::var_os(CHILD_TEST).as_deref() == Some(std::ffi::OsStr::new(name)) {
        body();
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
        .args(["--exact", name, "--nocapture"])
        .env(CHILD_TEST, name)
        .output()
        .expect("start isolated integration test");
    print!("{}", String::from_utf8_lossy(&output.stdout));
    eprint!("{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{name}: {}", output.status);
}

macro_rules! isolated_test {
    ($module:ident, $test:ident) => {
        #[test]
        fn $test() {
            run_with_hooks_in_child(stringify!($test), $module::$test);
        }
    };
}
isolated_test!(matrix_entry_regions, matrix_entry_region_guards);
isolated_test!(
    missing_hook_retry,
    a_missing_fact_query_can_be_retried_after_registration
);
isolated_test!(
    rewrite_subject_contract,
    rewritten_arguments_flow_inside_out_and_errors_stop_the_walk
);
