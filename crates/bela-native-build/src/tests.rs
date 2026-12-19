use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
static NEXT: AtomicUsize = AtomicUsize::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = env::temp_dir().join(format!(
            "bela-module-list-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn optional_flags_watch_existing_parent_until_created_and_after_deletion() {
    let f = Fixture::new();
    assert_eq!(module_flags_watch(&f.0), f.0);
    assert!(module_flags_watch(&f.0).is_dir());
    f.file("module_flags.txt", "alpha private\n");
    assert_eq!(module_flags_watch(&f.0), f.0.join("module_flags.txt"));
    assert!(module_flags_watch(&f.0).is_file());
    fs::remove_file(f.0.join("module_flags.txt")).unwrap();
    assert_eq!(module_flags_watch(&f.0), f.0);
}

#[test]
fn discovers_sorted_files_and_directories_preserving_flags() {
    let f = Fixture::new();
    f.file("mod.rs", "not another module");
    f.file("zeta.rs", "");
    f.file("alpha/mod.rs", "");
    f.file("alpha/inner.rs", "");
    f.file("ignored/helper.rs", "");
    let text = module_declarations(&f.0, "alpha crate\nzeta private test\n");
    assert!(text.contains("pub(crate) mod alpha;"));
    assert!(text.contains("#[cfg(test)]\nmod zeta;"));
    assert!(text.contains("\nmod zeta;"));
    assert!(text.find("mod alpha;").unwrap() < text.find("mod zeta;").unwrap());
    assert!(!text.contains("mod ignored;"));
    assert!(!text.contains("mod inner;"));
    assert_eq!(text.lines().filter(|line| line.ends_with(';')).count(), 2);
}

#[test]
fn local_policy_and_new_files_need_no_shared_list_edit() {
    let f = Fixture::new();
    f.file("helper.rs", "// native-module: skip\n");
    f.file(
        "beta.rs",
        "// native-module: crate\n// native-module-cfg: test\n",
    );
    let first = module_declarations(&f.0, "beta private\n");
    assert!(!first.contains("mod helper;"));
    assert!(first.contains("pub(crate) mod beta;"));
    f.file("new_op.rs", "");
    let second = module_declarations(&f.0, "beta private\n");
    assert!(second.contains("pub mod new_op;"));
    assert_eq!(second, module_declarations(&f.0, "beta private\n"));
}

#[test]
fn prototype_operations_are_only_linked_under_test_cfg() {
    let fixture = Fixture::new();
    fixture.file(
        "prototype.rs",
        "pub static REGISTERED_TEST_OPS: &[&Op] = &[];\n",
    );
    let output = registered_ops(std::slice::from_ref(&fixture.0), false);
    assert!(output.contains("#[cfg(test)] crate::ops::prototype::REGISTERED_TEST_OPS,"));
    assert!(!output.contains("crate::ops::prototype::REGISTERED,"));
}

#[test]
fn empty_destinations_add_no_operations_or_group_entries() {
    let populated = Fixture::new();
    let empty = Fixture::new();
    populated.file("alpha.rs", "crate::register_ops! { A }\n");
    populated.file("beta.rs", "crate::register_classes! { B }\n");
    empty.file("mod.rs", "// namespace only\n");
    let before = [populated.0.clone()];
    let after = [populated.0.clone(), empty.0.clone()];
    assert_unique_modules(&after);
    assert_eq!(registered_ops(&before, true), registered_ops(&after, true));
    assert_eq!(
        class_definitions(&before, true),
        class_definitions(&after, true)
    );
    assert_eq!(module_declarations(&empty.0, "").lines().count(), 1);
}

#[test]
#[should_panic(expected = "operation module name collision: alpha")]
fn duplicate_facade_names_are_not_silently_shadowed() {
    let a = Fixture::new();
    let b = Fixture::new();
    a.file("alpha.rs", "// native-module: skip\n");
    b.file("alpha/mod.rs", "");
    assert_unique_modules(&[a.0.clone(), b.0.clone()]);
}

#[test]
fn explicit_discovery_map_preserves_every_group_and_key_order() {
    let before = Fixture::new();
    let after = Fixture::new();
    let registers = "crate::register_ops! { OP }\n\
        crate::register_classes! { CLASS }\n\
        crate::register_shapes! { SHAPE }\n\
        crate::register_class_attrs! { ATTR }\n\
        crate::register_value_attrs! { VALUE }\n\
        crate::register_node_kinds! { NODE }\n\
        crate::register_runtime_object_reprs! { REPR }\n\
        crate::register_runtime_extensions! { EXT }\n\
        pub static REGISTERED_TEST_CLASSES: () = ();\n";
    for relative in ["slim_ma1/analytic.rs", "slim_ma1/zebra.rs", "zeta.rs"] {
        before.file(relative, registers);
        after.file(relative, registers);
    }
    before.file("slim_ma1/polymatrix.rs", registers);
    after.file("slim_ma1_polymatrix.rs", registers);
    let a = [before.0.clone()];
    let b = [after.0.clone()];
    assert_eq!(registered_ops(&a, true), registered_ops(&b, true));
    assert_eq!(class_definitions(&a, true), class_definitions(&b, true));
    assert_eq!(
        registered_runtime_extensions(&a),
        registered_runtime_extensions(&b)
    );
    assert_eq!(
        module_path(&after.0, &after.0.join("slim_ma1_polymatrix.rs")),
        "crate::ops::slim_ma1::polymatrix"
    );
    // Neither similar stems nor nested lookalikes are aliases.
    for relative in [
        "slim_ma1_polymatrix_extra.rs",
        "nested/slim_ma1_polymatrix.rs",
    ] {
        let expected = format!(
            "crate::ops::{}",
            relative.trim_end_matches(".rs").replace('/', "::")
        );
        assert_eq!(module_path(&after.0, &after.0.join(relative)), expected);
    }
}

#[test]
fn registrations_merge_across_crates_in_module_path_order() {
    let a = Fixture::new();
    let b = Fixture::new();
    a.file("zeta.rs", "crate::register_ops! { Z }\n");
    a.file("polys/inner.rs", "register_ops! { I }\n");
    b.file("alpha.rs", "crate::register_ops! { A }\n");
    b.file("beta.rs", "crate::register_classes! { B }\n");
    b.file("gamma.rs", "crate::register_runtime_object_reprs! { R }\n");
    let text = registered_ops(&[a.0.clone(), b.0.clone()], true);
    let alpha = text.find("crate::ops::alpha::REGISTERED").unwrap();
    let inner = text.find("crate::ops::polys::inner::REGISTERED").unwrap();
    let zeta = text.find("crate::ops::zeta::REGISTERED").unwrap();
    assert!(text.find("    OPS,").unwrap() < alpha && alpha < inner && inner < zeta);
    let classes = class_definitions(&[a.0.clone(), b.0.clone()], true);
    assert!(classes.contains("crate::ops::beta::REGISTERED_CLASSES"));
    assert!(classes.contains("export_name = \"bela_native_class_groups\""));
    assert!(classes.contains("crate::ops::gamma::REGISTERED_RUNTIME_OBJECT_REPRS"));
    assert!(!classes.contains("export_name = \"bela_native_runtime_object_repr_groups\""));
    let declarations = class_declarations(&b.0);
    // Base-only code must link without any facade representation providers.
    assert!(!declarations.contains("bela_native_runtime_object_repr_groups"));
    assert!(!declarations.contains("REGISTERED_RUNTIME_OBJECT_REPRS"));
}

#[test]
fn mirrored_layout_compiles_nested_modules_and_removes_stale_files() {
    let f = Fixture::new();
    let out = Fixture::new();
    f.file(
        "beta.rs",
        "pub mod inner; pub fn value() -> i32 { inner::value() }",
    );
    f.file("beta/inner.rs", "pub fn value() -> i32 { 42 }");
    f.file("group/mod.rs", "pub mod child;");
    f.file("group/child.rs", "pub fn value() -> i32 { 1 }");
    f.file("special.rs", "#[path=\"helper.rs\"] mod helper;");
    f.file("helper.rs", "pub fn value() -> i32 { 2 }");
    let generated = module_declarations(&f.0, "helper skip\n");
    mirror_sources(&f.0, &out.0);
    out.file("__bela_modules.rs", &generated);
    let wrapper = format!(
        "mod ops {{ include!({:?}); }}",
        out.0.join("__bela_modules.rs").to_string_lossy()
    );
    f.file("wrapper.rs", &wrapper);
    let result = std::process::Command::new("rustc")
        .args(["--edition=2024", "--crate-type=lib"])
        .arg(f.0.join("wrapper.rs"))
        .arg("--out-dir")
        .arg(&out.0)
        .output()
        .expect("rustc module layout fixture");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let target = out.0.join("beta.rs");
    let timestamp = std::time::UNIX_EPOCH + std::time::Duration::from_secs(42);
    fs::File::options()
        .write(true)
        .open(&target)
        .unwrap()
        .set_times(fs::FileTimes::new().set_modified(timestamp))
        .unwrap();
    mirror_sources(&f.0, &out.0);
    assert_eq!(
        fs::metadata(&target).unwrap().modified().unwrap(),
        timestamp
    );
    fs::remove_file(f.0.join("beta/inner.rs")).unwrap();
    mirror_sources(&f.0, &out.0);
    assert!(!out.0.join("beta/inner.rs").exists());
}

#[test]
fn relocated_matrix_shape_keeps_its_logical_registration_path() {
    let root = Path::new("ops");
    assert_eq!(
        module_path(root, &root.join("matrices/construction/shape.rs")),
        "crate::ops::matrices::shape"
    );
}

#[test]
#[should_panic(expected = "duplicate module file")]
fn duplicate_source_forms_fail_closed() {
    let f = Fixture::new();
    f.file("alpha.rs", "");
    f.file("alpha/mod.rs", "");
    module_declarations(&f.0, "");
}
