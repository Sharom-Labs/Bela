//! Biomechanics (`sympy.physics.biomechanics`). This module holds the
//! musculotendon characteristic curves of De Groote et al., 2016: each
//! curve's `doit` (with and without `evaluate`), its partial derivatives
//! (`fdiff`), its default constants and its LaTeX name. The activation
//! dynamics and the musculotendon models built on the curves are in
//! [`activation`] and [`musculotendon`].
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func};
use crate::number::Integer;

pub mod activation;
pub mod musculotendon;

/// A characteristic curve class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Curve {
    TendonForceLength,
    TendonForceLengthInverse,
    FiberForceLengthPassive,
    FiberForceLengthPassiveInverse,
    FiberForceLengthActive,
    FiberForceVelocity,
    FiberForceVelocityInverse,
}

impl Curve {
    pub const ALL: [Curve; 7] = [
        Curve::TendonForceLength,
        Curve::TendonForceLengthInverse,
        Curve::FiberForceLengthPassive,
        Curve::FiberForceLengthPassiveInverse,
        Curve::FiberForceLengthActive,
        Curve::FiberForceVelocity,
        Curve::FiberForceVelocityInverse,
    ];

    /// The SymPy class name.
    pub fn name(self) -> &'static str {
        match self {
            Curve::TendonForceLength => "TendonForceLengthDeGroote2016",
            Curve::TendonForceLengthInverse => "TendonForceLengthInverseDeGroote2016",
            Curve::FiberForceLengthPassive => "FiberForceLengthPassiveDeGroote2016",
            Curve::FiberForceLengthPassiveInverse => "FiberForceLengthPassiveInverseDeGroote2016",
            Curve::FiberForceLengthActive => "FiberForceLengthActiveDeGroote2016",
            Curve::FiberForceVelocity => "FiberForceVelocityDeGroote2016",
            Curve::FiberForceVelocityInverse => "FiberForceVelocityInverseDeGroote2016",
        }
    }

    pub fn from_name(name: &str) -> Option<Curve> {
        Curve::ALL.into_iter().find(|c| c.name() == name)
    }

    /// The constants `with_defaults` gives, as the strings `Float` parses.
    pub fn defaults(self) -> &'static [&'static str] {
        match self {
            Curve::TendonForceLength | Curve::TendonForceLengthInverse => {
                &["0.2", "0.995", "0.25", "33.93669377311689"]
            }
            Curve::FiberForceLengthPassive | Curve::FiberForceLengthPassiveInverse => {
                &["0.6", "4.0"]
            }
            Curve::FiberForceLengthActive => &[
                "0.814", "1.06", "0.162", "0.0633", "0.433", "0.717", "-0.0299", "0.2", "0.1",
                "1.0", "0.354", "0.0",
            ],
            Curve::FiberForceVelocity | Curve::FiberForceVelocityInverse => {
                &["-0.318", "-8.149", "-0.374", "0.886"]
            }
        }
    }

    /// The number of arguments: the curve's variable and its constants.
    pub fn nargs(self) -> usize {
        self.defaults().len() + 1
    }

    /// `_latex`: the LaTeX of the curve applied to the printed variable.
    pub fn latex(self, arg: &str) -> String {
        let name = match self {
            Curve::TendonForceLength => r"\operatorname{fl}^T",
            Curve::TendonForceLengthInverse => r"\left( \operatorname{fl}^T \right)^{-1}",
            Curve::FiberForceLengthPassive => r"\operatorname{fl}^M_{pas}",
            Curve::FiberForceLengthPassiveInverse => {
                r"\left( \operatorname{fl}^M_{pas} \right)^{-1}"
            }
            Curve::FiberForceLengthActive => r"\operatorname{fl}^M_{act}",
            Curve::FiberForceVelocity => r"\operatorname{fv}^M",
            Curve::FiberForceVelocityInverse => r"\left( \operatorname{fv}^M \right)^{-1}",
        };
        format!(r"{name} \left( {arg} \right)")
    }
}

/// Python's operators on expressions, as the curve formulas use them.
pub(crate) struct Ops<'a>(pub(crate) &'a Context);

impl Ops<'_> {
    pub(crate) fn mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.0.mul_(vec![a.clone(), b.clone()])
    }
    pub(crate) fn add(&self, a: &Expr, b: &Expr) -> Expr {
        self.0.add_(vec![a.clone(), b.clone()])
    }
    pub(crate) fn sub(&self, a: &Expr, b: &Expr) -> Expr {
        self.0.sub_(a, b)
    }
    pub(crate) fn div(&self, a: &Expr, b: &Expr) -> Expr {
        self.0.div_(a, b)
    }
    pub(crate) fn pow(&self, a: &Expr, b: &Expr) -> Expr {
        self.0.pow_(a, b)
    }
    pub(crate) fn neg(&self, a: &Expr) -> Expr {
        self.0.neg_(a)
    }
    pub(crate) fn int(&self, n: i64) -> Expr {
        self.0.int(n)
    }
    pub(crate) fn f(&self, f: Func, a: &Expr) -> Expr {
        self.0.func_(f, vec![a.clone()])
    }
    pub(crate) fn sqrt(&self, a: &Expr) -> Expr {
        self.0
            .pow_(a, &self.0.rat(Integer::from(1i64), Integer::from(2i64)))
    }
    /// `Rational(p, q)`.
    pub(crate) fn rat(&self, p: i64, q: i64) -> Expr {
        self.0.rat(Integer::from(p), Integer::from(q))
    }
    /// `UnevaluatedExpr(a)`.
    pub(crate) fn ue(&self, a: &Expr) -> Expr {
        self.0.unevaluated_expr(a).expect("an expression")
    }
}

/// `exp(-(num/den)**2/2)`.
fn gauss(o: &Ops<'_>, num: &Expr, den: &Expr) -> Expr {
    let q = o.pow(&o.div(num, den), &o.int(2));
    o.f(Func::Exp, &o.div(&o.neg(&q), &o.int(2)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BiomechanicsContext {
    /// `curve.doit(deep=False, evaluate=evaluate)` on the (already
    /// `doit`-ed, for a deep `doit`) arguments `a`.
    fn biomechanics_curve_doit(&self, curve: Curve, a: &[Expr], evaluate: bool) -> Expr;
    /// `curve.fdiff(argindex)` (from 1), or `None` where SymPy raises
    /// `ArgumentIndexError`.
    fn biomechanics_curve_fdiff(&self, curve: Curve, a: &[Expr], argindex: usize) -> Option<Expr>;
}

impl BiomechanicsContext for crate::Context {
    fn biomechanics_curve_doit(&self, curve: Curve, a: &[Expr], evaluate: bool) -> Expr {
        let o = Ops(self);
        let ue = |e: Expr| if evaluate { e } else { o.ue(&e) };
        let x = &a[0];
        match curve {
            Curve::TendonForceLength => {
                // c0*exp(c3*(l_T_tilde - c1)) - c2
                let (c0, c1, c2, c3) = (&a[1], &a[2], &a[3], &a[4]);
                let e = o.f(Func::Exp, &o.mul(c3, &ue(o.sub(x, c1))));
                o.sub(&o.mul(c0, &e), c2)
            }
            Curve::TendonForceLengthInverse => {
                // log((fl_T + c2)/c0)/c3 + c1
                let (c0, c1, c2, c3) = (&a[1], &a[2], &a[3], &a[4]);
                let l = o.f(Func::Log, &ue(o.div(&o.add(x, c2), c0)));
                o.add(&o.div(&l, c3), c1)
            }
            Curve::FiberForceLengthPassive => {
                // (exp(c1*(l_M_tilde - 1)/c0) - 1)/(exp(c1) - 1)
                let (c0, c1) = (&a[1], &a[2]);
                let one = o.int(1);
                let e = o.f(Func::Exp, &o.div(&o.mul(c1, &ue(o.sub(x, &one))), c0));
                o.div(&o.sub(&e, &one), &o.sub(&o.f(Func::Exp, c1), &one))
            }
            Curve::FiberForceLengthPassiveInverse => {
                // c0*log(fl_M_pas*(exp(c1) - 1) + 1)/c1 + 1
                let (c0, c1) = (&a[1], &a[2]);
                let one = o.int(1);
                let p = ue(o.mul(x, &o.sub(&o.f(Func::Exp, c1), &one)));
                let l = o.f(Func::Log, &o.add(&p, &one));
                o.add(&o.div(&o.mul(c0, &l), c1), &one)
            }
            Curve::FiberForceLengthActive => {
                // sum of c[4k]*exp(-((l_M_tilde - c[4k+1])/(c[4k+2] +
                // c[4k+3]*l_M_tilde))**2/2)
                let c = &a[1..];
                let terms: Vec<Expr> = (0..3)
                    .map(|k| {
                        let (s, m, d0, d1) =
                            (&c[4 * k], &c[4 * k + 1], &c[4 * k + 2], &c[4 * k + 3]);
                        let den = o.add(d0, &o.mul(d1, x));
                        o.mul(s, &gauss(&o, &ue(o.sub(x, m)), &den))
                    })
                    .collect();
                o.add(&o.add(&terms[0], &terms[1]), &terms[2])
            }
            Curve::FiberForceVelocity => {
                // c0*log(c1*v_M_tilde + c2 + sqrt((c1*v_M_tilde + c2)**2 + 1)) + c3
                let (c0, c1, c2, c3) = (&a[1], &a[2], &a[3], &a[4]);
                let lin = || o.add(&o.mul(c1, x), c2);
                let root = o.sqrt(&o.add(&o.pow(&ue(lin()), &o.int(2)), &o.int(1)));
                let l = o.f(Func::Log, &o.add(&lin(), &root));
                o.add(&o.mul(c0, &l), c3)
            }
            Curve::FiberForceVelocityInverse => {
                // (sinh((fv_M - c3)/c0) - c2)/c1
                let (c0, c1, c2, c3) = (&a[1], &a[2], &a[3], &a[4]);
                let s = o.f(Func::Sinh, &o.div(&ue(o.sub(x, c3)), c0));
                o.div(&o.sub(&s, c2), c1)
            }
        }
    }
    fn biomechanics_curve_fdiff(&self, curve: Curve, a: &[Expr], argindex: usize) -> Option<Expr> {
        let o = Ops(self);
        let x = &a[0];
        let one = o.int(1);
        Some(match curve {
            Curve::TendonForceLength => {
                let (c0, c1, c3) = (&a[1], &a[2], &a[4]);
                let e = o.f(Func::Exp, &o.mul(c3, &o.ue(&o.sub(x, c1))));
                match argindex {
                    1 => o.mul(&o.mul(c0, c3), &e),
                    2 => e,
                    3 => o.mul(&o.mul(&o.neg(c0), c3), &e),
                    4 => o.int(-1),
                    5 => o.mul(&o.mul(c0, &o.sub(x, c1)), &e),
                    _ => return None,
                }
            }
            Curve::TendonForceLengthInverse => {
                let (c0, c2, c3) = (&a[1], &a[3], &a[4]);
                let s = o.add(x, c2);
                match argindex {
                    1 | 4 => o.div(&one, &o.mul(c3, &s)),
                    2 => o.div(&o.int(-1), &o.mul(c0, c3)),
                    3 => one,
                    5 => {
                        let l = o.f(Func::Log, &o.ue(&o.div(&s, c0)));
                        o.div(&o.neg(&l), &o.pow(c3, &o.int(2)))
                    }
                    _ => return None,
                }
            }
            Curve::FiberForceLengthPassive => {
                let (c0, c1) = (&a[1], &a[2]);
                let em1 = o.sub(&o.f(Func::Exp, c1), &one);
                let ue = o.ue(&o.sub(x, &one));
                let e = o.f(Func::Exp, &o.div(&o.mul(c1, &ue), c0));
                match argindex {
                    // c1*exp(c1*UE(l - 1)/c0)/(c0*(exp(c1) - 1))
                    1 => o.div(&o.mul(c1, &e), &o.mul(c0, &em1)),
                    // -c1*exp(..)*UE(l - 1)/(c0**2*(exp(c1) - 1))
                    2 => o.div(
                        &o.mul(&o.mul(&o.neg(c1), &e), &ue),
                        &o.mul(&o.pow(c0, &o.int(2)), &em1),
                    ),
                    // -exp(c1)*(-1 + exp(..))/(exp(c1) - 1)**2
                    //     + exp(..)*(l - 1)/(c0*(exp(c1) - 1))
                    3 => {
                        let t1 = o.div(
                            &o.mul(&o.neg(&o.f(Func::Exp, c1)), &o.add(&o.int(-1), &e)),
                            &o.pow(&em1, &o.int(2)),
                        );
                        let t2 = o.div(&o.mul(&e, &o.sub(x, &one)), &o.mul(c0, &em1));
                        o.add(&t1, &t2)
                    }
                    _ => return None,
                }
            }
            Curve::FiberForceLengthPassiveInverse => {
                let (c0, c1) = (&a[1], &a[2]);
                let em1 = o.sub(&o.f(Func::Exp, c1), &one);
                let inner = o.add(&o.mul(x, &em1), &one);
                let l = o.f(Func::Log, &inner);
                match argindex {
                    1 => o.div(&o.mul(c0, &em1), &o.mul(c1, &inner)),
                    2 => o.div(&l, c1),
                    3 => o.sub(
                        &o.div(
                            &o.mul(&o.mul(c0, x), &o.f(Func::Exp, c1)),
                            &o.mul(c1, &inner),
                        ),
                        &o.div(&o.mul(c0, &l), &o.pow(c1, &o.int(2))),
                    ),
                    _ => return None,
                }
            }
            Curve::FiberForceLengthActive => {
                if !(1..=13).contains(&argindex) {
                    return None;
                }
                let c = &a[1..];
                let two = o.int(2);
                // exp(-(l - m)**2/(2*(d0 + d1*l)**2)), as fdiff writes it
                let g = |k: usize| {
                    let (m, d0, d1) = (&c[4 * k + 1], &c[4 * k + 2], &c[4 * k + 3]);
                    let den = o.add(d0, &o.mul(d1, x));
                    let num = o.neg(&o.pow(&o.sub(x, m), &two));
                    o.f(Func::Exp, &o.div(&num, &o.mul(&two, &o.pow(&den, &two))))
                };
                let den = |k: usize| o.add(&c[4 * k + 2], &o.mul(&c[4 * k + 3], x));
                let sq = |k: usize| o.pow(&o.sub(x, &c[4 * k + 1]), &two);
                if argindex == 1 {
                    // sum of s*(d1*(l - m)**2/den**3 + (m - l)/den**2)*g
                    let terms: Vec<Expr> = (0..3)
                        .map(|k| {
                            let (s, m, d1) = (&c[4 * k], &c[4 * k + 1], &c[4 * k + 3]);
                            let inner = o.add(
                                &o.div(&o.mul(d1, &sq(k)), &o.pow(&den(k), &o.int(3))),
                                &o.div(&o.sub(m, x), &o.pow(&den(k), &two)),
                            );
                            o.mul(&o.mul(s, &inner), &g(k))
                        })
                        .collect();
                    return Some(o.add(&o.add(&terms[0], &terms[1]), &terms[2]));
                }
                let (k, j) = ((argindex - 2) / 4, (argindex - 2) % 4);
                let s = &c[4 * k];
                match j {
                    0 => g(k),
                    // s*(l - m)/den**2*g
                    1 => o.mul(
                        &o.div(&o.mul(s, &o.sub(x, &c[4 * k + 1])), &o.pow(&den(k), &two)),
                        &g(k),
                    ),
                    // s*(l - m)**2/den**3*g
                    2 => o.mul(&o.div(&o.mul(s, &sq(k)), &o.pow(&den(k), &o.int(3))), &g(k)),
                    // s*l*(l - m)**2/den**3*g
                    _ => o.mul(
                        &o.div(&o.mul(&o.mul(s, x), &sq(k)), &o.pow(&den(k), &o.int(3))),
                        &g(k),
                    ),
                }
            }
            Curve::FiberForceVelocity => {
                let (c0, c1, c2) = (&a[1], &a[2], &a[3]);
                let lin = || o.add(&o.mul(c1, x), c2);
                let root = o.sqrt(&o.add(&o.pow(&o.ue(&lin()), &o.int(2)), &one));
                match argindex {
                    1 => o.div(&o.mul(c0, c1), &root),
                    2 => o.f(Func::Log, &o.add(&lin(), &root)),
                    3 => o.div(&o.mul(c0, x), &root),
                    4 => o.div(c0, &root),
                    5 => one,
                    _ => return None,
                }
            }
            Curve::FiberForceVelocityInverse => {
                let (c0, c1, c2, c3) = (&a[1], &a[2], &a[3], &a[4]);
                let arg = o.div(&o.sub(x, c3), c0);
                let ch = o.f(Func::Cosh, &arg);
                match argindex {
                    1 => o.div(&ch, &o.mul(c0, c1)),
                    2 => o.div(
                        &o.mul(&o.sub(c3, x), &ch),
                        &o.mul(&o.pow(c0, &o.int(2)), c1),
                    ),
                    3 => o.div(&o.sub(c2, &o.f(Func::Sinh, &arg)), &o.pow(c1, &o.int(2))),
                    4 => o.div(&o.int(-1), c1),
                    5 => o.div(&o.neg(&ch), &o.mul(c0, c1)),
                    _ => return None,
                }
            }
        })
    }
}
