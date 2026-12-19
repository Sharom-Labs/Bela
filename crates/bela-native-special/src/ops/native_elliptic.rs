//! The elliptic integrals and Jacobi functions all share the required
//! choice between the parameter m and the modulus k (m = k**2).
use bela_core::{Expr, Func};

use crate::convention::exactly_one;
use crate::op::{Lit, Ty, kwonly, kwonly_required, opt, pos};
use crate::{Args, Ctx, Op, Result, Value};

const HINT: &str = "pass parameter=m (as most software takes it) or modulus=k \
                    (as DLMF and many textbooks write it), where m = k**2";
const PARAMETER: crate::op::Param = kwonly("parameter", Ty::Basic, Lit::None);
const MODULUS: crate::op::Param = kwonly("modulus", Ty::Basic, Lit::None);

fn parameter(c: &Ctx<'_>, a: &Args, first: usize) -> Result<Expr> {
    let (index, value) = exactly_one(c, a, &[first, first + 1])?;
    if index == first {
        Ok(value)
    } else {
        Ok(c.core.pow(&value, &c.core.integer(2))?)
    }
}

macro_rules! integral {
    ($id:ident, $name:literal, $complete:ident, $incomplete:ident, $doc:literal) => {
        pub static $id: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            &[opt("phi", Ty::Basic, Lit::None), PARAMETER, MODULUS],
            Ty::Basic,
            |c, a| {
                let m = parameter(c, a, 1)?;
                Ok(Value::Expr(match a.opt_expr(c, 0)? {
                    Some(phi) => c.core.func(Func::$incomplete, &[phi, m])?,
                    None => c.core.func(Func::$complete, &[m])?,
                }))
            },
        )
        .native_construction()
        .missing_argument_hint(HINT)
        .positional_overflow_hint(HINT)
        .source_documentation(Some(concat!(
            $doc,
            " Exactly one of parameter=m or modulus=k is required (m = k**2)."
        )));
    };
}

integral!(
    ELLIPTIC_INTEGRAL_FIRST_KIND,
    "elliptic_integral_first_kind",
    EllipticK,
    EllipticF,
    "The integral of 1/sqrt(1 - m*sin(t)**2) from 0 to phi, or to pi/2 when phi is omitted."
);
integral!(
    ELLIPTIC_INTEGRAL_SECOND_KIND,
    "elliptic_integral_second_kind",
    EllipticE,
    EllipticE,
    "The integral of sqrt(1 - m*sin(t)**2) from 0 to phi, or to pi/2 when phi is omitted."
);

pub static ELLIPTIC_INTEGRAL_THIRD_KIND: Op = Op::function(
    "native.elliptic_integral_third_kind",
    "sympy_bela.ext.native.elliptic_integral_third_kind",
    &[
        opt("phi", Ty::Basic, Lit::None),
        kwonly_required("characteristic", Ty::Basic),
        PARAMETER,
        MODULUS,
    ],
    Ty::Basic,
    |c, a| {
        let n = a.expr(c, 1)?;
        let m = parameter(c, a, 2)?;
        let args = match a.opt_expr(c, 0)? {
            Some(phi) => vec![n, phi, m],
            None => vec![n, m],
        };
        Ok(Value::Expr(c.core.func(Func::EllipticPi, &args)?))
    },
)
.native_construction()
.missing_argument_hint(
    "pass characteristic=n and exactly one of parameter=m or modulus=k (m = k**2)",
)
.positional_overflow_hint(
    "the amplitude phi is optional; pass characteristic=n and parameter=m or modulus=k by keyword",
)
.source_documentation(Some(
    "The elliptic integral of the third kind, with characteristic=n. The upper limit is phi, \
     or pi/2 when phi is omitted. Exactly one of parameter=m or modulus=k is required (m = k**2).",
));

macro_rules! jacobi {
    ($($id:ident = $f:ident, $name:literal, $doc:literal;)*) => {$(
        pub static $id: Op = Op::function(
            concat!("native.", $name),
            concat!("sympy_bela.ext.native.", $name),
            &[pos("x", Ty::Basic), PARAMETER, MODULUS],
            Ty::Basic,
            |c, a| Ok(Value::Expr(c.core.func(Func::$f, &[a.expr(c, 0)?, parameter(c, a, 1)?])?)),
        )
        .native_construction()
        .missing_argument_hint(HINT)
        .positional_overflow_hint(HINT)
        .source_documentation(Some(concat!($doc, " Exactly one of parameter=m or modulus=k is required (m = k**2).")));
    )*};
}

jacobi! {
    JACOBI_SN = JacobiSn, "jacobi_sn", "The Jacobi elliptic sine sn(x|m).";
    JACOBI_CN = JacobiCn, "jacobi_cn", "The Jacobi elliptic cosine cn(x|m).";
    JACOBI_DN = JacobiDn, "jacobi_dn", "The Jacobi elliptic delta dn(x|m).";
    JACOBI_AMPLITUDE = JacobiAmplitude, "jacobi_amplitude", "The Jacobi amplitude am(x|m), the continuous real inverse of the first-kind elliptic integral for m < 1.";
}

crate::register_ops! {
    ELLIPTIC_INTEGRAL_FIRST_KIND, ELLIPTIC_INTEGRAL_SECOND_KIND, ELLIPTIC_INTEGRAL_THIRD_KIND,
    JACOBI_SN, JACOBI_CN, JACOBI_DN, JACOBI_AMPLITUDE
}
