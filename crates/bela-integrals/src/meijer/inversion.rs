//! `meijerint_inversion`: the inverse Laplace transform by the inversion
//! integral of a Meijer G-function (`_rewrite_inversion`,
//! `_check_antecedents_inversion`, `_int_inversion`, `_inflate_fox_h`).
//!
//! Ported from SymPy 1.14 (`sympy/integrals/meijerint.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::G;
use super::conditions::my_unpolarify;
use super::rewrite::{COEFF_EXP_ERROR, get_coeff_exp, inflate};
use crate::assume::Fact;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::{Error, Result};
use bela_solvers::ode_helpers as u;

fn coeff_exp_error(e: &Error) -> bool {
    matches!(e, Error::InvalidArgument(m) if m.starts_with(COEFF_EXP_ERROR))
}

/// `bool(rel)`: a `TypeError` unless the relational evaluated.
fn truth(e: &Expr) -> Result<bool> {
    if u::is_true(e) {
        Ok(true)
    } else if u::is_false(e) {
        Ok(false)
    } else {
        Err(Error::RelationalTruth(e.clone()))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerInversionContext {
    /// `meijerint_inversion(f, x, t)`: the result, or `None`.
    fn meijerint_inversion(&self, f: &Expr, x: &Expr, t_: &Expr) -> Result<Option<Expr>>;
}

impl MeijerInversionContext for crate::Context {
    fn meijerint_inversion(&self, f: &Expr, x: &Expr, t_: &Expr) -> Result<Option<Expr>> {
        let f_ = f.clone();
        let t = self.dummy(Some("t"), &[(Fact::Polar, true)], None)?;
        let mut f = self.subs(f, t_, &t)?;
        if !super::mellin::is_analytic(self, &f, x) {
            return Ok(None);
        }
        let mut shift = self.zero();
        let args = match f.node() {
            Node::Mul(_) => Some(u::args(&f)),
            Node::Func(Func::Exp, _) => Some(vec![f.clone()]),
            _ => None,
        };
        if let Some(mut args) = args
            && !args.is_empty()
        {
            let mut newargs = vec![];
            let mut exponentials = vec![];
            while let Some(arg) = args.pop() {
                if let Node::Func(Func::Exp, ea) = arg.node() {
                    let arg2 = self.expand(&arg)?;
                    if matches!(arg2.node(), Node::Mul(_)) {
                        args.extend(u::args(&arg2));
                        continue;
                    }
                    match get_coeff_exp(self, &ea[0], x) {
                        Ok((a, b)) if b.is_one() => exponentials.push(a),
                        Ok(_) => newargs.push(arg),
                        Err(e) if coeff_exp_error(&e) => newargs.push(arg),
                        Err(e) => return Err(e),
                    }
                } else if let Node::Pow([base, ex]) = arg.node() {
                    let arg2 = self.expand(&arg)?;
                    if matches!(arg2.node(), Node::Mul(_)) {
                        args.extend(u::args(&arg2));
                        continue;
                    }
                    if !self.free_symbols(base).contains(x) {
                        match get_coeff_exp(self, ex, x) {
                            Ok((a, b)) if b.is_one() => {
                                exponentials.push(self.mul_(vec![a, u::log(self, base)?]))
                            }
                            Ok(_) => {}
                            Err(e) if coeff_exp_error(&e) => {}
                            Err(e) => return Err(e),
                        }
                    }
                    newargs.push(arg);
                } else {
                    newargs.push(arg);
                }
            }
            shift = self.add_(exponentials);
            f = self.mul_(newargs);
        }

        if !self.free_symbols(&f).contains(x) {
            let im_shift = self.func(Func::Im, std::slice::from_ref(&shift))?;
            let cond = self.mi_rel(Compound::Equality, &im_shift, &self.zero())?;
            if u::is_false(&cond) {
                return Ok(None);
            }
            let res = self.mul_(vec![
                f.clone(),
                self.func(Func::DiracDelta, &[self.add_(vec![t.clone(), shift])])?,
            ]);
            return Ok(Some(
                self.piecewise(vec![(self.subs(&res, &t, t_)?, cond)], true),
            ));
        }

        let Some(gs) = self.meijer_rewrite1(&f, x)? else {
            return Ok(None);
        };
        let mut cond = gs.rewrite.condition.clone();
        let mut res = self.zero();
        for term in &gs.rewrite.terms {
            let (c, g) = self.rewrite_inversion(
                &self.mul_(vec![gs.coefficient.clone(), term.coefficient.clone()]),
                &self.mul_(vec![gs.power.clone(), self.pow_(x, &term.exponent)]),
                &term.g,
                x,
            )?;
            res = self.add_(vec![
                res,
                self.mul_(vec![c, self.int_inversion(&g, x, &t)?]),
            ]);
            cond = self.and_or(true, vec![cond, self.check_antecedents_inversion(&g, x)?])?;
            if u::is_false(&cond) {
                break;
            }
        }
        let cond = my_unpolarify(self, &cond)?;
        if u::is_false(&cond) {
            return Ok(None);
        }
        let mut res = my_unpolarify(self, &self.hyperexpand(&res)?)?;
        if !u::has_func(&res, Func::Heaviside) {
            res = self.mul_(vec![res, self.heaviside1(&t)?]);
        }
        let tshift = self.add_(vec![t.clone(), shift]);
        let res = self.subs(&res, &t, &tshift)?;
        let cond = self.subs(&cond, &t, &tshift)?;
        let ilt = self.inverse_laplace_unevaluated(&self.subs(&f_, &t, t_)?, x, t_, None)?;
        Ok(Some(self.piecewise(
            vec![
                (self.subs(&res, &t, t_)?, cond),
                (ilt, self.special(Special::True)),
            ],
            true,
        )))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerInversionContextInternal {
    fn mi_rel(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `_inflate_fox_h(g, a)`.
    fn inflate_fox_h(&self, g: &G, a: &Expr) -> Result<(Expr, G)>;
    /// `_rewrite_inversion(fac, po, g, x)`: absorb `po == x**s` into `g`.
    fn rewrite_inversion(&self, fac: &Expr, po: &Expr, g: &G, x: &Expr) -> Result<(Expr, G)>;
    /// `_int_inversion(g, x, t)`.
    fn int_inversion(&self, g: &G, x: &Expr, t: &Expr) -> Result<Expr>;
    /// `statement_half(a, b, c, z, plus)` of `_check_antecedents_inversion`.
    fn inversion_statement_half(
        &self,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        z: &Expr,
        x: &Expr,
        plus: bool,
    ) -> Result<Expr>;
    /// `statement(a, b, c, z)`: a convergence statement for
    /// `z**a * exp(b*z**c)`.
    fn inversion_statement(&self, a: &Expr, b: &Expr, c: &Expr, z: &Expr, x: &Expr)
    -> Result<Expr>;
    /// `_check_antecedents_inversion(g, x)`.
    fn check_antecedents_inversion(&self, g: &G, x: &Expr) -> Result<Expr>;
}

impl MeijerInversionContextInternal for crate::Context {
    fn mi_rel(&self, k: Compound, a: &Expr, b: &Expr) -> Result<Expr> {
        self.relational(k, a, b)
    }
    fn inflate_fox_h(&self, g: &G, a: &Expr) -> Result<(Expr, G)> {
        if truth(&self.mi_rel(Compound::StrictLessThan, a, &self.zero())?)? {
            return self.inflate_fox_h(&g.flip(self), &self.neg_(a));
        }
        let (p, q) = match a.as_number() {
            Some(crate::number::Number::Integer(i)) => (i.to_i64(), Some(1)),
            Some(crate::number::Number::Rational(r)) => (r.numer().to_i64(), r.denom().to_i64()),
            _ => (None, None),
        };
        let (Some(p), Some(q)) = (p, q) else {
            return Err(Error::Unsupported(format!("_inflate_fox_h with a = {a}")));
        };
        let (d, g) = inflate(self, g, q);
        let pe = self.int(p);
        let pi = self.special(Special::Pi);
        let d = self.div_(
            &d,
            &self.mul_(vec![
                self.pow_(
                    &self.mul_(vec![self.int(2), pi]),
                    &self.div_(&self.sub_(&self.one(), &pe), &self.int(2)),
                ),
                self.pow_(&pe, &self.mj_rat(-1, 2)),
            ]),
        );
        let z = self.div_(&g.argument, &self.pow_(&pe, &pe));
        let mut bq = g.bq.clone();
        bq.extend((0..p).map(|n| self.div_(&self.int(n + 1), &pe)));
        Ok((
            d,
            G {
                an: g.an,
                ap: g.ap,
                bm: g.bm,
                bq,
                argument: z,
            },
        ))
    }
    fn rewrite_inversion(&self, fac: &Expr, po: &Expr, g: &G, x: &Expr) -> Result<(Expr, G)> {
        let (_, s) = get_coeff_exp(self, po, x)?;
        let (a, b) = get_coeff_exp(self, &g.argument, x)?;
        let sb = self.div_(&s, &b);
        let tr = |l: &[Expr]| {
            l.iter()
                .map(|t| self.add_(vec![t.clone(), sb.clone()]))
                .collect()
        };
        let c = self.powdenest_opts(&self.div_(fac, &self.pow_(&a, &sb)), false, true)?;
        Ok((
            c,
            G {
                an: tr(&g.an),
                ap: tr(&g.ap),
                bm: tr(&g.bm),
                bq: tr(&g.bq),
                argument: g.argument.clone(),
            },
        ))
    }
    fn int_inversion(&self, g: &G, x: &Expr, t: &Expr) -> Result<Expr> {
        let (b, a) = get_coeff_exp(self, &g.argument, x)?;
        let g2 = G {
            argument: self.div_(&b, &self.pow_(t, &a)),
            ..g.clone()
        };
        let (c, g) = self.inflate_fox_h(&g2, &self.neg_(&a))?;
        Ok(self.mul_(vec![self.div_(&c, t), g.expr(self)?]))
    }
    fn inversion_statement_half(
        &self,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        z: &Expr,
        x: &Expr,
        plus: bool,
    ) -> Result<Expr> {
        let (coeff, exponent) = get_coeff_exp(self, z, x)?;
        let a = self.mul_(vec![a.clone(), exponent.clone()]);
        let b = self.mul_(vec![b.clone(), self.pow_(&coeff, c)]);
        let c = self.mul_(vec![c.clone(), exponent]);
        let re = |e: &Expr| self.func(Func::Re, std::slice::from_ref(e));
        let im = |e: &Expr| self.func(Func::Im, std::slice::from_ref(e));
        let i = self.special(Special::ImaginaryUnit);
        let pi = self.special(Special::Pi);
        let sign = if plus { 1 } else { -1 };
        let w = self.mul_(vec![
            b.clone(),
            u::exp(
                self,
                &self.div_(
                    &self.mul_(vec![self.int(sign), i, re(&c)?, pi]),
                    &self.int(2),
                ),
            )?,
        ]);
        let zero = self.zero();
        let m1 = self.int(-1);
        let and = |v: Vec<Expr>| self.and_or(true, v);
        let conds = vec![
            and(vec![
                self.and_or(
                    false,
                    vec![
                        self.mi_rel(Compound::Equality, &b, &zero)?,
                        self.mi_rel(Compound::LessThan, &re(&c)?, &zero)?,
                    ],
                )?,
                self.mi_rel(Compound::LessThan, &re(&a)?, &m1)?,
            ])?,
            and(vec![
                self.mi_rel(Compound::Unequality, &b, &zero)?,
                self.mi_rel(Compound::Equality, &im(&c)?, &zero)?,
                self.mi_rel(Compound::StrictGreaterThan, &re(&c)?, &zero)?,
                self.mi_rel(Compound::StrictLessThan, &re(&w)?, &zero)?,
            ])?,
            and(vec![
                self.mi_rel(Compound::Unequality, &b, &zero)?,
                self.mi_rel(Compound::Equality, &im(&c)?, &zero)?,
                self.mi_rel(Compound::StrictGreaterThan, &re(&c)?, &zero)?,
                self.mi_rel(Compound::LessThan, &re(&w)?, &zero)?,
                self.mi_rel(Compound::LessThan, &re(&a)?, &m1)?,
            ])?,
        ];
        self.and_or(false, conds)
    }
    fn inversion_statement(
        &self,
        a: &Expr,
        b: &Expr,
        c: &Expr,
        z: &Expr,
        x: &Expr,
    ) -> Result<Expr> {
        self.and_or(
            true,
            vec![
                self.inversion_statement_half(a, b, c, z, x, true)?,
                self.inversion_statement_half(a, b, c, z, x, false)?,
            ],
        )
    }
    fn check_antecedents_inversion(&self, g: &G, x: &Expr) -> Result<Expr> {
        let z = &g.argument;
        let (_, e) = get_coeff_exp(self, z, x)?;
        if truth(&self.mi_rel(Compound::StrictLessThan, &e, &self.zero())?)? {
            return self.check_antecedents_inversion(&g.flip(self), x);
        }
        let int = |v: usize| self.int(v as i64);
        let (m, n) = (int(g.bm.len()), int(g.an.len()));
        let (p, q) = (int(g.an.len() + g.ap.len()), int(g.bm.len() + g.bq.len()));
        let tau = self.sub_(&self.add_(vec![m.clone(), n.clone()]), &p);
        let nu = self.sub_(&self.sub_(&q, &m), &n);
        let rho = self.div_(&self.sub_(&tau, &nu), &self.int(2));
        let sigma = self.sub_(&q, &p);
        let epsilon = if sigma.is_one() {
            self.mj_rat(1, 2)
        } else if truth(&self.mi_rel(Compound::StrictGreaterThan, &sigma, &self.one())?)? {
            self.one()
        } else {
            self.special(Special::NaN)
        };
        let all_a: Vec<Expr> = g.an.iter().chain(&g.ap).cloned().collect();
        let all_b: Vec<Expr> = g.bm.iter().chain(&g.bq).cloned().collect();
        let theta = self.div_(
            &self.add_(vec![
                self.div_(&self.sub_(&self.one(), &sigma), &self.int(2)),
                self.add_(all_b),
                self.neg_(&self.add_(all_a)),
            ]),
            &sigma,
        );
        let delta = self.mj_rat(g.delta2(), 2);
        let ge = |a: &Expr, b: &Expr| self.mi_rel(Compound::GreaterThan, a, b);
        let gt = |a: &Expr, b: &Expr| self.mi_rel(Compound::StrictGreaterThan, a, b);
        let le = |a: &Expr, b: &Expr| self.mi_rel(Compound::LessThan, a, b);
        let lt = |a: &Expr, b: &Expr| self.mi_rel(Compound::StrictLessThan, a, b);
        let pi = self.special(Special::Pi);
        let pi2 = self.div_(&pi, &self.int(2));
        let one = self.one();

        // First check if the computation is valid.
        let valid = truth(&ge(&delta, &self.div_(&e, &self.int(2)))?)?
            || (truth(&ge(&p, &one)?)? && truth(&ge(&p, &q)?)?);
        if !valid {
            return Ok(self.special(Special::False));
        }
        // Test "condition A"
        for a in &g.an {
            for b in &g.bm {
                let d = self.sub_(a, b);
                // `a > b` itself is undecided for equal but complex parameters.
                if crate::assume::ask(&d, Fact::Integer) == Some(true)
                    && crate::assume::ask(&d, Fact::Nonpositive) != Some(true)
                {
                    return Ok(self.special(Special::False));
                }
            }
        }
        let zero = self.zero();
        let e_of = |z: &Expr| -> Result<Expr> {
            let mut v = vec![];
            for a in &g.an {
                v.push(self.inversion_statement(&self.sub_(a, &one), &zero, &zero, z, x)?);
            }
            self.and_or(true, v)
        };
        if truth(&ge(&p, &q)?)? {
            return e_of(z);
        }
        let msig = self.neg_(&sigma);
        let isig = self.div_(&one, &sigma);
        let h = |z: &Expr| self.inversion_statement(&theta, &msig, &isig, z, x);
        let hp = |z: &Expr| self.inversion_statement_half(&theta, &msig, &isig, z, x, true);
        let hm = |z: &Expr| self.inversion_statement_half(&theta, &msig, &isig, z, x, false);
        let i = self.special(Special::ImaginaryUnit);
        let zexp = |k: Expr| -> Result<Expr> {
            Ok(self.mul_(vec![
                z.clone(),
                u::exp(self, &self.mul_(vec![i.clone(), pi.clone(), k]))?,
            ]))
        };
        let and = |v: Vec<Expr>| self.and_or(true, v);
        let eq = |a: &Expr, b: &Expr| -> Expr { self.boolean(a == b) };
        let delta_pos = gt(&delta, &zero)?;
        let mut conds = vec![];
        // Theorem 1 -- p < q from test above
        conds.push(and(vec![
            le(&one, &n)?,
            le(&one, &m)?,
            ge(
                &self.sub_(&self.mul_(vec![rho.clone(), pi.clone()]), &delta),
                &pi2,
            )?,
            delta_pos.clone(),
            e_of(&zexp(self.add_(vec![nu.clone(), one.clone()]))?)?,
        ])?);
        // Theorem 2, statements (2) and (3)
        let qm = self.sub_(&q, &m);
        conds.push(and(vec![
            le(&self.add_(vec![p.clone(), one.clone()]), &m)?,
            le(&self.add_(vec![m.clone(), one.clone()]), &q)?,
            delta_pos.clone(),
            lt(&delta, &pi2)?,
            eq(&n, &zero),
            ge(
                &self.sub_(
                    &self.mul_(vec![
                        self.add_(vec![self.sub_(&m, &p), one.clone()]),
                        pi.clone(),
                    ]),
                    &delta,
                ),
                &pi2,
            )?,
            hp(&zexp(qm.clone())?)?,
            hm(&zexp(self.neg_(&qm))?)?,
        ])?);
        // Theorem 2, statement (5) -- p < q from test above
        conds.push(and(vec![
            eq(&m, &q),
            eq(&n, &zero),
            delta_pos.clone(),
            ge(
                &self.sub_(
                    &self.mul_(vec![
                        self.add_(vec![sigma.clone(), epsilon.clone()]),
                        pi.clone(),
                    ]),
                    &delta,
                ),
                &pi2,
            )?,
            h(z)?,
        ])?);
        // Theorem 3, statements (6) and (7)
        let mn = self.add_(vec![m.clone(), n.clone()]);
        conds.push(and(vec![
            self.and_or(
                false,
                vec![
                    and(vec![
                        le(&p, &self.sub_(&q, &self.int(2)))?,
                        le(&one, &tau)?,
                        le(&tau, &self.div_(&sigma, &self.int(2)))?,
                    ])?,
                    and(vec![
                        le(&self.add_(vec![p.clone(), one.clone()]), &mn)?,
                        le(
                            &mn,
                            &self.div_(&self.add_(vec![p.clone(), q.clone()]), &self.int(2)),
                        )?,
                    ])?,
                ],
            )?,
            delta_pos.clone(),
            lt(&delta, &pi2)?,
            ge(
                &self.sub_(
                    &self.mul_(vec![self.add_(vec![tau.clone(), one.clone()]), pi.clone()]),
                    &delta,
                ),
                &pi2,
            )?,
            hp(&zexp(nu.clone())?)?,
            hm(&zexp(self.neg_(&nu))?)?,
        ])?);
        // Theorem 4, statements (10) and (11) -- p < q from test above
        conds.push(and(vec![
            le(&one, &m)?,
            gt(&rho, &zero)?,
            delta_pos,
            lt(
                &self.add_(vec![delta.clone(), self.mul_(vec![rho, pi.clone()])]),
                &pi2,
            )?,
            ge(
                &self.sub_(
                    &self.mul_(vec![self.add_(vec![tau, epsilon]), pi.clone()]),
                    &delta,
                ),
                &pi2,
            )?,
            hp(&zexp(nu.clone())?)?,
            hm(&zexp(self.neg_(&nu))?)?,
        ])?);
        // Trivial case
        conds.push(eq(&m, &zero));
        self.and_or(false, conds)
    }
}
