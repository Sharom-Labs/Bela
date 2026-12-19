//! The native `Polynomial`: a view of an expression as a polynomial in
//! listed variables over a coefficient ring (the "Polynomials" section of
//! docs/design/native-api-and-dialects.md). Algorithms reuse the engine's
//! `Poly`; this module only owns the view and its rules.

macro_rules! method {
    ($name:literal, $sympy:literal, $kernel:expr $(,)?) => {
        $crate::op::Op::method(
            $name,
            $sympy,
            "Polynomial",
            &[$crate::op::pos("self", $crate::op::Ty::Any)],
            $crate::op::Ty::Any,
            $kernel,
        )
    };
}
pub(crate) use method;

mod algebra;
mod arithmetic;
mod construct;
mod constructors;
mod division;
mod evaluation;
mod forms;
pub mod groebner;
mod ring;
mod roots;
mod structure;
mod view;

pub use groebner::GROEBNER;
pub use ring::Floor;
pub use view::{POLYNOMIAL, Polynomial, make, retain};

crate::register_ops! {
    construct::NEW,
    construct::VARIABLES,
    construct::COEFFICIENT_RING,
    structure::COEFFICIENTS,
    structure::COEFFICIENTS_BY_POWER,
    structure::DEGREE,
    structure::DEGREES,
    structure::COEFFICIENT,
    structure::TERM,
    structure::MONOMIAL,
    evaluation::THEN,
    structure::MONIC,
    division::DIVMOD,
    evaluation::CALL,
    roots::ROOTS,
    roots::COUNT_ROOTS,
    roots::POLYNOMIAL_ROOT,
    algebra::DISCRIMINANT,
    algebra::RESULTANT,
    algebra::SQUARE_FREE_PART,
    algebra::SQUARE_FREE_FACTORS,
    constructors::INTERPOLATE,
    constructors::CYCLOTOMIC,
    forms::HORNER_FORM,
    forms::FUNCTIONAL_DECOMPOSITION,
    groebner::GROEBNER_BASIS,
    groebner::REDUCE,
    groebner::CONTAINS,
    evaluation::SUBSTITUTE,
    groebner::REMAINDER,
    groebner::VARIABLES,
    groebner::MONOMIAL_ORDER,
}

/// Whether `op` takes polynomial views as such (its own family, Gröbner
/// bases included); every other operation receives a view's expression.
pub fn takes_view(op: &crate::op::Op) -> bool {
    matches!(op.receiver, Some("Polynomial" | "NativeGroebnerBasis"))
        || std::ptr::eq(op, &super::native_lcm::LCM)
        || REGISTERED.iter().any(|o| std::ptr::eq(*o, op))
}
