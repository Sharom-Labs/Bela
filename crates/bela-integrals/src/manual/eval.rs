//! `Rule.eval()`: the antiderivative a rule describes.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};

use super::rules::{IKind, Kind, Rule};
use super::util::{is_func, is_trig};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ManualEvalContext {
    /// `rule.eval()`.
    fn manual_eval(&self, r: &Rule) -> Result<Expr>;
}

impl ManualEvalContext for crate::Context {
    fn manual_eval(&self, r: &Rule) -> Result<Expr> {
        let x = || r.variable().clone();
        let int = |n: i64| self.int(n);
        Ok(match &r.kind {
            Kind::Constant => self.mul_(vec![r.integrand().clone(), x()]),
            Kind::ConstantTimes {
                constant, substep, ..
            } => self.mul_(vec![constant.clone(), self.manual_eval(substep)?]),
            Kind::Power { base, exp } => {
                let e1 = self.add_(vec![exp.clone(), int(1)]);
                self.mpiecewise(vec![
                    (
                        self.div_(&self.pow_(base, &e1), &e1),
                        self.mne(exp, &int(-1))?,
                    ),
                    (self.mf(Func::Log, base), self.strue()),
                ])?
            }
            Kind::NestedPow { base, exp } => {
                let m = self.mul_(vec![base.clone(), r.integrand().clone()]);
                let e1 = self.add_(vec![exp.clone(), int(1)]);
                self.mpiecewise(vec![
                    (self.div_(&m, &e1), self.mne(exp, &int(-1))?),
                    (
                        self.mul_(vec![m.clone(), self.mf(Func::Log, base)]),
                        self.strue(),
                    ),
                ])?
            }
            Kind::Add { substeps } => self.add_(
                substeps
                    .iter()
                    .map(|s| self.manual_eval(s))
                    .collect::<Result<Vec<_>>>()?,
            ),
            Kind::U {
                u_var,
                u_func,
                substep,
            } => {
                let mut result = self.manual_eval(substep)?;
                if let Node::Pow(_) = u_func.node() {
                    let (base, e) = self.as_base_exp(u_func);
                    if e == int(-1) {
                        // avoid needless -log(1/x) from substitution
                        result = self.msubs(
                            &result,
                            &self.mf(Func::Log, u_var),
                            &self.neg_(&self.mf(Func::Log, &base)),
                        )?;
                    }
                }
                self.msubs(&result, u_var, u_func)?
            }
            Kind::Parts {
                u,
                v_step,
                second_step,
                ..
            } => {
                let second = second_step.as_ref().ok_or_else(|| {
                    Error::InvalidArgument("PartsRule without a second step".into())
                })?;
                let v = self.manual_eval(v_step)?;
                self.sub_(&self.mul_(vec![u.clone(), v]), &self.manual_eval(second)?)
            }
            Kind::CyclicParts {
                parts_rules,
                coefficient,
            } => {
                let mut result = vec![];
                let mut sign = 1;
                for rule in parts_rules {
                    let Kind::Parts { u, v_step, .. } = &rule.kind else {
                        unreachable!("CyclicPartsRule holds PartsRules")
                    };
                    result.push(self.mul_(vec![int(sign), u.clone(), self.manual_eval(v_step)?]));
                    sign = -sign;
                }
                self.div_(&self.add_(result), &self.sub_(&int(1), coefficient))
            }
            Kind::Sin => self.neg_(&self.mf(Func::Cos, &x())),
            Kind::Cos => self.mf(Func::Sin, &x()),
            Kind::SecTan => self.mf(Func::Sec, &x()),
            Kind::CscCot => self.neg_(&self.mf(Func::Csc, &x())),
            Kind::Sec2 => self.mf(Func::Tan, &x()),
            Kind::Csc2 => self.neg_(&self.mf(Func::Cot, &x())),
            Kind::Sinh => self.mf(Func::Cosh, &x()),
            Kind::Cosh => self.mf(Func::Sinh, &x()),
            Kind::Exp { base, .. } => self.div_(r.integrand(), &self.mf(Func::Log, base)),
            Kind::Reciprocal { base } => self.mf(Func::Log, base),
            Kind::Arcsin => self.mf(Func::Asin, &x()),
            Kind::Arcsinh => self.mf(Func::Asinh, &x()),
            Kind::ReciprocalSqrtQuadratic { a, b, c } => {
                let x = x();
                let q = self.add_(vec![
                    a.clone(),
                    self.mul_(vec![b.clone(), x.clone()]),
                    self.mul_(vec![c.clone(), self.pow_(&x, &int(2))]),
                ]);
                let arg = self.add_(vec![
                    self.mul_(vec![int(2), self.msqrt(c), self.msqrt(&q)]),
                    b.clone(),
                    self.mul_(vec![self.mul_(vec![int(2), c.clone()]), x]),
                ]);
                self.div_(&self.mf(Func::Log, &arg), &self.msqrt(c))
            }
            Kind::SqrtQuadraticDenom { a, b, c, coeffs } => {
                self.eval_sqrt_quadratic_denom(a, b, c, coeffs, &x())?
            }
            Kind::SqrtQuadratic { .. } => {
                let step = self
                    .sqrt_quadratic_rule(r.integrand(), &x(), false)?
                    .ok_or_else(|| Error::InvalidArgument("SqrtQuadraticRule".into()))?;
                self.manual_eval(&step)?
            }
            Kind::Alternative { alternatives } => self.manual_eval(&alternatives[0])?,
            Kind::DontKnow => self.mintegral(r.integrand(), &x())?,
            Kind::Derivative => {
                let d = r.integrand();
                let Node::Compound(Compound::Derivative, args) = d.node() else {
                    return Err(Error::InvalidArgument("DerivativeRule".into()));
                };
                let mut vc: Vec<(Expr, Expr)> = args[1..]
                    .iter()
                    .map(|t| (t.args()[0].clone(), t.args()[1].clone()))
                    .collect();
                let xv = x();
                if let Some(p) = vc.iter_mut().find(|(v, _)| *v == xv) {
                    p.1 = self.sub_(&p.1, &int(1));
                }
                self.derivative(&args[0], &vc, false)?
            }
            Kind::Rewrite { substep, .. } | Kind::CompleteSquare { substep, .. } => {
                self.manual_eval(substep)?
            }
            Kind::Piecewise { subfunctions } => {
                let mut pairs = vec![];
                for (s, c) in subfunctions {
                    pairs.push((self.manual_eval(s)?, c.clone()));
                }
                self.mpiecewise(pairs)?
            }
            Kind::Heaviside {
                harg,
                ibnd,
                substep,
            } => {
                let result = self.manual_eval(substep)?;
                let at = self.msubs(&result, &x(), ibnd)?;
                self.mul_(vec![self.mheaviside(harg), self.sub_(&result, &at)])
            }
            Kind::DiracDelta { n, a, b } => {
                let arg = self.add_(vec![a.clone(), self.mul_(vec![b.clone(), x()])]);
                if n.is_zero() {
                    self.div_(&self.mheaviside(&arg), b)
                } else {
                    let d = self.func_(Func::DiracDelta, vec![arg, self.sub_(n, &int(1))]);
                    self.div_(&d, b)
                }
            }
            Kind::TrigSubstitution {
                theta,
                func,
                substep,
                restriction,
                ..
            } => match self.eval_trig_substitution(theta, func, substep, restriction, &x())? {
                Some(value) => value,
                None => self.mintegral(r.integrand(), &x())?,
            },
            Kind::Arctan { a, b, c } => {
                let cb = self.msqrt(&self.div_(c, b));
                self.mul_(vec![
                    self.div_(&self.div_(a, b), &cb),
                    self.mf(Func::Atan, &self.div_(&x(), &cb)),
                ])
            }
            Kind::Jacobi { n, a, b } => {
                let x = x();
                let nab = self.add_(vec![n.clone(), a.clone(), b.clone()]);
                let j = self.func_(
                    Func::Jacobi,
                    vec![
                        self.add_(vec![n.clone(), int(1)]),
                        self.sub_(a, &int(1)),
                        self.sub_(b, &int(1)),
                        x.clone(),
                    ],
                );
                let quad = self.add_(vec![
                    self.div_(
                        &self.mul_(vec![
                            self.add_(vec![a.clone(), b.clone(), int(2)]),
                            self.pow_(&x, &int(2)),
                        ]),
                        &int(4),
                    ),
                    self.div_(&self.mul_(vec![self.sub_(a, b), x.clone()]), &int(2)),
                ]);
                self.mpiecewise(vec![
                    (
                        self.div_(&self.mul_(vec![int(2), j]), &nab),
                        self.mne(&nab, &int(0))?,
                    ),
                    (x, self.meq(n, &int(0))?),
                    (quad, self.meq(n, &int(1))?),
                ])?
            }
            Kind::Gegenbauer { n, a } => {
                let x = x();
                let n1 = self.add_(vec![n.clone(), int(1)]);
                let g = self.func_(
                    Func::Gegenbauer,
                    vec![n1.clone(), self.sub_(a, &int(1)), x.clone()],
                );
                self.mpiecewise(vec![
                    (
                        self.div_(&g, &self.mul_(vec![int(2), self.sub_(a, &int(1))])),
                        self.mne(a, &int(1))?,
                    ),
                    (
                        self.div_(&self.func_(Func::ChebyshevT, vec![n1.clone(), x]), &n1),
                        self.mne(n, &int(-1))?,
                    ),
                    (int(0), self.strue()),
                ])?
            }
            Kind::ChebyshevT { n } => {
                let x = x();
                let n1 = self.add_(vec![n.clone(), int(1)]);
                let nm = self.sub_(n, &int(1));
                let t1 = self.div_(
                    &self.func_(Func::ChebyshevT, vec![n1.clone(), x.clone()]),
                    &n1,
                );
                let t2 = self.div_(
                    &self.func_(Func::ChebyshevT, vec![nm.clone(), x.clone()]),
                    &nm,
                );
                self.mpiecewise(vec![
                    (
                        self.div_(&self.sub_(&t1, &t2), &int(2)),
                        self.mne(&self.mf(Func::Abs, n), &int(1))?,
                    ),
                    (self.div_(&self.pow_(&x, &int(2)), &int(2)), self.strue()),
                ])?
            }
            Kind::ChebyshevU { n } => {
                let n1 = self.add_(vec![n.clone(), int(1)]);
                self.mpiecewise(vec![
                    (
                        self.div_(&self.func_(Func::ChebyshevT, vec![n1.clone(), x()]), &n1),
                        self.mne(n, &int(-1))?,
                    ),
                    (int(0), self.strue()),
                ])?
            }
            Kind::Legendre { n } => {
                let l1 = self.func_(
                    Func::Legendre,
                    vec![self.add_(vec![n.clone(), int(1)]), x()],
                );
                let l2 = self.func_(Func::Legendre, vec![self.sub_(n, &int(1)), x()]);
                self.div_(
                    &self.sub_(&l1, &l2),
                    &self.add_(vec![self.mul_(vec![int(2), n.clone()]), int(1)]),
                )
            }
            Kind::Hermite { n } => {
                let n1 = self.add_(vec![n.clone(), int(1)]);
                self.div_(
                    &self.func_(Func::Hermite, vec![n1.clone(), x()]),
                    &self.mul_(vec![int(2), n1]),
                )
            }
            Kind::Laguerre { n } => self.sub_(
                &self.func_(Func::Laguerre, vec![n.clone(), x()]),
                &self.func_(
                    Func::Laguerre,
                    vec![self.add_(vec![n.clone(), int(1)]), x()],
                ),
            ),
            Kind::AssocLaguerre { n, a } => self.neg_(&self.func_(
                Func::AssocLaguerre,
                vec![
                    self.add_(vec![n.clone(), int(1)]),
                    self.sub_(a, &int(1)),
                    x(),
                ],
            )),
            Kind::I { which, a, b } => {
                let ax = self.mul_(vec![a.clone(), x()]);
                let f = |g: Func| self.mf(g, &ax);
                match which {
                    IKind::Ci => self.sub_(
                        &self.mul_(vec![self.mf(Func::Cos, b), f(Func::Ci)]),
                        &self.mul_(vec![self.mf(Func::Sin, b), f(Func::Si)]),
                    ),
                    IKind::Chi => self.add_(vec![
                        self.mul_(vec![self.mf(Func::Cosh, b), f(Func::Chi)]),
                        self.mul_(vec![self.mf(Func::Sinh, b), f(Func::Shi)]),
                    ]),
                    IKind::Ei => self.mul_(vec![self.mf(Func::Exp, b), f(Func::Ei)]),
                    IKind::Si => self.add_(vec![
                        self.mul_(vec![self.mf(Func::Sin, b), f(Func::Ci)]),
                        self.mul_(vec![self.mf(Func::Cos, b), f(Func::Si)]),
                    ]),
                    IKind::Shi => self.add_(vec![
                        self.mul_(vec![self.mf(Func::Sinh, b), f(Func::Chi)]),
                        self.mul_(vec![self.mf(Func::Cosh, b), f(Func::Shi)]),
                    ]),
                    IKind::Li => self.div_(
                        &self.mf(Func::LogIntegral, &self.add_(vec![ax.clone(), b.clone()])),
                        a,
                    ),
                }
            }
            Kind::Erf { a, b, c } => self.mi_eval_erf(a, b, c, &x())?,
            Kind::FresnelC { a, b, c } => self.mi_eval_fresnel(a, b, c, &x(), true),
            Kind::FresnelS { a, b, c } => self.mi_eval_fresnel(a, b, c, &x(), false),
            Kind::Polylog { a, b } => self.func_(
                Func::Polylog,
                vec![
                    self.add_(vec![b.clone(), int(1)]),
                    self.mul_(vec![a.clone(), x()]),
                ],
            ),
            Kind::UpperGamma { a, e } => {
                let x = x();
                let max = self.neg_(&self.mul_(vec![a.clone(), x.clone()]));
                self.div_(
                    &self.mul_(vec![
                        self.pow_(&x, e),
                        self.pow_(&max, &self.neg_(e)),
                        self.func_(
                            Func::Uppergamma,
                            vec![self.add_(vec![e.clone(), int(1)]), max],
                        ),
                    ]),
                    a,
                )
            }
            // elliptic_f(x, d/a)/sqrt(a)
            Kind::EllipticF { a, d } => self.div_(
                &self.func_(Func::EllipticF, vec![x(), self.div_(d, a)]),
                &self.msqrt(a),
            ),
            // elliptic_e(x, d/a)*sqrt(a)
            Kind::EllipticE { a, d } => self.mul_(vec![
                self.func_(Func::EllipticE, vec![x(), self.div_(d, a)]),
                self.msqrt(a),
            ]),
        })
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualEvalContextInternal {
    /// `ErfRule.eval`.
    fn mi_eval_erf(&self, a: &Expr, b: &Expr, c: &Expr, x: &Expr) -> Result<Expr>;
    /// `FresnelCRule.eval` (`cosine`) and `FresnelSRule.eval`.
    fn mi_eval_fresnel(&self, a: &Expr, b: &Expr, c: &Expr, x: &Expr, cosine: bool) -> Expr;
    /// `SqrtQuadraticDenomRule.eval`: `poly(x)/sqrt(a+b*x+c*x**2)` by the
    /// recursion `I_n = A*x**(n-1)*sqrt(...) - B*I_{n-1} - C*I_{n-2}`.
    fn eval_sqrt_quadratic_denom(
        &self,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        coeffs: &[Expr],
        x: &Expr,
    ) -> Result<Expr>;
    /// `TrigSubstitutionRule.eval`; None where the substitution can't be undone
    /// (SymPy has an assertion there).
    fn eval_trig_substitution(
        &self,
        theta: &Expr,
        func: &Expr,
        substep: &Rule,
        restriction: &Expr,
        x: &Expr,
    ) -> Result<Option<Expr>>;
}

impl ManualEvalContextInternal for crate::Context {
    fn mi_eval_erf(&self, a: &Expr, b: &Expr, c: &Expr, x: &Expr) -> Result<Expr> {
        let int = |n: i64| self.int(n);
        let pi = self.special(Special::Pi);
        // exp(c - b**2/(4*a))
        let ex = self.mf(
            Func::Exp,
            &self.sub_(
                c,
                &self.div_(&self.pow_(b, &int(2)), &self.mul_(vec![int(4), a.clone()])),
            ),
        );
        let erfi_part = || {
            let arg = self.div_(
                &self.add_(vec![
                    self.mul_(vec![self.mul_(vec![int(2), a.clone()]), x.clone()]),
                    b.clone(),
                ]),
                &self.mul_(vec![int(2), self.msqrt(a)]),
            );
            self.mul_(vec![
                self.div_(&self.div_(&self.msqrt(&pi), &self.msqrt(a)), &int(2)),
                ex.clone(),
                self.mf(Func::Erfi, &arg),
            ])
        };
        if ask(a, Fact::ExtendedReal) == Some(true) {
            let na = self.neg_(a);
            let arg = self.div_(
                &self.sub_(
                    &self.mul_(vec![self.mul_(vec![int(-2), a.clone()]), x.clone()]),
                    b,
                ),
                &self.mul_(vec![int(2), self.msqrt(&na)]),
            );
            let erf_part = self.mul_(vec![
                self.div_(&self.div_(&self.msqrt(&pi), &self.msqrt(&na)), &int(2)),
                ex.clone(),
                self.mf(Func::Erf, &arg),
            ]);
            return self.mpiecewise(vec![
                (erf_part, self.mlt(a, &int(0))?),
                (erfi_part(), self.strue()),
            ]);
        }
        Ok(erfi_part())
    }
    fn mi_eval_fresnel(&self, a: &Expr, b: &Expr, c: &Expr, x: &Expr, cosine: bool) -> Expr {
        let int = |n: i64| self.int(n);
        let pi = self.special(Special::Pi);
        let a2 = self.mul_(vec![int(2), a.clone()]);
        let arg = self.div_(
            &self.add_(vec![self.mul_(vec![a2.clone(), x.clone()]), b.clone()]),
            &self.msqrt(&self.mul_(vec![a2.clone(), pi.clone()])),
        );
        let phase = self.sub_(
            &self.div_(&self.pow_(b, &int(2)), &self.mul_(vec![int(4), a.clone()])),
            c,
        );
        let (cp, sp) = (self.mf(Func::Cos, &phase), self.mf(Func::Sin, &phase));
        let (fc, fs) = (self.mf(Func::Fresnelc, &arg), self.mf(Func::Fresnels, &arg));
        let pre = self.div_(&self.msqrt(&pi), &self.msqrt(&a2));
        let inner = if cosine {
            self.add_(vec![self.mul_(vec![cp, fc]), self.mul_(vec![sp, fs])])
        } else {
            self.sub_(&self.mul_(vec![cp, fs]), &self.mul_(vec![sp, fc]))
        };
        self.mul_(vec![pre, inner])
    }
    fn eval_sqrt_quadratic_denom(
        &self,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        coeffs: &[Expr],
        x: &Expr,
    ) -> Result<Expr> {
        let int = |n: i64| self.int(n);
        let mut coeffs = coeffs.to_vec();
        let mut result_coeffs = vec![];
        let len = coeffs.len();
        for i in 0..len.saturating_sub(2) {
            let n = (len - 1 - i) as i64;
            let coeff = self.div_(&coeffs[i], &self.mul_(vec![c.clone(), int(n)]));
            result_coeffs.push(coeff.clone());
            // coeffs[i+1] -= (2*n-1)*b/2*coeff
            let t1 = self.mul_(vec![
                self.div_(&self.mul_(vec![int(2 * n - 1), b.clone()]), &int(2)),
                coeff.clone(),
            ]);
            coeffs[i + 1] = self.sub_(&coeffs[i + 1], &t1);
            let t2 = self.mul_(vec![int(n - 1), a.clone(), coeff]);
            coeffs[i + 2] = self.sub_(&coeffs[i + 2], &t2);
        }
        let (d, e) = (coeffs[len - 1].clone(), coeffs[len - 2].clone());
        let s = self.msqrt(&self.add_(vec![
            a.clone(),
            self.mul_(vec![b.clone(), x.clone()]),
            self.mul_(vec![c.clone(), self.pow_(x, &int(2))]),
        ]));
        let constant = self.sub_(
            &d,
            &self.div_(
                &self.mul_(vec![b.clone(), e.clone()]),
                &self.mul_(vec![int(2), c.clone()]),
            ),
        );
        let i0 = if constant.is_zero() {
            int(0)
        } else {
            let step = self
                .inverse_trig_rule(&self.div_(&int(1), &s), x, false)?
                .ok_or_else(|| Error::InvalidArgument("inverse_trig_rule".into()))?;
            self.mul_(vec![constant, self.manual_eval(&step)?])
        };
        let mut terms: Vec<Expr> = result_coeffs
            .iter()
            .enumerate()
            .map(|(i, rc)| {
                self.mul_(vec![
                    rc.clone(),
                    self.pow_(x, &int((coeffs.len() - 2 - i) as i64)),
                ])
            })
            .collect();
        terms.push(self.div_(&e, c));
        Ok(self.add_(vec![self.mul_(vec![self.add_(terms), s]), i0]))
    }
    fn eval_trig_substitution(
        &self,
        theta: &Expr,
        func: &Expr,
        substep: &Rule,
        restriction: &Expr,
        x: &Expr,
    ) -> Result<Option<Expr>> {
        let int = |n: i64| self.int(n);
        let one = int(1);
        let mut func = func.clone();
        func = self.msubs(
            &func,
            &self.mf(Func::Sec, theta),
            &self.div_(&one, &self.mf(Func::Cos, theta)),
        )?;
        func = self.msubs(
            &func,
            &self.mf(Func::Csc, theta),
            &self.div_(&one, &self.mf(Func::Sin, theta)),
        )?;
        func = self.msubs(
            &func,
            &self.mf(Func::Cot, theta),
            &self.div_(&one, &self.mf(Func::Tan, theta)),
        )?;
        let mut trig: Vec<Expr> = vec![];
        for n in crate::traverse::post_order(std::slice::from_ref(&func)) {
            if is_trig(&n) && !trig.contains(&n) {
                trig.push(n);
            }
        }
        if trig.len() != 1 {
            return Ok(None);
        }
        let tf = trig.pop().unwrap();
        // `relation = solve(x - func, trig_function)`, of one solution.
        let relation = bela_solvers::ode_helpers::solve_list(
            self,
            &self.sub_(x, &func),
            &tf,
            Default::default(),
        )?;
        let Ok([relation]) = <[Expr; 1]>::try_from(relation) else {
            return Ok(None);
        };
        let (numer, denom) = self.fraction(&relation, false);
        let sq = |e: &Expr| self.msqrt(e);
        let p2 = |e: &Expr| self.pow_(e, &int(2));
        let (opposite, adjacent, hypotenuse, inverse) = if is_func(&tf, Func::Sin) {
            (
                numer.clone(),
                sq(&self.sub_(&p2(&denom), &p2(&numer))),
                denom.clone(),
                self.mf(Func::Asin, &relation),
            )
        } else if is_func(&tf, Func::Cos) {
            (
                sq(&self.sub_(&p2(&denom), &p2(&numer))),
                numer.clone(),
                denom.clone(),
                self.mf(Func::Acos, &relation),
            )
        } else {
            (
                numer.clone(),
                denom.clone(),
                sq(&self.add_(vec![p2(&denom), p2(&numer)])),
                self.mf(Func::Atan, &relation),
            )
        };
        let substitution = vec![
            (self.mf(Func::Sin, theta), self.div_(&opposite, &hypotenuse)),
            (self.mf(Func::Cos, theta), self.div_(&adjacent, &hypotenuse)),
            (self.mf(Func::Tan, theta), self.div_(&opposite, &adjacent)),
            (theta.clone(), inverse),
        ];
        let ev = self.manual_eval(substep)?;
        let ev = self.msubs_seq(&ev, &substitution)?;
        let ev = self.trigsimp(&ev, "matching", false)?;
        self.mpiecewise(vec![(ev, restriction.clone())]).map(Some)
    }
}
