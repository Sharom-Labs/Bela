//! Native `spherical_harmonic(degree=l, order=m, polar=theta, azimuth=phi)`.
//! The angles are passed by role, not position, because physics and
//! calculus texts swap theta and phi (native API design, "Functions
//! sweep"). The Condon-Shortley phase (-1)**m is included:
//! Y_1^1 = -sqrt(3/(8*pi)) sin(theta) exp(i*phi).
use bela_core::{Expr, Func, Number};

use crate::op::{Ty, kwonly_required};
use crate::{Op, Value};

pub static SPHERICAL_HARMONIC: Op = Op::function(
    "native.spherical_harmonic",
    "sympy_bela.ext.native.spherical_harmonic",
    &[
        kwonly_required("degree", Ty::Basic),
        kwonly_required("order", Ty::Basic),
        kwonly_required("polar", Ty::Basic),
        kwonly_required("azimuth", Ty::Basic),
    ],
    Ty::Basic,
    |c, a| {
        let args = [a.expr(c, 0)?, a.expr(c, 1)?, a.expr(c, 2)?, a.expr(c, 3)?];
        let held = c.core.func(Func::Ynm, &args)?;
        // Small known integer degree and order: the explicit formula
        // (normalisation, associated Legendre function of cos(polar) and
        // the azimuthal phase), so Y_0^0 is 1/(2*sqrt(pi)).
        if explicit_degree_and_order(&args[0], &args[1]) {
            return Ok(Value::Expr(c.core.expand_func(&held, true)?));
        }
        Ok(Value::Expr(held))
    },
)
.native_construction()
.missing_argument_hint(
    "pass every argument by keyword: spherical_harmonic(degree=l, order=m, polar=theta, \
     azimuth=phi), where polar is the angle from the z axis and azimuth the angle in the \
     x-y plane",
)
.positional_overflow_hint(
    "spherical_harmonic(degree=l, order=m, polar=theta, azimuth=phi); texts disagree on the \
     order of the angles",
)
.source_documentation(Some(
    "The spherical harmonic Y_l^m(polar, azimuth), with polar the angle from the z axis and \
     azimuth the angle in the x-y plane. Includes the Condon-Shortley phase (-1)**m: \
     Y_1^1 = -sqrt(3/(8*pi)) sin(polar) exp(i*azimuth).",
));

/// Whether degree l and order m are integers with 0 <= |m| <= l <= 8, for
/// which the explicit formula is small and exact.
fn explicit_degree_and_order(degree: &Expr, order: &Expr) -> bool {
    let small = |e: &Expr| match e.as_number() {
        Some(Number::Integer(k)) => k.to_i64(),
        _ => None,
    };
    matches!(
        (small(degree), small(order)),
        (Some(l), Some(m)) if (0..=8).contains(&l) && m.abs() <= l
    )
}

crate::register_ops! { SPHERICAL_HARMONIC }
