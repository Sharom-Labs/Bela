//! Native classical orthogonal polynomials with the degree keyword-only:
//! `chebyshev_first_kind(x, degree=n)`, `hermite_physicists(x, degree=n)`,
//! `associated_legendre(x, degree=l, order=m)` (native API design,
//! "Functions sweep"). There is no bare `hermite`: the physicists' H_n and
//! the probabilists' He_n are different polynomials (H_2 = 4x**2 - 2,
//! He_2 = x**2 - 1), and a default would silently give one field the
//! other's.
use bela_core::{Error, Func};

use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

macro_rules! with_degree {
    ($($name:ident = $f:ident, $text:literal, $doc:literal;)*) => {$(
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[pos("x", Ty::Basic), kwonly_required("degree", Ty::Basic)],
            Ty::Basic,
            |c, a| {
                let (x, degree) = (a.expr(c, 0)?, a.expr(c, 1)?);
                Ok(Value::Expr(c.core.func(Func::$f, &[degree, x])?))
            },
        )
        .native_construction()
        .missing_argument_hint(concat!("pass the degree by keyword: ", $text, "(x, degree=n)"))
        .positional_overflow_hint(concat!($text, "(x, degree=n); the degree is keyword-only"))
        .source_documentation(Some($doc));
    )*};
}

with_degree! {
    CHEBYSHEV_FIRST_KIND = ChebyshevT, "chebyshev_first_kind",
        "The Chebyshev polynomial of the first kind T_n(x), with T_n(cos t) = cos(n*t).";
    CHEBYSHEV_SECOND_KIND = ChebyshevU, "chebyshev_second_kind",
        "The Chebyshev polynomial of the second kind U_n(x), with \
         U_n(cos t) = sin((n + 1)*t)/sin(t).";
    HERMITE_PHYSICISTS = Hermite, "hermite_physicists",
        "The physicists' Hermite polynomial H_n(x), orthogonal for the weight exp(-x**2): \
         H_2 = 4*x**2 - 2. For the probabilists' He_n use hermite_probabilists.";
    HERMITE_PROBABILISTS = HermiteProb, "hermite_probabilists",
        "The probabilists' Hermite polynomial He_n(x), orthogonal for the weight \
         exp(-x**2/2): He_2 = x**2 - 1. For the physicists' H_n use hermite_physicists.";
}

pub static ASSOCIATED_LEGENDRE: Op = Op::function(
    "native.associated_legendre",
    "sympy_bela.ext.native.associated_legendre",
    &[
        pos("x", Ty::Basic),
        kwonly_required("degree", Ty::Basic),
        kwonly_required("order", Ty::Basic),
        kwonly_required("condon_shortley_phase", Ty::Any),
    ],
    Ty::Basic,
    |c, a| {
        let (x, degree, order) = (a.expr(c, 0)?, a.expr(c, 1)?, a.expr(c, 2)?);
        let Value::Bool(phase) = a.value(3) else {
            return Err(Error::Type(
                "condon_shortley_phase must be True (include) or False (omit)".into(),
            )
            .into());
        };
        let value = c
            .core
            .func(Func::AssocLegendre, &[degree, order.clone(), x])?;
        Ok(Value::Expr(if phase {
            value
        } else {
            let correction = c.core.pow(&c.core.integer(-1), &c.core.neg(&order)?)?;
            c.core.mul([correction, value])?
        }))
    },
)
.native_construction()
.missing_argument_hint(
    "pass degree=l, order=m, and condon_shortley_phase=True (include) or False (omit) by keyword",
)
.positional_overflow_hint("pass degree, order, and condon_shortley_phase by keyword")
.source_documentation(Some(
    "The associated Legendre function P_l^m(x) = (-1)**m (1 - x**2)**(m/2) d^m/dx^m P_l(x), \
     with condon_shortley_phase=True. Use False to omit the (-1)**m factor.",
));

crate::register_ops! {
    CHEBYSHEV_FIRST_KIND, CHEBYSHEV_SECOND_KIND, HERMITE_PHYSICISTS, HERMITE_PROBABILISTS,
    ASSOCIATED_LEGENDRE
}
