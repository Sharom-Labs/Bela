//! Build-script support shared by the bela-native crates (included with
//! `#[path]` by each crate's build.rs; installed by `just/native/split_native.py`).
//!
//! - Every crate holding operation modules discovers its top-level
//!   `src/ops` modules from the filesystem ([`write_modules`]): a new module
//!   never edits a shared list. Legacy flags in the crate's
//!   `module_flags.txt` keep cfg/skip; new modules default to public and
//!   may put `// native-module: private|crate|skip` and
//!   `// native-module-cfg: test` in their own file.
//! - The facade (`bela-native`) collects every crate's `register_ops!` and
//!   `register_classes!`-style groups into `registered_ops.rs` and
//!   `registered_classes.rs` ([`registered_ops`], [`registered_classes`]),
//!   in module-path order across all crates, and exports them to the base
//!   crate through link-time hooks (`bela_native_*` symbols).
#![allow(dead_code)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

pub fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Exact physical paths relative to src/ops -> stable logical discovery keys.
/// Unlisted files keep their ordinary module path. This affects registration
/// discovery only, not Rust module declarations or the existing key sort.
/// N16 can extend this table when another shared logical namespace is split.
const DISCOVERY_PATHS: &[(&str, &str)] = &[
    // N16 physical buckets retain the original registration identities.
    ("polys/agca/agca.rs", "polys::agca"),
    ("polys/agca/agca_abstract18.rs", "polys::agca_abstract18"),
    ("polys/agca/agca_data16.rs", "polys::agca_data16"),
    ("polys/agca/agca_element24.rs", "polys::agca_element24"),
    (
        "polys/agca/agca_element_sequence13.rs",
        "polys::agca_element_sequence13",
    ),
    ("polys/agca/agca_elements.rs", "polys::agca_elements"),
    (
        "polys/agca/agca_hom_object27.rs",
        "polys::agca_hom_object27",
    ),
    ("polys/agca/agca_homs.rs", "polys::agca_homs"),
    ("polys/agca/agca_ideal13.rs", "polys::agca_ideal13"),
    (
        "polys/agca/agca_ideal_impl13.rs",
        "polys::agca_ideal_impl13",
    ),
    (
        "polys/agca/agca_ideal_support13.rs",
        "polys::agca_ideal_support13",
    ),
    ("polys/agca/agca_shapes.rs", "polys::agca_shapes"),
    (
        "polys/agca/quotient_constructor13.rs",
        "polys::quotient_constructor13",
    ),
    ("polys/algorithms/benchmarks.rs", "polys::benchmarks"),
    (
        "polys/algorithms/builtin_dict22.rs",
        "polys::builtin_dict22",
    ),
    ("polys/algorithms/cheap25_more.rs", "polys::cheap25_more"),
    ("polys/algorithms/dispersion.rs", "polys::dispersion"),
    ("polys/algorithms/dup_sequences.rs", "polys::dup_sequences"),
    ("polys/algorithms/factor.rs", "polys::factor"),
    ("polys/algorithms/funcs.rs", "polys::funcs"),
    ("polys/algorithms/gcd.rs", "polys::gcd"),
    ("polys/algorithms/interpolate.rs", "polys::interpolate"),
    ("polys/algorithms/lead.rs", "polys::lead"),
    ("polys/algorithms/partfrac.rs", "polys::partfrac"),
    ("polys/algorithms/polyfuncs.rs", "polys::polyfuncs"),
    ("polys/algorithms/random.rs", "polys::random"),
    ("polys/algorithms/slot_pickle9.rs", "polys::slot_pickle9"),
    ("polys/algorithms/special.rs", "polys::special"),
    ("polys/algorithms/subresultants.rs", "polys::subresultants"),
    (
        "polys/dense/models/dense_struct26.rs",
        "polys::dense_struct26",
    ),
    ("polys/dense/models/dmf_object9.rs", "polys::dmf_object9"),
    (
        "polys/dense/models/dmf_protocol9.rs",
        "polys::dmf_protocol9",
    ),
    (
        "polys/dense/models/dmp_protocol22.rs",
        "polys::dmp_protocol22",
    ),
    (
        "polys/dense/models/dmp_reflected27.rs",
        "polys::dmp_reflected27",
    ),
    (
        "polys/domains/compound_domain_owned.rs",
        "polys::compound_domain_owned",
    ),
    (
        "polys/domains/domain_element_object9.rs",
        "polys::domain_element_object9",
    ),
    (
        "polys/domains/domain_extension47.rs",
        "polys::domain_extension47",
    ),
    ("polys/domains/domain_fields48.rs", "polys::domain_fields48"),
    ("polys/domains/domain_index49.rs", "polys::domain_index49"),
    (
        "polys/domains/domain_protocol46.rs",
        "polys::domain_protocol46",
    ),
    ("polys/domains/domain_scalar.rs", "polys::domain_scalar"),
    ("polys/domains/domains.rs", "polys::domains"),
    ("polys/domains/gaussian.rs", "polys::gaussian"),
    (
        "polys/domains/gaussian_print64.rs",
        "polys::gaussian_print64",
    ),
    (
        "polys/domains/gaussian_protocol51.rs",
        "polys::gaussian_protocol51",
    ),
    (
        "polys/domains/ground_placeholders9.rs",
        "polys::ground_placeholders9",
    ),
    (
        "polys/domains/integer_powerable9.rs",
        "polys::integer_powerable9",
    ),
    (
        "polys/domains/modular_protocol62.rs",
        "polys::modular_protocol62",
    ),
    ("polys/galois/galois.rs", "polys::galois"),
    ("polys/galois/gf_raw8.rs", "polys::gf_raw8"),
    ("polys/groebner/distributed.rs", "polys::distributed"),
    ("polys/groebner/groebner.rs", "polys::groebner"),
    ("polys/groebner/groebner_tools.rs", "polys::groebner_tools"),
    ("polys/matrices/ddm_object10.rs", "polys::ddm_object10"),
    ("polys/matrices/dm_algos.rs", "polys::dm_algos"),
    ("polys/matrices/dm_arith.rs", "polys::dm_arith"),
    ("polys/matrices/dm_solve9.rs", "polys::dm_solve9"),
    ("polys/matrices/eigen.rs", "polys::eigen"),
    ("polys/matrices/linear_systems.rs", "polys::linear_systems"),
    (
        "polys/matrices/matrix_helpers8.rs",
        "polys::matrix_helpers8",
    ),
    (
        "polys/matrices/matrix_model_snapshot10.rs",
        "polys::matrix_model_snapshot10",
    ),
    (
        "polys/matrices/matrix_traversal17.rs",
        "polys::matrix_traversal17",
    ),
    ("polys/matrices/sdm_object10.rs", "polys::sdm_object10"),
    (
        "polys/numberfields/nf_algebraic_field9.rs",
        "polys::nf_algebraic_field9",
    ),
    (
        "polys/numberfields/nf_algebraic_number9.rs",
        "polys::nf_algebraic_number9",
    ),
    (
        "polys/numberfields/nf_algebraic_support9.rs",
        "polys::nf_algebraic_support9",
    ),
    (
        "polys/numberfields/nf_algint_powers9.rs",
        "polys::nf_algint_powers9",
    ),
    (
        "polys/numberfields/nf_algint_support9.rs",
        "polys::nf_algint_support9",
    ),
    (
        "polys/numberfields/nf_endomorphisms9.rs",
        "polys::nf_endomorphisms9",
    ),
    (
        "polys/numberfields/nf_homomorphisms9.rs",
        "polys::nf_homomorphisms9",
    ),
    (
        "polys/numberfields/nf_inner_endomorphism9.rs",
        "polys::nf_inner_endomorphism9",
    ),
    ("polys/numberfields/nf_module9.rs", "polys::nf_module9"),
    (
        "polys/numberfields/nf_module_element9.rs",
        "polys::nf_module_element9",
    ),
    (
        "polys/numberfields/nf_module_endomorphism9.rs",
        "polys::nf_module_endomorphism9",
    ),
    (
        "polys/numberfields/nf_module_helpers9.rs",
        "polys::nf_module_helpers9",
    ),
    ("polys/numberfields/nf_modules.rs", "polys::nf_modules"),
    (
        "polys/numberfields/nf_morphism_support9.rs",
        "polys::nf_morphism_support9",
    ),
    (
        "polys/numberfields/nf_power_basis9.rs",
        "polys::nf_power_basis9",
    ),
    (
        "polys/numberfields/nf_power_element9.rs",
        "polys::nf_power_element9",
    ),
    (
        "polys/numberfields/nf_rational_helpers9.rs",
        "polys::nf_rational_helpers9",
    ),
    (
        "polys/numberfields/nf_resolvent_helpers.rs",
        "polys::nf_resolvent_helpers",
    ),
    ("polys/numberfields/nf_subfield.rs", "polys::nf_subfield"),
    (
        "polys/numberfields/nf_submodule9.rs",
        "polys::nf_submodule9",
    ),
    (
        "polys/numberfields/nf_value_bridge9.rs",
        "polys::nf_value_bridge9",
    ),
    ("polys/numberfields/numberfields.rs", "polys::numberfields"),
    ("polys/numberfields/resolvent8.rs", "polys::resolvent8"),
    ("polys/ordering/module_order23.rs", "polys::module_order23"),
    (
        "polys/ordering/monomial_object9.rs",
        "polys::monomial_object9",
    ),
    (
        "polys/ordering/monomial_objects.rs",
        "polys::monomial_objects",
    ),
    ("polys/ordering/monomial_state.rs", "polys::monomial_state"),
    ("polys/ordering/order_getter9.rs", "polys::order_getter9"),
    ("polys/ordering/order_object15.rs", "polys::order_object15"),
    ("polys/polytools/constructors.rs", "polys::constructors"),
    (
        "polys/polytools/container_polys.rs",
        "polys::container_polys",
    ),
    ("polys/polytools/methods.rs", "polys::methods"),
    ("polys/polytools/methods_extra.rs", "polys::methods_extra"),
    ("polys/polytools/methods_more.rs", "polys::methods_more"),
    ("polys/polytools/options.rs", "polys::options"),
    ("polys/polytools/polify.rs", "polys::polify"),
    (
        "polys/polytools/poly_dispatch28.rs",
        "polys::poly_dispatch28",
    ),
    ("polys/polytools/poly_new.rs", "polys::poly_new"),
    ("polys/polytools/poly_terms25.rs", "polys::poly_terms25"),
    ("polys/polytools/poly_views.rs", "polys::poly_views"),
    ("polys/polytools/polyutils.rs", "polys::polyutils"),
    ("polys/rings/compatibility10.rs", "polys::compatibility10"),
    (
        "polys/rings/element_as_expr22.rs",
        "polys::element_as_expr22",
    ),
    ("polys/rings/element_copy8.rs", "polys::element_copy8"),
    ("polys/rings/element_state.rs", "polys::element_state"),
    ("polys/rings/field_general14.rs", "polys::field_general14"),
    (
        "polys/rings/fraction_element_general14.rs",
        "polys::fraction_element_general14",
    ),
    ("polys/rings/fraction_expr61.rs", "polys::fraction_expr61"),
    ("polys/rings/fraction_methods.rs", "polys::fraction_methods"),
    ("polys/rings/fraction_views60.rs", "polys::fraction_views60"),
    ("polys/rings/oldring_data19.rs", "polys::oldring_data19"),
    ("polys/rings/parent_methods.rs", "polys::parent_methods"),
    ("polys/rings/parent_protocol.rs", "polys::parent_protocol"),
    ("polys/rings/parents.rs", "polys::parents"),
    ("polys/rings/ring_equality59.rs", "polys::ring_equality59"),
    ("polys/rings/ring_gcd.rs", "polys::ring_gcd"),
    ("polys/rings/ring_general14.rs", "polys::ring_general14"),
    ("polys/rings/rings.rs", "polys::rings"),
    ("polys/roots/intervals.rs", "polys::intervals"),
    ("polys/roots/mobius_roots.rs", "polys::mobius_roots"),
    ("polys/roots/polyroots.rs", "polys::polyroots"),
    ("polys/roots/rootof_class.rs", "polys::rootof_class"),
    ("polys/roots/roots.rs", "polys::roots"),
    ("polys/roots/rootsum.rs", "polys::rootsum"),
    ("polys/series/puiseux.rs", "polys::puiseux"),
    (
        "polys/series/puiseux_general14.rs",
        "polys::puiseux_general14",
    ),
    ("polys/series/ring_series.rs", "polys::ring_series"),
    ("polys/sparse/sparse_add22.rs", "polys::sparse_add22"),
    ("polys/sparse/sparse_checks38.rs", "polys::sparse_checks38"),
    (
        "polys/sparse/sparse_compare42.rs",
        "polys::sparse_compare42",
    ),
    (
        "polys/sparse/sparse_conversion30.rs",
        "polys::sparse_conversion30",
    ),
    ("polys/sparse/sparse_degree43.rs", "polys::sparse_degree43"),
    (
        "polys/sparse/sparse_degrees44.rs",
        "polys::sparse_degrees44",
    ),
    (
        "polys/sparse/sparse_element_general14.rs",
        "polys::sparse_element_general14",
    ),
    ("polys/sparse/sparse_ground55.rs", "polys::sparse_ground55"),
    ("polys/sparse/sparse_imul22.rs", "polys::sparse_imul22"),
    (
        "polys/sparse/sparse_inequality58.rs",
        "polys::sparse_inequality58",
    ),
    (
        "polys/sparse/sparse_leading41.rs",
        "polys::sparse_leading41",
    ),
    ("polys/sparse/sparse_map26.rs", "polys::sparse_map26"),
    ("polys/sparse/sparse_mul22.rs", "polys::sparse_mul22"),
    ("polys/sparse/sparse_power22.rs", "polys::sparse_power22"),
    (
        "polys/sparse/sparse_printing38.rs",
        "polys::sparse_printing38",
    ),
    ("polys/sparse/sparse_raw8.rs", "polys::sparse_raw8"),
    (
        "polys/sparse/sparse_remainder56.rs",
        "polys::sparse_remainder56",
    ),
    ("polys/sparse/sparse_scalar39.rs", "polys::sparse_scalar39"),
    ("polys/sparse/sparse_square22.rs", "polys::sparse_square22"),
    ("polys/sparse/sparse_views40.rs", "polys::sparse_views40"),
    // PH5 contributes shape attributes through T2's physical owner path.
    ("matrices/construction/shape.rs", "matrices::shape"),
    // prep-N17: the operation stays in calculus; its Risch codec does not move.
    ("slim_ma1_polymatrix.rs", "slim_ma1::polymatrix"),
];

/// `crate::ops::polys::foo` for `src/ops/polys/foo.rs` (or `.../foo/mod.rs`).
pub fn module_path(ops: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(ops).expect("file under src/ops");
    for &(physical, logical) in DISCOVERY_PATHS {
        if rel == Path::new(physical) {
            return format!("crate::ops::{logical}");
        }
    }
    let mut parts: Vec<String> = rel
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    let last = parts.pop().expect("file name");
    let stem = last.trim_end_matches(".rs");
    if stem != "mod" {
        parts.push(stem.to_owned());
    }
    let mut path = String::from("crate::ops");
    for p in parts {
        path.push_str("::");
        path.push_str(&p);
    }
    path
}

pub fn registers_with(text: &str, macro_name: &str) -> bool {
    text.lines().any(|line| {
        let line = line.strip_prefix("crate::").unwrap_or(line);
        line.starts_with(macro_name)
    })
}

/// Every module under `dirs` (each a crate's `src/ops`) that invokes
/// `macro_name`, as sorted `crate::ops::...` paths.
pub fn modules_registering(dirs: &[PathBuf], macro_name: &str) -> Vec<String> {
    let mut modules = Vec::new();
    for ops in dirs {
        let mut files = Vec::new();
        rust_files(ops, &mut files);
        for f in files {
            if fs::read_to_string(&f).is_ok_and(|t| registers_with(&t, macro_name)) {
                modules.push(module_path(ops, &f));
            }
        }
    }
    modules.sort();
    modules
}

/// (macro, list static, item, element type, hook symbol)
pub const CLASS_LISTS: [(&str, &str, &str, &str, &str); 6] = [
    (
        "register_classes!",
        "CLASS_GROUPS",
        "REGISTERED_CLASSES",
        "crate::object::class::ClassSpec",
        "bela_native_class_groups",
    ),
    (
        "register_shapes!",
        "SHAPE_GROUPS",
        "REGISTERED_SHAPES",
        "crate::object::class::Shape",
        "bela_native_shape_groups",
    ),
    (
        "register_class_attrs!",
        "CLASS_ATTR_GROUPS",
        "REGISTERED_CLASS_ATTRS",
        "crate::object::class::ClassAttrs",
        "bela_native_class_attr_groups",
    ),
    (
        "register_value_attrs!",
        "VALUE_ATTR_GROUPS",
        "REGISTERED_VALUE_ATTRS",
        "crate::object::value::ValueAttrs",
        "bela_native_value_attr_groups",
    ),
    (
        "register_node_kinds!",
        "NODE_KIND_GROUPS",
        "REGISTERED_NODE_KINDS",
        "crate::object::class::NodeKind",
        "bela_native_node_kind_groups",
    ),
    (
        "register_runtime_object_reprs!",
        "RUNTIME_OBJECT_REPR_GROUPS",
        "REGISTERED_RUNTIME_OBJECT_REPRS",
        "crate::runtime_object::Repr",
        "bela_native_runtime_object_repr_groups",
    ),
];

pub const OP_TABLE_SYMBOL: &str = "bela_native_op_table";

/// The group lists as exported definitions (facade, or a base test build).
/// Modules whose classes register in test builds only (their tests run in
/// the facade's test binary): `pub static REGISTERED_TEST_CLASSES`.
pub const TEST_CLASSES: &str = "pub static REGISTERED_TEST_CLASSES";

/// `cfg`: `None` for one unconditional list, `Some(true)` for the test-build
/// list (with test-only class groups, in module-path order), `Some(false)`
/// for the other.
fn class_list(dirs: &[PathBuf], export: bool, cfg: Option<bool>) -> String {
    let mut text = String::new();
    for (macro_name, list, item, ty, symbol) in CLASS_LISTS {
        match cfg {
            Some(true) => text.push_str("#[cfg(test)]\n"),
            Some(false) => text.push_str("#[cfg(not(test))]\n"),
            None => {}
        }
        if export && list != "RUNTIME_OBJECT_REPR_GROUPS" {
            writeln!(text, "#[unsafe(export_name = \"{symbol}\")]").unwrap();
        }
        writeln!(text, "pub static {list}: &[&[&{ty}]] = &[").unwrap();
        let mut entries: Vec<(String, &str)> = modules_registering(dirs, macro_name)
            .into_iter()
            .map(|m| (m, item))
            .collect();
        if cfg != Some(false) && macro_name == "register_classes!" {
            for m in modules_registering(dirs, TEST_CLASSES) {
                entries.push((m, "REGISTERED_TEST_CLASSES"));
            }
            entries.sort();
        }
        for (m, item) in entries {
            writeln!(text, "    {m}::{item},").unwrap();
        }
        text.push_str("];\n");
    }
    text
}

/// The group lists as exported definitions (the facade: one list for its
/// test build, one for every other).
pub fn class_definitions(dirs: &[PathBuf], export: bool) -> String {
    let mut text = class_list(dirs, export, Some(false));
    text.push_str(&class_list(dirs, export, Some(true)));
    text
}

/// The base crate's view of the group lists: link-time hooks defined by the
/// facade. A test build of the base crate (no facade) defines them from the
/// base crate's own modules.
pub fn class_declarations(own: &Path) -> String {
    let mut text = String::from(
        "// Generated by build_support.rs: the facade defines these groups.\n\
         unsafe extern \"Rust\" {\n",
    );
    for (_, list, _, ty, symbol) in CLASS_LISTS {
        if list == "RUNTIME_OBJECT_REPR_GROUPS" {
            continue;
        }
        writeln!(text, "    #[link_name = \"{symbol}\"]").unwrap();
        writeln!(
            text,
            "    safe static {list}: &'static [&'static [&'static {ty}]];"
        )
        .unwrap();
    }
    text.push_str("}\n#[cfg(test)]\nmod registered_for_tests {\n");
    text.push_str(&class_list(&[own.to_path_buf()], true, None));
    text.push_str("}\n");
    text
}

/// `GROUPS`: the legacy `OPS` list, then every `register_ops!` group.
pub fn registered_ops(dirs: &[PathBuf], legacy: bool) -> String {
    let mut text = String::from(
        "// Generated by build_support.rs: every `register_ops!` group.\n\
         static GROUPS: &[&[&crate::op::Op]] = &[\n",
    );
    if legacy {
        text.push_str("    OPS,\n");
    }
    for m in modules_registering(dirs, "register_ops!") {
        writeln!(text, "    {m}::REGISTERED,").unwrap();
    }
    // Prototype families can exercise construction in the facade test
    // binary without exposing an incomplete public family in either adapter.
    for m in modules_registering(dirs, "pub static REGISTERED_TEST_OPS") {
        writeln!(text, "    #[cfg(test)] {m}::REGISTERED_TEST_OPS,").unwrap();
    }
    text.push_str("];\n");
    text
}

/// Runtime bundles retain the same sorted module-path discovery as OPS.
pub fn registered_runtime_extensions(dirs: &[PathBuf]) -> String {
    // A module can contribute several bundles; flatten without a sentinel.
    let mut text =
        String::from("const EXTENSION_GROUPS: &[&[&crate::registry::RuntimeExtensions]] = &[\n");
    for module in modules_registering(dirs, "register_runtime_extensions!") {
        writeln!(text, "    {module}::REGISTERED_RUNTIME_EXTENSIONS,").unwrap();
    }
    text.push_str(
        "];\nconst fn extension_count() -> usize {\n    let (mut n, mut i) = (0, 0);\n    while i < EXTENSION_GROUPS.len() { n += EXTENSION_GROUPS[i].len(); i += 1; }\n    n\n}\nconst fn extensions<const N: usize>() -> [&'static crate::registry::RuntimeExtensions; N] {\n    let mut out = [std::mem::MaybeUninit::uninit(); N];\n    let (mut i, mut n) = (0, 0);\n    while i < EXTENSION_GROUPS.len() {\n        let mut j = 0;\n        while j < EXTENSION_GROUPS[i].len() {\n            out[n] = std::mem::MaybeUninit::new(EXTENSION_GROUPS[i][j]);\n            n += 1; j += 1;\n        }\n        i += 1;\n    }\n    assert!(n == N);\n    unsafe { (&out as *const _ as *const [&'static crate::registry::RuntimeExtensions; N]).read() }\n}\nstatic EXTENSION_ARRAY: [&crate::registry::RuntimeExtensions; extension_count()] = extensions();\nstatic EXTENSIONS: &[&crate::registry::RuntimeExtensions] = &EXTENSION_ARRAY;\n"
    );
    text
}

pub fn write_out(name: &str, text: &str) {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join(name);
    if fs::read_to_string(&out).ok().as_deref() != Some(text) {
        fs::write(&out, text).expect("write generated file");
    }
}

/// Discover top-level modules. Legacy flags preserve privacy/cfg, not inventory;
/// new modules default to public and may put `// native-module: private|crate|skip`
/// and `// native-module-cfg: test` in their own file instead of editing a list.
pub fn module_declarations(ops: &Path, legacy_flags: &str) -> String {
    let policies: std::collections::HashMap<_, _> = legacy_flags
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let parts: Vec<_> = line.split_whitespace().collect();
            assert!(
                (2..=3).contains(&parts.len()),
                "invalid module flag: {line}"
            );
            (parts[0], (parts[1], parts.get(2).copied()))
        })
        .collect();
    let mut modules = std::collections::BTreeMap::new();
    for entry in fs::read_dir(ops).expect("read ops directory") {
        let path = entry.expect("read ops entry").path();
        let file = if path.is_dir() && path.join("mod.rs").is_file() {
            path.join("mod.rs")
        } else if path.is_file() && path.extension().is_some_and(|e| e == "rs") {
            path.clone()
        } else {
            continue;
        };
        if file == ops.join("mod.rs") {
            continue;
        }
        let name = if file.file_name().is_some_and(|n| n == "mod.rs") {
            path.file_name().unwrap().to_string_lossy().into_owned()
        } else {
            file.file_stem().unwrap().to_string_lossy().into_owned()
        };
        assert!(
            modules.insert(name.clone(), file).is_none(),
            "duplicate module file: {name}"
        );
    }
    let mut text = String::from("// Generated by build.rs; add files, not mod declarations.\n");
    for (name, file) in modules {
        let body = fs::read_to_string(&file).expect("read module policy");
        let (legacy_vis, legacy_cfg) = policies
            .get(name.as_str())
            .copied()
            .unwrap_or(("pub", None));
        let visibility = body
            .lines()
            .find_map(|line| line.strip_prefix("// native-module: "))
            .unwrap_or(legacy_vis)
            .trim();
        if visibility == "skip" {
            continue;
        }
        let cfg = body
            .lines()
            .find_map(|line| line.strip_prefix("// native-module-cfg: "))
            .or(legacy_cfg);
        if let Some(cfg) = cfg {
            assert_eq!(cfg, "test", "unsupported module cfg on {name}");
            text.push_str("#[cfg(test)]\n");
        }
        let visibility = match visibility {
            "pub" => "pub ",
            "crate" => "pub(crate) ",
            "private" => "",
            other => panic!("invalid visibility {other} on {name}"),
        };
        writeln!(text, "{visibility}mod {name};").unwrap();
    }
    text
}

/// #[path] on a name.rs changes its child-module resolution. A byte-for-byte
/// OUT_DIR mirror lets bare declarations retain ordinary Rust module layout.
/// No source-tree writes, symlink privileges or unchanged-output writes.
pub fn mirror_sources(source: &Path, destination: &Path) {
    fs::create_dir_all(destination).expect("create module mirror");
    for entry in fs::read_dir(destination).expect("read module mirror") {
        let path = entry.expect("read mirrored entry").path();
        if path
            .file_name()
            .is_some_and(|name| name == "__bela_modules.rs")
        {
            continue;
        }
        let original = source.join(path.file_name().unwrap());
        if !original.exists() {
            if path.is_dir() {
                fs::remove_dir_all(path).expect("remove stale directory");
            } else {
                fs::remove_file(path).expect("remove stale module");
            }
        }
    }
    for entry in fs::read_dir(source).expect("read module source") {
        let path = entry.expect("read source entry").path();
        let target = destination.join(path.file_name().unwrap());
        if path.is_dir() {
            mirror_sources(&path, &target);
        } else if path.is_file() {
            let bytes = fs::read(&path).expect("read module bytes");
            if fs::read(&target).ok().as_deref() != Some(bytes.as_slice()) {
                fs::write(target, bytes).expect("mirror module bytes");
            }
        }
    }
}

pub fn write_modules(ops: &Path) {
    println!(
        "cargo::rerun-if-changed={}",
        module_flags_watch(Path::new(".")).display()
    );
    println!("cargo::rerun-if-changed={}", ops.display());
    let flags = fs::read_to_string("module_flags.txt").unwrap_or_default();
    let text = module_declarations(ops, &flags);
    let directory = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("ops_source");
    mirror_sources(ops, &directory);
    let out = directory.join("__bela_modules.rs");
    if fs::read_to_string(&out).ok().as_deref() != Some(text.as_str()) {
        fs::write(out, text).expect("write ops_modules.rs");
    }
}

/// The crates holding operation modules, from `op_crates.toml` (the facade's
/// directory), as `src/ops` paths relative to the calling crate.
pub fn op_crate_dirs(layout: &Path) -> Vec<PathBuf> {
    let text = fs::read_to_string(layout).expect("read op_crates.toml");
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("name = \""))
        .map(|rest| {
            let name = rest.trim_end_matches('"');
            Path::new("..").join(name).join("src").join("ops")
        })
        .collect()
}

/// Top-level names share the facade's ops namespace. Reserve even skipped or
/// private sources: a later flag change must not reveal a shadowed owner.
pub fn assert_unique_modules(dirs: &[PathBuf]) {
    let mut owners = std::collections::BTreeMap::new();
    for ops in dirs {
        for entry in fs::read_dir(ops).expect("read operation discovery root") {
            let path = entry.expect("read operation module").path();
            if path == ops.join("mod.rs") {
                continue;
            }
            let name = if path.is_dir() && path.join("mod.rs").is_file() {
                path.file_name()
            } else if path.is_file() && path.extension().is_some_and(|e| e == "rs") {
                path.file_stem()
            } else {
                continue;
            };
            let name = name.expect("module name").to_string_lossy().into_owned();
            assert!(
                !matches!(name.as_str(), "registry" | "__bela_modules"),
                "reserved operation module name: {name}"
            );
            if let Some(previous) = owners.insert(name.clone(), path.clone()) {
                panic!("operation module name collision: {name}: {previous:?} and {path:?}");
            }
        }
    }
}

/// build.rs of an area crate: module discovery only.
fn module_flags_watch(root: &Path) -> PathBuf {
    let flags = root.join("module_flags.txt");
    if flags.exists() {
        flags
    } else {
        // Cargo treats a missing rerun-if-changed file as always dirty.
        // Watch its existing parent so creating the optional file is noticed
        // without recompiling every area on every no-edit build.
        root.to_path_buf()
    }
}

pub fn area_main() {
    write_modules(&Path::new("src").join("ops"));
}

/// The runtime has no operation modules. Retain only neutral class hook
/// declarations and genuinely empty isolated-test groups; never mirror area
/// sources into a base build or supply a dummy operation to size an array.
pub fn base_main() {
    let ops = Path::new("src").join("ops");
    println!("cargo::rerun-if-changed={}", ops.display());
    let mut files = Vec::new();
    rust_files(&ops, &mut files);
    assert_eq!(
        files,
        vec![ops.join("mod.rs")],
        "native-base cannot own operation sources"
    );
    assert!(
        modules_registering(std::slice::from_ref(&ops), "register_ops!").is_empty(),
        "runtime registry must be empty"
    );
    write_out("registered_classes.rs", &class_declarations(&ops));
    write_out(
        "registered_ops_for_tests.rs",
        &registered_ops(std::slice::from_ref(&ops), false),
    );
    write_out(
        "registered_runtime_extensions_for_tests.rs",
        &registered_runtime_extensions(&[ops]),
    );
}

/// build.rs of the facade: every crate's groups, defined and exported.
pub fn facade_main() {
    let layout = Path::new("op_crates.toml");
    println!("cargo::rerun-if-changed=op_crates.toml");
    println!("cargo::rerun-if-changed=src");
    // Files a lane added before the split, merged to their old place, would
    // silently not compile here: refuse them.
    let mut strays = Vec::new();
    for (dir, allowed) in [
        ("src", &["lib.rs", "hooks.rs", "legacy.rs", "ops", "unit_tests"][..]),
        ("src/ops", &["mod.rs", "registry"][..]),
    ] {
        for entry in fs::read_dir(dir).expect("read facade sources").flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !allowed.contains(&name.as_str()) {
                strays.push(format!("{dir}/{name}"));
            }
        }
    }
    assert!(
        strays.is_empty(),
        "crates/bela-native holds only the facade; move {strays:?} with \
         `just native-split-migrate --write` (operation modules belong in the \
         crates of op_crates.toml)"
    );
    let dirs = op_crate_dirs(layout);
    assert_unique_modules(&dirs);
    for d in &dirs {
        println!("cargo::rerun-if-changed={}", d.display());
    }
    write_out("registered_ops.rs", &registered_ops(&dirs, true));
    write_out("registered_classes.rs", &class_definitions(&dirs, true));
    write_out(
        "registered_runtime_extensions.rs",
        &registered_runtime_extensions(&dirs),
    );
}

#[cfg(test)]
mod tests {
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
        let output = registered_ops(&[fixture.0.clone()], false);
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
        assert!(!declarations.contains("link_name = \"bela_native_runtime_object_repr_groups\""));
        assert!(declarations.contains("crate::ops::gamma::REGISTERED_RUNTIME_OBJECT_REPRS"));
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
}
