//! Legacy logic registrations, in their original contiguous groups.

use crate::op::Op;
use crate::ops::{
    assumption_handlers7, assumption_helpers4, assumptions, assumptions_final4, assumptions_more4,
    assumptions_more7, factors5, facts_more7, logic, logic_dpll, logic_inference, logic_kb,
    logic_round4, logic_sat, logic_terms,
};

pub(super) const GROUP_0: &[&Op] = &[
    &assumptions::ASK,
    &assumptions::REFINE,
    &assumptions::SATASK,
    &assumptions::OLD_PREDICATES,
];

pub(super) const GROUP_1: &[&Op] = &[
    &logic::IS_LITERAL,
    &logic::IS_CNF,
    &logic::IS_DNF,
    &logic::IS_ANF,
    &logic::IS_NNF,
    &logic::ELIMINATE_IMPLICATIONS,
    &logic::DISTRIBUTE_AND_OVER_OR,
    &logic::DISTRIBUTE_OR_OVER_AND,
    &logic::DISTRIBUTE_XOR_OVER_AND,
    &logic::TO_NNF,
    &logic::TO_ANF,
    &logic::TO_CNF,
    &logic::TO_DNF,
    &logic::SIMPLIFY_LOGIC,
    &logic::SOPFORM,
    &logic::POSFORM,
    &logic::BOOLEANFUNCTION_SIMPLIFY,
];

pub(super) const GROUP_2: &[&Op] = &[
    &logic_inference::PL_TRUE,
    &logic_inference::VALID,
    &logic_inference::ENTAILS,
    &logic_inference::LITERAL_SYMBOL,
    &logic_inference::BOOLEAN_EQUALS,
    &logic_inference::BOOLEAN_AS_SET,
    &logic_inference::BOOL_MAP,
    &logic_inference::GATEINPUTCOUNT,
    &logic_inference::AS_BOOLEAN,
    &logic_inference::ANF_COEFFS,
];

pub(super) const GROUP_3: &[&Op] = &[
    &logic_sat::SATISFIABLE,
    &logic_sat::DPLL2_SATISFIABLE,
    &logic_sat::DPLL_SATISFIABLE,
    &logic_terms::BOOL_MINTERM,
    &logic_terms::BOOL_MAXTERM,
    &logic_terms::BOOL_MONOMIAL,
    &logic_terms::TERM_TO_INTEGER,
    &logic_terms::TRUTH_TABLE,
    &logic_terms::DIMACS_LOAD,
    &logic_kb::CONJUNCTS,
    &logic_kb::DISJUNCTS,
    &logic_kb::PROPKB_TELL,
    &logic_kb::PROPKB_ASK,
    &logic_kb::PROPKB_RETRACT,
    &logic_dpll::DPLL,
    &logic_dpll::DPLL_INT_REPR,
    &logic_dpll::FIND_PURE_SYMBOL,
    &logic_dpll::FIND_PURE_SYMBOL_INT_REPR,
    &logic_dpll::FIND_UNIT_CLAUSE,
    &logic_dpll::FIND_UNIT_CLAUSE_INT_REPR,
    &logic_dpll::UNIT_PROPAGATE,
    &logic_dpll::UNIT_PROPAGATE_INT_REPR,
    &logic_dpll::PL_TRUE_INT_REPR,
    &logic_dpll::TO_INT_REPR,
    &logic_terms::ANFFORM,
    &logic_kb::KB_TELL,
    &logic_kb::KB_ASK,
    &logic_kb::KB_RETRACT,
];

pub(super) const GROUP_4: &[&Op] = &[
    &assumption_helpers4::A0,
    &assumption_helpers4::A1,
    &assumption_helpers4::A2,
    &assumption_helpers4::A3,
    &assumption_helpers4::A4,
    &assumption_helpers4::A5,
    &assumption_helpers4::A6,
    &assumption_helpers4::MATRIX_ELEMENT,
];

pub(super) const GROUP_5: &[&Op] = &[
    &logic_round4::M0,
    &logic_round4::M2,
    &logic_round4::M4,
    &logic_round4::M5,
    &logic_round4::M6,
    &logic_round4::M7,
    &logic_round4::M9,
    &logic_round4::M10,
    &logic_round4::M11,
    &logic_round4::M12,
    &logic_round4::M15,
    &logic_round4::M16,
    &logic_round4::M17,
    &logic_round4::M18,
    &logic_round4::M19,
    &logic_round4::M22,
    &logic_round4::M23,
];

pub(super) const GROUP_6: &[&Op] = &[
    &assumptions_more4::ASK_ALL,
    &assumptions_more4::ASK_ANY,
    &assumptions_more4::FULL_INFERENCE,
];

pub(super) const GROUP_7: &[&Op] = &[
    &assumptions_final4::ALL,
    &assumptions_final4::ANY,
    &assumptions_final4::ONE,
];

pub(super) const GROUP_8: &[&Op] = &[
    &factors5::AS_EXPR,
    &factors5::MUL,
    &factors5::NORMAL,
    &factors5::DIV,
    &factors5::QUO,
    &factors5::REM,
    &factors5::POW,
    &factors5::GCD,
    &factors5::LCM,
];

pub(super) const GROUP_9: &[&Op] = &[
    &assumptions_more7::FAILING,
    &assumptions_more7::CHECK,
    &assumptions_more7::AS_PROPERTY,
    &facts_more7::GET_KNOWN_FACTS,
    &facts_more7::GET_NUMBER_FACTS,
    &facts_more7::GET_MATRIX_FACTS,
];

pub(super) const GROUP_10: &[&Op] = &[
    &assumption_handlers7::CLOSED,
    &assumption_handlers7::BLOCK,
    &assumption_handlers7::SLICE,
    &assumption_handlers7::MUL,
    &assumption_handlers7::BLOCKS_VIEW,
    &assumption_handlers7::SLICE_VALUE,
];
