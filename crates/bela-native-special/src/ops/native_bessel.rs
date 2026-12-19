//! Native Bessel-type functions under descriptive names
//! (`bessel_first_kind`, not SymPy's `besselj`) with the order keyword-only:
//! `bessel_first_kind(x, order=nu)` (native API design, "Functions sweep").
//! `order=` is the same keyword as `hankel_transform(order=)`. The Airy
//! functions keep their names, because the letters are the names.
use bela_core::Func;

use super::native_trigonometric::unary;
use crate::op::{Ty, kwonly_required, pos};
use crate::{Op, Value};

macro_rules! with_order {
    ($($name:ident = $f:ident, $text:literal, $doc:literal;)*) => {$(
        pub static $name: Op = Op::function(
            concat!("native.", $text),
            concat!("sympy_bela.ext.native.", $text),
            &[pos("x", Ty::Basic), kwonly_required("order", Ty::Basic)],
            Ty::Basic,
            |c, a| {
                let (x, order) = (a.expr(c, 0)?, a.expr(c, 1)?);
                Ok(Value::Expr(c.core.func(Func::$f, &[order, x])?))
            },
        )
        .native_construction()
        .missing_argument_hint(concat!("pass the required order by keyword: ", $text, "(x, order=nu)"))
        .positional_overflow_hint(concat!(
            $text,
            "(x, order=nu); the order is keyword-only"
        ))
        .source_documentation(Some($doc));
    )*};
}

with_order! {
    BESSEL_FIRST_KIND = Besselj, "bessel_first_kind",
        "The Bessel function of the first kind J_nu(x); order= is nu.";
    BESSEL_SECOND_KIND = Bessely, "bessel_second_kind",
        "The Bessel function of the second kind Y_nu(x); order= is nu.";
    MODIFIED_BESSEL_FIRST_KIND = Besseli, "modified_bessel_first_kind",
        "The modified Bessel function of the first kind I_nu(x); order= is nu.";
    MODIFIED_BESSEL_SECOND_KIND = Besselk, "modified_bessel_second_kind",
        "The modified Bessel function of the second kind K_nu(x); order= is nu.";
    HANKEL_FIRST_KIND = Hankel1, "hankel_first_kind",
        "The Hankel function of the first kind H1_nu(x) = J_nu(x) + i*Y_nu(x); order= is nu.";
    HANKEL_SECOND_KIND = Hankel2, "hankel_second_kind",
        "The Hankel function of the second kind H2_nu(x) = J_nu(x) - i*Y_nu(x); order= is nu.";
    SPHERICAL_BESSEL_FIRST_KIND = Jn, "spherical_bessel_first_kind",
        "The spherical Bessel function of the first kind j_n(x) = sqrt(pi/(2x)) J_{n+1/2}(x); \
         order= is n.";
    SPHERICAL_BESSEL_SECOND_KIND = Yn, "spherical_bessel_second_kind",
        "The spherical Bessel function of the second kind y_n(x) = sqrt(pi/(2x)) Y_{n+1/2}(x); \
         order= is n.";
}

unary! {
    AIRY_AI = Airyai, "airy_ai", "The Airy function Ai(x), the solution of y'' = x*y that decays as x grows.";
    AIRY_BI = Airybi, "airy_bi", "The Airy function Bi(x), the second solution of y'' = x*y, growing as x grows.";
}

crate::register_ops! {
    BESSEL_FIRST_KIND, BESSEL_SECOND_KIND, MODIFIED_BESSEL_FIRST_KIND,
    MODIFIED_BESSEL_SECOND_KIND, HANKEL_FIRST_KIND, HANKEL_SECOND_KIND,
    SPHERICAL_BESSEL_FIRST_KIND, SPHERICAL_BESSEL_SECOND_KIND, AIRY_AI, AIRY_BI
}
