//! bela-native integration tests, one module per former test file, linked
//! as one binary (a link per file dominated test build time and disk).
//! Tests that install process-wide engine providers re-execute themselves
//! in fresh processes, so other tests still run without those providers.

// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

mod batch10_matrix_composition;
mod coverage_d17_coset_copy;
mod coverage_d1_cnf_fold;
mod coverage_d26_update_argset;
mod coverage_d27_common_candidates;
mod coverage_d2_cnf_apply;
mod coverage_d3_fact_keys;
mod coverage_d4_sat_check;
mod coverage_d5_lra_predargs;
mod coverage_d6_register_many;
mod coverage_d7_holo_singularics;
mod finite_field_registry;
mod physics_vector_records;
mod po3_generator_plan;
mod retained_expression_keys;

mod verified_results;

// Re-enter only the named test. The engine installs process-wide providers;
// running its checks here would change the environment of the other tests.
fn run_with_engine_in_child(name: &str, body: fn()) {
    const CHILD_TEST: &str = "BELA_NATIVE_ISOLATED_INTEGRATION";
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

// Retain the standalone test names, including --exact filters.
macro_rules! engine_test {
    ($name:ident) => {
        #[test]
        fn $name() {
            run_with_engine_in_child(stringify!($name), verified_results::$name);
        }
    };
}
engine_test!(verified_corpus);
