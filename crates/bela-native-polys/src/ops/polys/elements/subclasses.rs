//! The element methods SymPy's subclasses define again under their own
//! parameter names (`GaussianDomain.canonical_unit(self, d)`), over the
//! kernels of the `Domain` methods.

use crate::bind::Args;
use crate::context::Ctx;
use crate::error::Result;
use crate::op::{Op, Param, Ty, pos};
use crate::value::Value;
#[allow(unused_imports)]
use crate::{CtxPolysExt as _, HostPolysExt as _, ValueExt as _};

use super::{A, AB, SELF};

const D: &[Param] = &[SELF, pos("d", Ty::Any)];
const ELEMENT: &[Param] = &[SELF, pos("element", Ty::Any)];
const ITEMS: &[Param] = &[SELF, pos("items", Ty::Any)];

/// `renamed!(STAT, BASE, "module", "Class", "Receiver", "name", PARAMS)`.
macro_rules! renamed {
    ($stat:ident, $base:expr, $module:literal, $class:literal, $recv:literal,
     $name:literal, $params:expr) => {
        pub static $stat: Op = Op::method(
            concat!($recv, ".", $name),
            concat!("sympy.polys.domains.", $module, ".", $class, ".", $name),
            $recv,
            $params,
            Ty::Any,
            $base.kernel,
        );
    };
}

macro_rules! gaussian {
    ($stat:ident, $base:expr, $class:literal, $name:literal, $params:expr) => {
        renamed!(
            $stat,
            $base,
            "gaussiandomains",
            $class,
            $class,
            $name,
            $params
        );
    };
}
gaussian!(
    GAUSSIAN_TO_SYMPY,
    super::TO_SYMPY,
    "GaussianDomain",
    "to_sympy",
    A
);
gaussian!(
    GAUSSIAN_FROM_SYMPY,
    super::FROM_SYMPY,
    "GaussianDomain",
    "from_sympy",
    A
);
gaussian!(
    GAUSSIAN_CANONICAL_UNIT,
    super::CANONICAL_UNIT,
    "GaussianDomain",
    "canonical_unit",
    D
);
gaussian!(
    GAUSSIAN_IS_NEGATIVE,
    super::IS_NEGATIVE,
    "GaussianDomain",
    "is_negative",
    ELEMENT
);
gaussian!(
    GAUSSIAN_IS_POSITIVE,
    super::IS_POSITIVE,
    "GaussianDomain",
    "is_positive",
    ELEMENT
);
gaussian!(
    GAUSSIAN_IS_NONNEGATIVE,
    super::IS_NONNEGATIVE,
    "GaussianDomain",
    "is_nonnegative",
    ELEMENT
);
gaussian!(
    GAUSSIAN_IS_NONPOSITIVE,
    super::IS_NONPOSITIVE,
    "GaussianDomain",
    "is_nonpositive",
    ELEMENT
);
gaussian!(
    GAUSSIAN_INTEGER_CHARACTERISTIC,
    super::CHARACTERISTIC,
    "GaussianIntegerRing",
    "characteristic",
    &[SELF]
);
gaussian!(
    GAUSSIAN_INTEGER_GCDEX,
    super::GCDEX,
    "GaussianIntegerRing",
    "gcdex",
    AB
);
gaussian!(
    GAUSSIAN_RATIONAL_CHARACTERISTIC,
    super::CHARACTERISTIC,
    "GaussianRationalField",
    "characteristic",
    &[SELF]
);
gaussian!(
    GAUSSIAN_RATIONAL_NUMER,
    super::NUMER,
    "GaussianRationalField",
    "numer",
    A
);
gaussian!(
    GAUSSIAN_RATIONAL_DENOM,
    super::DENOM,
    "GaussianRationalField",
    "denom",
    A
);

renamed!(
    EXRAW_SUM,
    super::SUM,
    "expressionrawdomain",
    "ExpressionRawDomain",
    "ExpressionRawDomain",
    "sum",
    ITEMS
);

macro_rules! old_fraction_field {
    ($stat:ident, $base:expr, $name:literal, $params:expr) => {
        renamed!(
            $stat,
            $base,
            "old_fractionfield",
            "FractionField",
            "OldFractionField",
            $name,
            $params
        );
    };
}
old_fraction_field!(OLD_FRACTION_FIELD_TO_SYMPY, super::TO_SYMPY, "to_sympy", A);
old_fraction_field!(
    OLD_FRACTION_FIELD_FROM_SYMPY,
    super::FROM_SYMPY,
    "from_sympy",
    A
);
old_fraction_field!(
    OLD_FRACTION_FIELD_IS_POSITIVE,
    super::IS_POSITIVE,
    "is_positive",
    A
);
old_fraction_field!(
    OLD_FRACTION_FIELD_IS_NEGATIVE,
    super::IS_NEGATIVE,
    "is_negative",
    A
);
old_fraction_field!(
    OLD_FRACTION_FIELD_IS_NONPOSITIVE,
    super::IS_NONPOSITIVE,
    "is_nonpositive",
    A
);
old_fraction_field!(
    OLD_FRACTION_FIELD_IS_NONNEGATIVE,
    super::IS_NONNEGATIVE,
    "is_nonnegative",
    A
);
pub static OLD_FRACTION_FIELD_NUMER: Op = Op::method(
    "OldFractionField.numer",
    "sympy.polys.domains.old_fractionfield.FractionField.numer",
    "OldFractionField",
    A,
    Ty::Any,
    old_numer,
)
.borrow_objects();
pub static OLD_FRACTION_FIELD_DENOM: Op = Op::method(
    "OldFractionField.denom",
    "sympy.polys.domains.old_fractionfield.FractionField.denom",
    "OldFractionField",
    A,
    Ty::Any,
    old_denom,
)
.borrow_objects();

/// The numerator or denominator of an old fraction field's element, an
/// element (`DMP`) of the field's ring.
fn old_part(ctx: &Ctx<'_>, a: &Args, numer: bool) -> Result<Value> {
    crate::object::attr::call(
        ctx,
        &a.value(1),
        if numer { "numer" } else { "denom" },
        vec![],
    )
}

fn old_numer(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    old_part(ctx, a, true)
}

fn old_denom(ctx: &Ctx<'_>, a: &Args) -> Result<Value> {
    old_part(ctx, a, false)
}

macro_rules! old_ring {
    ($stat:ident, $base:expr, $class:literal, $name:literal, $params:expr) => {
        renamed!(
            $stat,
            $base,
            "old_polynomialring",
            $class,
            $class,
            $name,
            $params
        );
    };
}
old_ring!(
    OLD_RING_REVERT,
    super::REVERT,
    "PolynomialRingBase",
    "revert",
    A
);
old_ring!(
    GLOBAL_RING_FROM_SYMPY,
    super::FROM_SYMPY,
    "GlobalPolynomialRing",
    "from_sympy",
    A
);
old_ring!(
    LOCAL_RING_TO_SYMPY,
    super::TO_SYMPY,
    "GeneralizedPolynomialRing",
    "to_sympy",
    A
);
old_ring!(
    LOCAL_RING_FROM_SYMPY,
    super::FROM_SYMPY,
    "GeneralizedPolynomialRing",
    "from_sympy",
    A
);
old_ring!(
    LOCAL_RING_EXQUO,
    super::EXQUO,
    "GeneralizedPolynomialRing",
    "exquo",
    AB
);

macro_rules! quotient_ring {
    ($stat:ident, $base:expr, $name:literal, $params:expr) => {
        renamed!(
            $stat,
            $base,
            "quotientring",
            "QuotientRing",
            "QuotientRing",
            $name,
            $params
        );
    };
}
quotient_ring!(QUOTIENT_RING_TO_SYMPY, super::TO_SYMPY, "to_sympy", A);
quotient_ring!(QUOTIENT_RING_FROM_SYMPY, super::FROM_SYMPY, "from_sympy", A);
quotient_ring!(QUOTIENT_RING_REVERT, super::REVERT, "revert", A);
quotient_ring!(QUOTIENT_RING_IS_ZERO, super::IS_ZERO, "is_zero", A);
