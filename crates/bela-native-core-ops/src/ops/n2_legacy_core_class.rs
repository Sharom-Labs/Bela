//! Original legacy discovery slot; the class/model moves with N3.
use crate::registry::{LegacyClass, RuntimeExtensions};
static EXTENSIONS: RuntimeExtensions = RuntimeExtensions {
    legacy_classes: &[LegacyClass {
        order: 2,
        class: &crate::ops::expr_builder9::CLASS,
    }],
    // prep-n3: retain this existing bundle's discovery/legacy-class position.
    services: &[&HELPER_SERVICE, &FACTORS_REPR_SERVICE],
    ..RuntimeExtensions::EMPTY
};
crate::register_runtime_extensions! { EXTENSIONS }

static HELPERS: crate::kernel::Helpers = crate::kernel::Helpers {
    operation_refs: &[
        &crate::ops::basic::ATOMS,
        &crate::ops::basic::EVALF,
        &crate::ops::basic::HAS,
        &crate::ops::basic::MATCH,
        &crate::ops::basic::SUBS,
        &crate::ops::basic::XREPLACE,
        &crate::ops::core::SYMPIFY,
        &crate::ops::expand::EXPR_EXPAND,
        &crate::ops::expand::EXPAND,
        &crate::ops::expr_coeff::EXPR_COEFF,
        &crate::ops::expr_equals::EXPR_EQUALS,
        &crate::ops::expr_methods::BASIC_SIMPLIFY,
        &crate::ops::exprs::EXPR_IS_POLYNOMIAL,
        &crate::ops::exprtools::FACTOR_TERMS,
        &crate::ops::recursive_call::BASIC_RCALL,
        &crate::ops::symbols::SYMBOLS,
    ],
    replace: crate::ops::basic::replace,
    subs_pairs: crate::ops::basic::subs_pairs,
    foreign_receiver: crate::ops::foreign_receiver::run,
};
static HELPER_SERVICE: crate::registry::Service = crate::registry::Service {
    key: crate::kernel::HELPERS_KEY,
    value: &HELPERS,
};
static FACTORS_REPR: crate::runtime_object::Repr = crate::runtime_object::Repr {
    class: crate::ops::factors5::CLASS,
    repr: crate::ops::factors5::repr,
};
static FACTORS_REPR_SERVICE: crate::registry::Service = crate::registry::Service {
    key: "sympy_bela.core.factors.repr/v1",
    value: &FACTORS_REPR,
};
