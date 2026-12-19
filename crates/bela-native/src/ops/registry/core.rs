//! Legacy core registrations, in their original contiguous groups.

use crate::op::Op;
use crate::ops::{
    basic, class_identity7, containers8, core, core_class_more4, core_eval_more4, core_finish4,
    core_fourier_alias4, core_helpers4, core_more4, core_poly4, core_random4, core_rel_equals4,
    core_round4, core_shapes, core_tail4, expr_coeff, expr_decompose, expr_equals, expr_methods,
    exprs, guess_more4, nonclassical6, raw_complex4, secondquant6, symbols, unchanged,
};

pub(super) const GROUP_0: &[&Op] = &[&core::SYMPIFY, &core::CLEAR_CACHE];

pub(super) const GROUP_1: &[&Op] = &[
    &expr_decompose::EXPR_AS_COEFF_MUL,
    &expr_decompose::EXPR_PRIMITIVE,
    &expr_decompose::EXPR_ARGS_CNC,
    &expr_decompose::EXPR_AS_INDEPENDENT,
];

pub(super) const GROUP_2: &[&Op] = &[
    &exprs::EXPR_REMOVEO,
    &exprs::EXPR_GETO,
    &exprs::EXPR_GETN,
    &exprs::EXPR_NORMAL,
    &exprs::EXPR_IS_POLYNOMIAL,
    &exprs::EXPR_IS_RATIONAL_FUNCTION,
    &exprs::EXPR_IS_ALGEBRAIC_EXPR,
    &exprs::EXPR_TAYLOR_TERM,
    &exprs::EXPR_DIR,
    &exprs::EXPR_FACTOR,
    &exprs::EXPR_SEPARATE,
    &exprs::EXPR_CONJUGATE,
    &exprs::EXPR_TRANSPOSE,
    &exprs::EXPR_ADJOINT,
    &exprs::EXPR_AS_EXPR,
    &exprs::ORDER_REMOVEO,
    &exprs::ORDER_GETO,
    &exprs::LIMIT_DOIT,
];

pub(super) const GROUP_3: &[&Op] = &[
    &basic::SUBS,
    &basic::XREPLACE,
    &basic::ATOM_XREPLACE,
    &basic::EVALF,
    &basic::MINMAX_EVALF,
    &basic::MINMAX_N,
    &basic::N,
    &expr_methods::EXPR_LSERIES,
    &expr_methods::EXPR_NSERIES,
    &expr_methods::EXPR_ASERIES,
    &expr_methods::EXPR_AS_COEFF_EXPONENT,
    &expr_methods::EXPR_IS_MEROMORPHIC,
    &expr_methods::EXPR_AS_TERMS,
    &expr_methods::EXPR_AS_COEFFICIENT,
    &expr_methods::EXPR_EXTRACT_MULTIPLICATIVELY,
    &expr_methods::EXPR_EXTRACT_BRANCH_FACTOR,
    &expr_methods::EXPR_AS_NUMER_DENOM,
    &expr_methods::EXPR_AS_BASE_EXP,
    &expr_methods::EXPR_COULD_EXTRACT_MINUS_SIGN,
    &expr_methods::EXPR_AS_REAL_IMAG,
    &expr_methods::EXPR_CANCEL,
    &expr_methods::EXPR_TOGETHER,
    &expr_methods::BASIC_SIMPLIFY,
    &expr_methods::BASIC_COUNT_OPS,
    &expr_methods::BASIC_COMPARE,
    &expr_methods::BASIC_IS_HYPERGEOMETRIC,
    &expr_methods::BASIC_COULD_EXTRACT_MINUS_SIGN,
];

pub(super) const GROUP_4: &[&Op] = &[
    &basic::ATOMS,
    &basic::HAS,
    &basic::FIND,
    &basic::COUNT,
    &basic::MATCH,
    &basic::MATCHES,
];

pub(super) const GROUP_5: &[&Op] = &[&symbols::SYMBOLS];

pub(super) const GROUP_6: &[&Op] = &[
    &guess_more4::RATIONALIZE,
    &core_tail4::MOD_EVAL,
    &core_tail4::CHECK_CONVERGENCE,
];

pub(super) const GROUP_7: &[&Op] = &[&basic::REWRITE, &basic::DUMMY_EQ];

pub(super) const GROUP_8: &[&Op] = &[&unchanged::UNCHANGED];

pub(super) const GROUP_9: &[&Op] = &[
    &expr_coeff::EXPR_COEFF,
    &basic::REPLACE,
    &basic::HAS_FREE,
    &basic::EXPR_AS_COEFF_ADD,
    &basic::ADD_AS_COEFF_ADD,
    &basic::NUMBER_AS_COEFF_ADD,
];

pub(super) const GROUP_10: &[&Op] = &[
    &basic::HAS_XFREE,
    &expr_equals::EXPR_EQUALS,
    &expr_equals::EXPR_IS_CONSTANT,
    &expr_equals::POW_IS_CONSTANT,
    &expr_equals::NUMBER_IS_CONSTANT,
    &expr_equals::SYMBOL_IS_CONSTANT,
];

pub(super) const GROUP_11: &[&Op] = &[
    &core_shapes::ADD_AS_NUMER_DENOM,
    &core_shapes::MUL_AS_NUMER_DENOM,
    &core_shapes::POW_AS_NUMER_DENOM,
    &core_shapes::RATIONAL_AS_NUMER_DENOM,
    &core_shapes::INTEGER_AS_NUMER_DENOM,
    &core_shapes::MUL_AS_BASE_EXP,
    &core_shapes::POW_AS_BASE_EXP,
    &core_shapes::ADD_AS_REAL_IMAG,
    &core_shapes::MUL_AS_REAL_IMAG,
    &core_shapes::POW_AS_REAL_IMAG,
    &core_shapes::SYMBOL_AS_REAL_IMAG,
    &core_shapes::BASIC_AS_CONTENT_PRIMITIVE,
    &core_shapes::EXPR_AS_CONTENT_PRIMITIVE,
    &core_shapes::ADD_AS_CONTENT_PRIMITIVE,
    &core_shapes::MUL_AS_CONTENT_PRIMITIVE,
    &core_shapes::POW_AS_CONTENT_PRIMITIVE,
    &core_shapes::RATIONAL_AS_CONTENT_PRIMITIVE,
    &core_shapes::NUMBER_COULD_EXTRACT_MINUS_SIGN,
    &core_shapes::ADD_COULD_EXTRACT_MINUS_SIGN,
    &core_shapes::MUL_COULD_EXTRACT_MINUS_SIGN,
    &core_shapes::RATIONAL_FLOOR,
    &core_shapes::INTEGER_FLOOR,
    &core_shapes::FLOAT_FLOOR,
    &core_shapes::RATIONAL_CEILING,
    &core_shapes::INTEGER_CEILING,
    &core_shapes::FLOAT_CEILING,
    &core_shapes::EXPR_AS_COEFF_ADD,
    &core_shapes::NUMBER_AS_COEFF_ADD,
    &core_shapes::RATIONAL_AS_COEFF_ADD,
    &core_shapes::ADD_AS_COEFF_ADD,
    &core_shapes::EXPR_AS_COEFF_MUL,
    &core_shapes::NUMBER_AS_COEFF_MUL,
    &core_shapes::RATIONAL_AS_COEFF_MUL,
    &core_shapes::MUL_AS_COEFF_MUL,
    &core_shapes::ADD_AS_TWO_TERMS,
    &core_shapes::MUL_AS_TWO_TERMS,
    &core_shapes::ADD_PRIMITIVE,
    &core_shapes::EXPR_COUNT_OPS,
    &core_shapes::ADD_REMOVEO,
    &core_shapes::ADD_GETO,
    &core_shapes::EXPR_EXTRACT_ADDITIVELY,
    &core_shapes::NUMBER_AS_COEFF_MUL_TUPLE,
    &core_shapes::POW_INVERSE,
];

pub(super) const GROUP_12: &[&Op] = &[
    &secondquant6::NEW,
    &secondquant6::APPLY,
    &secondquant6::DELTAS,
    &secondquant6::AB,
    &secondquant6::CB,
    &secondquant6::CONTRACTION,
    &secondquant6::PERMUTED,
    &secondquant6::INNER_EVAL,
    &secondquant6::AF,
    &secondquant6::CF,
    &nonclassical6::PAULI,
    &nonclassical6::GRAD,
    &nonclassical6::PAULI_NEW,
    &nonclassical6::WIGNER_CLASS_KEY,
];

pub(super) const GROUP_13: &[&Op] = &[
    &core_helpers4::H0,
    &core_helpers4::H13,
    &core_helpers4::H25,
    &core_helpers4::H26,
    &core_helpers4::H27,
    &core_round4::M0,
    &core_round4::M1,
    &core_round4::M2,
    &core_round4::M3,
    &core_round4::M4,
    &core_round4::M6,
    &core_round4::M9,
    &core_round4::M10,
    &core_round4::M11,
    &core_round4::M12,
    &core_round4::M13,
    &core_round4::M14,
    &core_round4::M15,
    &core_round4::M16,
    &core_round4::M17,
    &core_round4::M18,
    &core_round4::M19,
    &core_round4::M20,
    &core_round4::M21,
    &core_round4::M22,
    &core_round4::M23,
    &core_round4::M24,
    &core_round4::M25,
    &core_round4::M26,
    &core_round4::M27,
    &core_round4::M28,
    &core_round4::M29,
    &core_round4::M30,
    &core_round4::M31,
    &core_round4::M32,
    &core_round4::M33,
    &core_round4::M34,
    &core_round4::M35,
    &core_round4::M36,
];

pub(super) const GROUP_14: &[&Op] = &[
    &bela_native_integrals::ops::concrete_integral::EQ_INTEGRATE,
    &core_more4::RAT_FACTORS,
    &core_more4::SUM_ZETA,
    &core_more4::ONE_FACTORS,
    &core_poly4::EXPR_AS_POLY,
    &core_poly4::EQ_AS_POLY,
];

pub(super) const GROUP_15: &[&Op] = &[
    &core_eval_more4::ISZERO,
    &core_eval_more4::PURE_COMPLEX,
    &core_eval_more4::EVALF_SUBS,
    &core_eval_more4::MPF_NORM,
    &core_more4::INF_EVALF,
    &core_more4::NINF_EVALF,
    &core_more4::I_BASE_EXP,
    &core_class_more4::SYMBOL_AS_SET,
    &core_class_more4::POW_TAYLOR,
    &raw_complex4::FINALIZE,
    &raw_complex4::CHOP,
];

pub(super) const GROUP_16: &[&Op] = &[
    &core_fourier_alias4::FOURIER,
    &core_fourier_alias4::SYMBOL_DUMMY,
    &core_fourier_alias4::BASIC_DUMMY,
    &core_fourier_alias4::SUBS_EVALF,
    &core_fourier_alias4::FUNCTION_FDIFF,
    &core_rel_equals4::EQUALS,
    &core_fourier_alias4::DISAMBIGUATE,
];

pub(super) const GROUP_17: &[&Op] = &[
    &core_random4::COMPLEX,
    &core_finish4::EQUAL,
    &core_finish4::CLOSE,
];

pub(super) const GROUP_18: &[&Op] = &[
    &containers8::OWN,
    &containers8::GET,
    &containers8::SET,
    &containers8::ITER,
    &containers8::ZIP_ADD,
];

pub(super) const GROUP_19: &[&Op] = &[
    &class_identity7::RETAIN,
    &class_identity7::INFO,
    &class_identity7::BASES,
    &class_identity7::SAME,
    &class_identity7::SUBCLASS,
    &class_identity7::INVOKE,
];
