//! Activation dynamics (`sympy.physics.biomechanics.activation`): the
//! first-order model of De Groote et al., 2016.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
use super::Ops;
use crate::expr::{Context, Expr, Func};

/// The default constants of the first-order model (`with_defaults`):
/// activation time constant, deactivation time constant and smoothing
/// rate, as the strings `Float` parses.
pub const FIRST_ORDER_DEFAULTS: [&str; 3] = ["0.015", "0.060", "10.0"];

/// The rate of change of activation `da/dt` of the first-order model,
/// for excitation `e`, activation `a`, activation and deactivation time
/// constants `tau_a` and `tau_d`, and smoothing rate `b`:
///
/// `((1/2 + a0)/(tau_a*a1) + a1*(1/2 - a0)/tau_d)*(e - a)`, with
/// `a0 = tanh(b*(e - a))/2` and `a1 = 1/2 + 3*a/2`.
pub fn first_order_rate(
    c: &Context,
    e: &Expr,
    a: &Expr,
    tau_a: &Expr,
    tau_d: &Expr,
    b: &Expr,
) -> Expr {
    let o = Ops(c);
    let half = o.rat(1, 2);
    let gap = o.sub(e, a);
    let a0 = o.mul(&half, &o.f(Func::Tanh, &o.mul(b, &gap)));
    let a1 = o.add(&half, &o.mul(&o.rat(3, 2), a));
    let a2 = o.div(&o.add(&half, &a0), &o.mul(tau_a, &a1));
    let a3 = o.div(&o.mul(&a1, &o.sub(&half, &a0)), tau_d);
    o.mul(&o.add(&a2, &a3), &gap)
}
