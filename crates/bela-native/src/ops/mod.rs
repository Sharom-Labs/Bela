//! The operation table: every operation of the shared native API.
//!
//! The operation modules live in the base crate and the operation crates
//! (`op_crates.toml`); this facade re-exports all of them under `ops`, so
//! `bela_native::ops::<module>` paths are unchanged, and assembles the table
//! from the legacy groups (`registry`) and every crate's `register_ops!`
//! groups (collected by build.rs).
// Explicit re-exports from declaring crates, with no area-to-area glob chain.
include!(concat!(env!("OUT_DIR"), "/op_reexports.rs"));

pub use bela_native_concrete::ops::slim_ca1_support;
pub use bela_native_finite_field::ops::{galois, gf_raw8};
pub use bela_native_physics::ops::control_state_native_class_name;
pub use bela_native_polys_factor::ops::dense;

/// The facade's polynomial namespace spans the three polynomial owners.
pub mod polys {
    pub use bela_native_finite_field::ops::{galois, gf_raw8};
    pub use bela_native_polys::ops::polys::*;

    /// The dense operations, with the factorization crate's.
    pub mod dense {
        pub use bela_native_polys::ops::polys::dense::*;
        pub use bela_native_polys_factor::ops::dense::factor;
    }
}

mod registry;

pub use registry::{OPS, TABLE, find, methods_of};

#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/activation_object12/mod.rs"]
pub mod activation_object12;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/actuator_base9/mod.rs"]
pub mod actuator_base9;
#[cfg(test)]
#[path = "../../../bela-native-simplify/src/ops/arg_tracker20/facade_tests/mod.rs"]
pub mod arg_tracker20;
#[cfg(test)]
#[path = "../../../bela-native-simplify/src/ops/arg_tracker25/facade_tests/mod.rs"]
pub mod arg_tracker25;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/array_comprehension13/facade_tests/mod.rs"]
pub mod array_comprehension13;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/array_editor9/facade_tests/mod.rs"]
pub mod array_editor9;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/array_to_indexed13/facade_tests/mod.rs"]
pub mod array_to_indexed13;
#[cfg(test)]
#[path = "../unit_tests/ops/assumption_handlers7/mod.rs"]
pub mod assumption_handlers7;
#[cfg(test)]
#[path = "../unit_tests/ops/b9_object_regressions/mod.rs"]
pub mod b9_object_regressions;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/body_interface16/mod.rs"]
pub mod body_interface16;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/bosonic_basis9/mod.rs"]
pub mod bosonic_basis9;
#[cfg(test)]
#[path = "../unit_tests/ops/cnf_conversion/mod.rs"]
pub mod cnf_conversion;
#[cfg(test)]
#[path = "../unit_tests/ops/control_value9/mod.rs"]
pub mod control_value9;
#[cfg(test)]
#[path = "../unit_tests/ops/core_finish4/mod.rs"]
pub mod core_finish4;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/curves_object9/mod.rs"]
pub mod curves_object9;
#[cfg(test)]
#[path = "../unit_tests/ops/derivative_numerical/mod.rs"]
pub mod derivative_numerical;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/edit_array_contraction9/facade_tests/mod.rs"]
pub mod edit_array_contraction9;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/edit_array_math9/facade_tests/mod.rs"]
pub mod edit_array_math9;
#[cfg(test)]
#[path = "../unit_tests/ops/encoded_cnf/mod.rs"]
pub mod encoded_cnf;
#[cfg(test)]
#[path = "../../../bela-native-simplify/src/ops/epath9/facade_tests/mod.rs"]
pub mod epath9;
#[cfg(test)]
#[path = "../unit_tests/ops/fact_error9/mod.rs"]
pub mod fact_error9;
#[cfg(test)]
#[path = "../unit_tests/ops/fact_kb9/mod.rs"]
pub mod fact_kb9;
#[cfg(test)]
#[path = "../unit_tests/ops/finite_cdf9/mod.rs"]
pub mod finite_cdf9;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/gate_controls19/mod.rs"]
pub mod gate_controls19;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/gate_matrices27/mod.rs"]
pub mod gate_matrices27;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/gate_normalization28/mod.rs"]
pub mod gate_normalization28;
#[cfg(test)]
#[path = "../unit_tests/ops/guess_generating/mod.rs"]
pub mod guess_generating;
#[cfg(test)]
#[path = "../unit_tests/ops/guess_sequence/mod.rs"]
pub mod guess_sequence;
#[cfg(test)]
#[path = "../../../bela-native-special/src/ops/hyper_operator10/facade_tests/mod.rs"]
pub mod hyper_operator10;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/index_structure9/facade_tests/mod.rs"]
pub mod index_structure9;
#[cfg(test)]
#[path = "../unit_tests/ops/lambda26/mod.rs"]
pub mod lambda26;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/lie10/mod.rs"]
pub mod lie10;
#[cfg(test)]
#[path = "../../../bela-native-concrete/src/ops/limit_change_index/facade_tests/mod.rs"]
pub mod limit_change_index;
#[cfg(test)]
#[path = "../../../bela-native-concrete/src/ops/limit_reordering/facade_tests/mod.rs"]
pub mod limit_reordering;
#[cfg(test)]
#[path = "../unit_tests/ops/matrices/mod.rs"]
pub mod matrices;
#[cfg(test)]
#[path = "../unit_tests/ops/matrix_cache9/mod.rs"]
pub mod matrix_cache9;
#[cfg(test)]
#[path = "../unit_tests/ops/matrix_numpy_factory9/mod.rs"]
pub mod matrix_numpy_factory9;
#[cfg(test)]
#[path = "../unit_tests/ops/maxima19/mod.rs"]
pub mod maxima19;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/mechanics_abc9/mod.rs"]
pub mod mechanics_abc9;
#[cfg(test)]
#[path = "../unit_tests/ops/medium_linprog/mod.rs"]
pub mod medium_linprog;
#[cfg(test)]
#[path = "../../../bela-native-utilities/src/ops/multiset_component10/tests.rs"]
pub mod multiset_component10;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/named_mixin9/mod.rs"]
pub mod named_mixin9;
#[cfg(test)]
#[path = "../unit_tests/ops/ntheory/mod.rs"]
pub mod ntheory;
#[cfg(test)]
#[path = "../unit_tests/ops/number_contract10/mod.rs"]
pub mod number_contract10;
#[cfg(test)]
#[path = "../unit_tests/ops/numeric_identity10/mod.rs"]
pub mod numeric_identity10;
#[cfg(test)]
#[path = "../unit_tests/ops/numeric_verification/mod.rs"]
pub mod numeric_verification;
#[cfg(test)]
#[path = "../unit_tests/ops/ordered/mod.rs"]
pub mod ordered;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/pathway_interface17/mod.rs"]
pub mod pathway_interface17;
#[cfg(test)]
#[path = "../../../bela-native-discrete/tests/ops/polycyclic29/mod.rs"]
pub mod polycyclic29;
#[cfg(test)]
#[path = "../unit_tests/ops/polys_dm_protocol76/mod.rs"]
pub mod polys_dm_protocol76;
#[cfg(test)]
#[path = "../unit_tests/ops/polys_ext_protocol74/mod.rs"]
pub mod polys_ext_protocol74;
#[cfg(test)]
#[path = "../unit_tests/ops/polys_finext68/mod.rs"]
pub mod polys_finext68;
#[cfg(test)]
#[path = "../unit_tests/ops/polys_finext69/mod.rs"]
pub mod polys_finext69;
#[cfg(test)]
#[path = "../unit_tests/ops/polys_finext71/mod.rs"]
pub mod polys_finext71;
#[cfg(test)]
#[path = "../../../bela-native-polys/tests/ops/polys/mod.rs"]
pub mod polys_tests;
#[cfg(test)]
#[path = "../unit_tests/ops/protocol_probes/mod.rs"]
pub mod protocol_probes;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/quantity_mapper10/mod.rs"]
pub mod quantity_mapper10;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_add/mod.rs"]
pub mod quaternion_add;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_arc/mod.rs"]
pub mod quaternion_arc;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_axis/mod.rs"]
pub mod quaternion_axis;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_axis_angle/mod.rs"]
pub mod quaternion_axis_angle;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_axis_projection/mod.rs"]
pub mod quaternion_axis_projection;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_euler/mod.rs"]
pub mod quaternion_euler;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_euler_projection/mod.rs"]
pub mod quaternion_euler_projection;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_exp18/mod.rs"]
pub mod quaternion_exp18;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_log19/mod.rs"]
pub mod quaternion_log19;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_more15/mod.rs"]
pub mod quaternion_more15;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_mul/mod.rs"]
pub mod quaternion_mul;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_normalize/mod.rs"]
pub mod quaternion_normalize;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_power/mod.rs"]
pub mod quaternion_power;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_rotation/mod.rs"]
pub mod quaternion_rotation;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_vectors/mod.rs"]
pub mod quaternion_vectors;
#[cfg(test)]
#[path = "../../../bela-native-algebras/tests/ops/quaternion_wrappers11/mod.rs"]
pub mod quaternion_wrappers11;
#[cfg(test)]
#[path = "../unit_tests/ops/registry9/mod.rs"]
pub mod registry9;
#[cfg(test)]
#[path = "../../../bela-native-integrals/tests/ops/risch_tower/risch_tower_tests.rs"]
mod risch_tower_tests;
#[cfg(test)]
#[path = "../unit_tests/ops/root_system10/mod.rs"]
pub mod root_system10;
#[cfg(test)]
#[path = "../unit_tests/ops/slim_ca1_series/mod.rs"]
pub mod slim_ca1_series;
#[cfg(test)]
#[path = "../unit_tests/ops/slim_po3_family/mod.rs"]
pub mod slim_po3_family;
#[cfg(test)]
#[path = "../unit_tests/ops/solver_systems/mod.rs"]
pub mod solver_systems;
#[cfg(test)]
#[path = "../unit_tests/ops/subsets19/mod.rs"]
pub mod subsets19;
#[cfg(test)]
#[path = "../../../bela-native-concrete/src/ops/sum_euler_maclaurin/facade_tests/mod.rs"]
pub mod sum_euler_maclaurin;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/symbol_factory9/mod.rs"]
pub mod symbol_factory9;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/tensor_rank19/facade_tests/mod.rs"]
pub mod tensor_rank19;
#[cfg(test)]
#[path = "../../../bela-native-tensor/src/ops/tensor_value_attrs9/facade_tests/mod.rs"]
pub mod tensor_value_attrs9;
#[cfg(test)]
#[path = "../unit_tests/ops/tier1_intervals/mod.rs"]
pub mod tier1_intervals;
#[cfg(test)]
#[path = "../unit_tests/ops/unevaluated9/mod.rs"]
pub mod unevaluated9;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/unit_system10/mod.rs"]
pub mod unit_system10;
#[cfg(test)]
#[path = "../../../bela-native-physics/tests/ops/wrapping_base9/mod.rs"]
pub mod wrapping_base9;

// prep-N9: owner-local fixture, linked in the facade test binary.
#[cfg(test)]
#[path = "../../../bela-native-geometry/src/ops/intpoly/binding_tests.rs"]
mod prep_n9_intpoly_binding_tests;

// N17a: explicit composition of the split MA1 logical namespace.
pub mod slim_ma1 {
    pub use bela_native_calculus::ops::slim_ma1_polymatrix as polymatrix;
    pub use bela_native_matrices::ops::slim_ma1::{
        analytic, creation, dense, elimination, expressions, kind, protocol,
    };
}

#[cfg(feature = "schema-shadow")]
pub use registry::schema_shadow;
