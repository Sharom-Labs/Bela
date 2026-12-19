//! The polynomial functions of `sympy.polys.polytools`, over the one
//! options processor ([`options`]) and the value-level constructors
//! ([`polify`]). Each kernel is SymPy's function body: allowed flags,
//! `poly_from_expr`/`parallel_poly_from_expr` (`ComputationFailed` without
//! generators), the `Poly` method on the engine, and `opt.polys` choosing
//! between polys and expressions.

#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};
#[path = "agca/agca.rs"]
pub mod agca;
#[path = "agca/agca_elements.rs"]
pub mod agca_elements;
#[path = "agca/agca_homs.rs"]
pub mod agca_homs;
#[path = "agca/agca_shapes.rs"]
pub mod agca_shapes;
#[path = "anp/mod.rs"]
pub mod anp;
#[path = "algorithms/benchmarks.rs"]
pub mod benchmarks;
#[path = "compat/mod.rs"]
pub mod compat;
#[path = "domains/compound_domain_owned.rs"]
pub mod compound_domain_owned;
#[path = "polytools/constructors.rs"]
pub mod constructors;
#[path = "polytools/container_polys.rs"]
pub mod container_polys;
#[path = "dense/mod.rs"]
pub mod dense;
#[path = "matrices/dm_algos.rs"]
pub mod dm_algos;
#[path = "matrices/dm_arith.rs"]
pub mod dm_arith;
#[path = "dmp/mod.rs"]
pub mod dmp;
#[path = "domainmatrix/mod.rs"]
pub mod domainmatrix;
#[path = "domains/domains.rs"]
pub mod domains;
#[path = "algorithms/dup_sequences.rs"]
pub mod dup_sequences;
#[path = "rings/element_state.rs"]
pub mod element_state;
#[path = "elements/mod.rs"]
pub mod elements;
#[path = "rings/fraction_methods.rs"]
pub mod fraction_methods;
#[path = "domains/gaussian.rs"]
pub mod gaussian;
#[path = "numberfields/numberfields.rs"]
pub mod numberfields;
#[path = "polytools/options.rs"]
pub mod options;
#[path = "polytools/polify.rs"]
pub mod polify;
#[path = "polytools/poly_new.rs"]
pub mod poly_new;
#[path = "roots/polyroots.rs"]
pub mod polyroots;
pub mod pythonrational;
#[path = "rings/ring_gcd.rs"]
pub mod ring_gcd;
#[path = "rings/rings.rs"]
pub mod rings;
#[path = "roots/rootsum.rs"]
pub mod rootsum;

#[path = "algorithms/dispersion.rs"]
pub mod dispersion;
#[path = "algorithms/factor.rs"]
pub mod factor;
#[path = "algorithms/funcs.rs"]
pub mod funcs;
#[path = "algorithms/gcd.rs"]
pub mod gcd;
#[path = "groebner/groebner.rs"]
pub mod groebner;
#[path = "algorithms/interpolate.rs"]
pub mod interpolate;
#[path = "roots/intervals.rs"]
pub mod intervals;
#[path = "algorithms/lead.rs"]
pub mod lead;
#[path = "polytools/methods.rs"]
pub mod methods;
#[path = "polytools/methods_extra.rs"]
pub mod methods_extra;
#[path = "polytools/methods_more.rs"]
pub mod methods_more;
#[path = "numberfields/nf_modules.rs"]
pub mod nf_modules;
#[path = "algorithms/partfrac.rs"]
pub mod partfrac;
#[path = "algorithms/polyfuncs.rs"]
pub mod polyfuncs;
#[path = "polytools/polyutils.rs"]
pub mod polyutils;
#[path = "roots/rootof_class.rs"]
pub mod rootof_class;
#[path = "roots/roots.rs"]
pub mod roots;
#[path = "algorithms/special.rs"]
pub mod special;
#[path = "algorithms/subresultants.rs"]
pub mod subresultants;

pub use factor::{FACTOR, FACTOR_LIST, SQF, SQF_LIST};
pub use funcs::{
    COMPOSE, CONTENT, DECOMPOSE, DEGREE_LIST, DISCRIMINANT, DIV, EXQUO, GFF_LIST, MONIC, PDIV,
    PEXQUO, PQUO, PREM, PRIMITIVE, QUO, REM, SQF_NORM, SQF_PART, STURM, SUBRESULTANTS, TERMS_GCD,
    TRUNC,
};
pub use gcd::{
    CANCEL, COFACTORS, GCD, GCD_LIST, GCDEX, HALF_GCDEX, INVERT, LCM, LCM_LIST, RESULTANT, TOGETHER,
};
pub use groebner::{IS_ZERO_DIMENSIONAL, REDUCED};
pub use interpolate::{INTERPOLATE, INTERPOLATING_POLY, RATIONAL_INTERPOLATE};
pub use lead::{DEGREE, LC, LM, LT, TOTAL_DEGREE};
pub use polyfuncs::{HORNER, SYMMETRIZE, VIETE};
pub use roots::{
    ALL_ROOTS, COUNT_ROOTS, GROUND_ROOTS, NROOTS, NTH_POWER_ROOTS_POLY, REAL_ROOTS, REFINE_ROOT,
};

#[path = "groebner/distributed.rs"]
pub mod distributed;
#[path = "groebner/groebner_tools.rs"]
pub mod groebner_tools;

#[path = "matrixrep/mod.rs"]
pub mod matrixrep;
#[path = "numberfields/nf_resolvent_helpers.rs"]
pub mod nf_resolvent_helpers;
#[path = "numberfields/nf_subfield.rs"]
pub mod nf_subfield;
#[path = "series/puiseux.rs"]
pub mod puiseux;
#[path = "series/puiseux_general14.rs"]
pub mod puiseux_general14;
#[path = "series/ring_series.rs"]
pub mod ring_series;

#[path = "polytools/poly_views.rs"]
pub mod poly_views;

#[path = "domains/domain_scalar.rs"]
pub mod domain_scalar;

#[path = "matrices/eigen.rs"]
pub mod eigen;

#[path = "matrices/linear_systems.rs"]
pub mod linear_systems;
#[path = "roots/mobius_roots.rs"]
pub mod mobius_roots;
#[path = "ordering/monomial_objects.rs"]
pub mod monomial_objects;
#[path = "ordering/monomial_state.rs"]
pub mod monomial_state;

#[path = "dense/models/dmf_object9.rs"]
pub mod dmf_object9;
#[path = "dense/models/dmf_protocol9.rs"]
pub mod dmf_protocol9;
#[path = "rings/element_copy8.rs"]
pub mod element_copy8;
#[path = "matrices/matrix_helpers8.rs"]
pub mod matrix_helpers8;
#[path = "ordering/monomial_object9.rs"]
pub mod monomial_object9;
#[path = "rings/parent_methods.rs"]
pub mod parent_methods;
#[path = "rings/parent_protocol.rs"]
pub mod parent_protocol;
#[path = "rings/parents.rs"]
pub mod parents;
#[path = "algorithms/random.rs"]
pub mod random;
#[path = "numberfields/resolvent8.rs"]
pub mod resolvent8;
#[path = "algorithms/slot_pickle9.rs"]
pub mod slot_pickle9;
#[path = "sparse/sparse_raw8.rs"]
pub mod sparse_raw8;

#[path = "numberfields/nf_endomorphisms9.rs"]
pub mod nf_endomorphisms9;
#[path = "numberfields/nf_homomorphisms9.rs"]
pub mod nf_homomorphisms9;
#[path = "numberfields/nf_inner_endomorphism9.rs"]
pub mod nf_inner_endomorphism9;
#[path = "numberfields/nf_module_endomorphism9.rs"]
pub mod nf_module_endomorphism9;
#[path = "numberfields/nf_morphism_support9.rs"]
pub mod nf_morphism_support9;

#[path = "domains/integer_powerable9.rs"]
pub mod integer_powerable9;

#[path = "ordering/order_getter9.rs"]
pub mod order_getter9;

#[path = "rings/compatibility10.rs"]
pub mod compatibility10;
#[path = "matrices/ddm_object10.rs"]
pub mod ddm_object10;
#[path = "domains/domain_element_object9.rs"]
pub mod domain_element_object9;
#[path = "domains/ground_placeholders9.rs"]
pub mod ground_placeholders9;
#[path = "numberfields/nf_algint_powers9.rs"]
pub mod nf_algint_powers9;
#[path = "numberfields/nf_algint_support9.rs"]
pub mod nf_algint_support9;
#[path = "numberfields/nf_rational_helpers9.rs"]
pub mod nf_rational_helpers9;
#[path = "matrices/sdm_object10.rs"]
pub mod sdm_object10;

#[path = "matrices/dm_solve9.rs"]
pub mod dm_solve9;
#[path = "numberfields/nf_algebraic_number9.rs"]
pub mod nf_algebraic_number9;
#[path = "numberfields/nf_module9.rs"]
pub mod nf_module9;
#[path = "numberfields/nf_module_element9.rs"]
pub mod nf_module_element9;
#[path = "numberfields/nf_module_helpers9.rs"]
pub mod nf_module_helpers9;
#[path = "numberfields/nf_power_basis9.rs"]
pub mod nf_power_basis9;
#[path = "numberfields/nf_power_element9.rs"]
pub mod nf_power_element9;
#[path = "numberfields/nf_submodule9.rs"]
pub mod nf_submodule9;

#[path = "agca/agca_ideal13.rs"]
pub mod agca_ideal13;
#[path = "agca/agca_ideal_impl13.rs"]
pub mod agca_ideal_impl13;
#[path = "matrices/matrix_model_snapshot10.rs"]
pub mod matrix_model_snapshot10;
#[path = "numberfields/nf_algebraic_field9.rs"]
pub mod nf_algebraic_field9;
#[path = "numberfields/nf_algebraic_support9.rs"]
pub mod nf_algebraic_support9;
#[path = "numberfields/nf_value_bridge9.rs"]
pub mod nf_value_bridge9;

#[path = "agca/agca_abstract18.rs"]
pub mod agca_abstract18;
#[path = "agca/agca_data16.rs"]
pub mod agca_data16;
#[path = "agca/agca_element24.rs"]
pub mod agca_element24;
#[path = "agca/agca_element_sequence13.rs"]
pub mod agca_element_sequence13;
#[path = "agca/agca_hom_object27.rs"]
pub mod agca_hom_object27;
#[path = "agca/agca_ideal_support13.rs"]
pub mod agca_ideal_support13;
#[path = "algorithms/builtin_dict22.rs"]
pub mod builtin_dict22;
#[path = "algorithms/cheap25_more.rs"]
pub mod cheap25_more;
#[path = "dense/models/dense_struct26.rs"]
pub mod dense_struct26;
#[path = "dense/models/dmp_protocol22.rs"]
pub mod dmp_protocol22;
#[path = "dense/models/dmp_reflected27.rs"]
pub mod dmp_reflected27;
#[path = "domains/domain_extension47.rs"]
pub mod domain_extension47;
#[path = "domains/domain_fields48.rs"]
pub mod domain_fields48;
#[path = "domains/domain_index49.rs"]
pub mod domain_index49;
#[path = "domains/domain_protocol46.rs"]
pub mod domain_protocol46;
#[path = "rings/element_as_expr22.rs"]
pub mod element_as_expr22;
#[path = "rings/field_general14.rs"]
pub mod field_general14;
#[path = "rings/fraction_element_general14.rs"]
pub mod fraction_element_general14;
#[path = "rings/fraction_expr61.rs"]
pub mod fraction_expr61;
#[path = "rings/fraction_views60.rs"]
pub mod fraction_views60;
#[path = "domains/gaussian_print64.rs"]
pub mod gaussian_print64;
#[path = "domains/gaussian_protocol51.rs"]
pub mod gaussian_protocol51;
#[path = "matrices/matrix_traversal17.rs"]
pub mod matrix_traversal17;
#[path = "domains/modular_protocol62.rs"]
pub mod modular_protocol62;
#[path = "ordering/module_order23.rs"]
pub mod module_order23;
#[path = "rings/oldring_data19.rs"]
pub mod oldring_data19;
#[path = "ordering/order_object15.rs"]
pub mod order_object15;
#[path = "polytools/poly_dispatch28.rs"]
pub mod poly_dispatch28;
#[path = "polytools/poly_terms25.rs"]
pub mod poly_terms25;
#[path = "agca/quotient_constructor13.rs"]
pub mod quotient_constructor13;
#[path = "rings/ring_equality59.rs"]
pub mod ring_equality59;
#[path = "rings/ring_general14.rs"]
pub mod ring_general14;
#[path = "sparse/sparse_add22.rs"]
pub mod sparse_add22;
#[path = "sparse/sparse_checks38.rs"]
pub mod sparse_checks38;
#[path = "sparse/sparse_compare42.rs"]
pub mod sparse_compare42;
#[path = "sparse/sparse_conversion30.rs"]
pub mod sparse_conversion30;
#[path = "sparse/sparse_degree43.rs"]
pub mod sparse_degree43;
#[path = "sparse/sparse_degrees44.rs"]
pub mod sparse_degrees44;
#[path = "sparse/sparse_element_general14.rs"]
pub mod sparse_element_general14;
#[path = "sparse/sparse_ground55.rs"]
pub mod sparse_ground55;
#[path = "sparse/sparse_imul22.rs"]
pub mod sparse_imul22;
#[path = "sparse/sparse_inequality58.rs"]
pub mod sparse_inequality58;
#[path = "sparse/sparse_leading41.rs"]
pub mod sparse_leading41;
#[path = "sparse/sparse_map26.rs"]
pub mod sparse_map26;
#[path = "sparse/sparse_mul22.rs"]
pub mod sparse_mul22;
#[path = "sparse/sparse_power22.rs"]
pub mod sparse_power22;
#[path = "sparse/sparse_printing38.rs"]
pub mod sparse_printing38;
#[path = "sparse/sparse_remainder56.rs"]
pub mod sparse_remainder56;
#[path = "sparse/sparse_scalar39.rs"]
pub mod sparse_scalar39;
#[path = "sparse/sparse_square22.rs"]
pub mod sparse_square22;
#[path = "sparse/sparse_views40.rs"]
pub mod sparse_views40;
