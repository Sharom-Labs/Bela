//! Legacy polys_domains registrations, in their original contiguous groups.

use crate::op::Op;
use crate::ops::polys;

pub(super) const GROUP_0: &[&Op] = &[
    &polys::domains::POLY_RING,
    &polys::domains::FRAC_FIELD,
    &polys::domains::OLD_POLY_RING,
    &polys::domains::OLD_FRAC_FIELD,
    &polys::domains::INJECT,
    &polys::domains::DROP,
    &polys::domains::UNIFY,
    &polys::domains::GET_RING,
    &polys::domains::GET_FIELD,
    &polys::domains::GET_EXACT,
    &polys::domains::COMPOSITE_DROP,
    &polys::domains::COMPOSITE_INJECT,
    &polys::domains::COMPOSITE_GET_EXACT,
    &polys::domains::POLY_GET_DOMAIN,
];

pub(super) const GROUP_1: &[&Op] = &[
    &polys::domains::ALGEBRAIC_FIELD,
    &polys::domains::RATIONAL_FIELD_ALGEBRAIC_FIELD,
    &polys::domains::INTEGER_RING_ALGEBRAIC_FIELD,
    &polys::domains::ALGEBRAIC_FIELD_ALGEBRAIC_FIELD,
];

pub(super) const GROUP_2: &[&Op] = &[
    &polys::nf_modules::TO_COL,
    &polys::nf_subfield::PRIMITIVE_ELEMENT,
    &polys::nf_resolvent_helpers::S_VARS,
    &polys::nf_resolvent_helpers::WRAP,
];

pub(super) const GROUP_3: &[&Op] = &[
    &polys::agca_elements::MODULE_CONVERT,
    &polys::agca_elements::FREE_CONVERT,
    &polys::agca_elements::SUB_CONVERT,
    &polys::agca_elements::QUOTIENT_CONVERT,
    &polys::agca_elements::MODULE_CONTAINS,
    &polys::agca::IDEAL,
    &polys::agca::QUOTIENT_RING,
    &polys::agca::POLY_FREE_MODULE,
    &polys::numberfields::EXTRACT_FUNDAMENTAL_DISCRIMINANT,
    &polys::agca::QUOT_FREE_MODULE,
];

pub(super) const GROUP_4: &[&Op] = &[&polys::gaussian::LE, &polys::gaussian::GE];

pub(super) const GROUP_5: &[&Op] = &[
    &polys::domains::UNIFY_WITH_SYMBOLS,
    &polys::domains::UNIFY_COMPOSITE,
    &polys::domains::SIMPLE_INJECT,
    &polys::domains::GAUSSIAN_INJECT,
    &polys::domains::GAUSSIAN_INTEGER_GET_RING,
    &polys::domains::GAUSSIAN_RATIONAL_GET_FIELD,
    &polys::domains::GAUSSIAN_RATIONAL_AS_ALGEBRAIC_FIELD,
    &polys::domains::OLD_FRACTION_FIELD_GET_RING,
    &polys::domains::OLD_RING_GET_FIELD,
    &polys::domains::COMPOSITE_SET_DOMAIN,
    &polys::domains::OLD_RING_SET_DOMAIN,
    &polys::domains::OLD_FRACTION_FIELD_SET_DOMAIN,
];

pub(super) const GROUP_6: &[&Op] = &[
    &polys::agca_shapes::FREE_SUBMODULE,
    &polys::agca_shapes::QUOTRING_SUBMODULE,
    &polys::agca_shapes::QUOT_SUBMODULE,
    &polys::agca_shapes::SUB_SUBMODULE,
    &polys::agca_shapes::FREE_QUOTIENT,
    &polys::agca_shapes::SUB_QUOTIENT,
    &polys::agca_shapes::SUB_SYZYGY,
    &polys::agca_shapes::SUB_INTERSECT,
    &polys::agca_shapes::SUB_MODULE_QUOTIENT,
    &polys::agca_shapes::SUB_GENERATORS,
    &polys::agca_shapes::FREE_BASIS,
    &polys::agca_shapes::FREE_MULTIPLY,
    &polys::agca_shapes::SUB_MULTIPLY,
    &polys::agca_shapes::SUB_REDUCE,
    &polys::agca_shapes::SUBPOLY_REDUCE,
    &polys::agca_shapes::MODULE_SUBSET,
    &polys::agca_shapes::FREE_IS_SUBMODULE,
    &polys::agca_shapes::SUB_IS_SUBMODULE,
    &polys::agca_shapes::QUOT_IS_SUBMODULE,
    &polys::agca_shapes::SUB_IS_FULL,
    &polys::agca_shapes::SUB_IS_ZERO,
    &polys::agca_shapes::QUOT_IS_ZERO,
    &polys::agca_shapes::SUBQUOT_IS_FULL,
    &polys::agca_shapes::SUB_UNION,
    &polys::agca_homs::HOMOMORPHISM,
    &polys::agca_homs::FREE_IDENTITY,
    &polys::agca_homs::SUB_IDENTITY,
    &polys::agca_homs::QUOT_IDENTITY,
    &polys::agca_homs::INCLUSION,
    &polys::agca_homs::QUOT_PROJECTION,
    &polys::agca_homs::SUBQUOT_PROJECTION,
];

pub(super) const GROUP_7: &[&Op] = &[&polys::domain_scalar::FROM_SYMPY];

pub(super) const GROUP_8: &[&Op] = &[
    &polys::domain_scalar::NEW,
    &polys::domain_scalar::TO_DOMAIN,
    &polys::domain_scalar::CONVERT_TO,
    &polys::domain_scalar::UNIFY,
    &polys::domain_scalar::TO_SYMPY,
    &polys::domain_scalar::IS_ZERO,
    &polys::domain_scalar::IS_ONE,
    &polys::agca_shapes::FREE_IS_ZERO,
];
