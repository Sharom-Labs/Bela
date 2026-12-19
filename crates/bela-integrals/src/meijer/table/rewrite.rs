//! The terms of SymPy's table formulas (`_create_lookup_table`'s
//! `add`/`addi` entries) and the table step of `_rewrite_single`
//! returning them, for the keys the native rewrite doesn't cover.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/meijerint.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;

use super::super::{G, Rewrite, Term};
use super::{Check, is_false};

/// A term `fac*G(an, ap, bm, bq, arg)` of a formula, in the table's Wilds
/// and `z`.
pub(crate) struct Templ {
    fac: Expr,
    an: Vec<Expr>,
    ap: Vec<Expr>,
    bm: Vec<Expr>,
    bq: Vec<Expr>,
    arg: Expr,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerTableRewriteContextInternal {
    fn tm(
        &self,
        fac: Expr,
        an: Vec<Expr>,
        ap: Vec<Expr>,
        bm: Vec<Expr>,
        bq: Vec<Expr>,
        arg: Expr,
    ) -> Templ;
    /// `constant(a)` of the table: `a` as a sum of two G functions of `z`.
    fn table_constant(&self, a: &Expr, z: &Expr) -> Vec<Templ>;
    /// `make_log1` / `make_log2` of the table for `N = subs[n]`.
    fn table_logs(&self, n: i64, t: &Expr, first: bool) -> Templ;
    /// The table step of `_rewrite_single(f, x)` for the keys the native
    /// rewrite doesn't cover: the first formula of SymPy's table that
    /// matches, with its terms `(C, s, G)` and condition.
    fn sympy_table_rewrite(&self, g: &Expr, x: &Expr) -> Result<Option<Rewrite>>;
    /// The term templates of the `index`-th formula of `key`.
    #[allow(clippy::too_many_arguments)]
    fn table_terms(
        &self,
        key: &[Func],
        index: usize,
        z: &Expr,
        t: &Expr,
        p: &Expr,
        q: &Expr,
        a: &Expr,
        b: &Expr,
        m: &crate::build::matching::Repl,
        half: &Expr,
        pi: &Expr,
        gamma: &dyn Fn(Expr) -> Expr,
    ) -> Result<Option<Vec<Templ>>>;
}

impl MeijerTableRewriteContextInternal for crate::Context {
    fn tm(
        &self,
        fac: Expr,
        an: Vec<Expr>,
        ap: Vec<Expr>,
        bm: Vec<Expr>,
        bq: Vec<Expr>,
        arg: Expr,
    ) -> Templ {
        Templ {
            fac,
            an,
            ap,
            bm,
            bq,
            arg,
        }
    }
    fn table_constant(&self, a: &Expr, z: &Expr) -> Vec<Templ> {
        vec![
            self.tm(
                a.clone(),
                vec![self.one()],
                vec![],
                vec![],
                vec![self.zero()],
                z.clone(),
            ),
            self.tm(
                a.clone(),
                vec![],
                vec![self.one()],
                vec![self.zero()],
                vec![],
                z.clone(),
            ),
        ]
    }
    fn table_logs(&self, n: i64, t: &Expr, first: bool) -> Templ {
        let ones = vec![self.one(); (n + 1) as usize];
        let zeros = vec![self.zero(); (n + 1) as usize];
        let fact = self.func_(Func::Factorial, vec![self.int(n)]);
        if first {
            let sign = self.pow_(&self.int(-1), &self.int(n));
            self.tm(
                self.mul_(vec![sign, fact]),
                vec![],
                ones,
                zeros,
                vec![],
                t.clone(),
            )
        } else {
            self.tm(fact, ones, vec![], vec![], zeros, t.clone())
        }
    }
    fn sympy_table_rewrite(&self, g: &Expr, x: &Expr) -> Result<Option<Rewrite>> {
        let mut key = vec![];
        if !super::super::proof::table_key(g, x, &mut key) {
            return Ok(None);
        }
        key.sort_by_key(|f| f.name());
        let z = self.dummy(Some("z"), &[], None)?;
        let Some(formulas) = self.sympy_table_formulas(&key, &z)? else {
            return Ok(None);
        };
        let f = self.subs(g, x, &z)?;
        let wild = |n: &str| self.wild(n, &[], vec![z.clone()], vec![]);
        let (p, q, a, b) = (wild("p")?, wild("q")?, wild("a")?, wild("b")?);
        let t = self.mul_(vec![p.clone(), self.pow_(&z, &q)]);
        let half = self.half();
        let pi = self.special(Special::Pi);
        let gamma = |e: Expr| self.func_(Func::Gamma, vec![e]);
        for (index, (formula, check, divisor)) in formulas.into_iter().enumerate() {
            let Some(m) = self.pattern_match(&f, &formula, true)? else {
                continue;
            };
            if m.0.is_empty() {
                continue;
            }
            // subs_[fro] = unpolarify(polarify(to, lift=True), exponents_only=True)
            let mut subs = vec![];
            for (k, v) in &m.0 {
                subs.push((
                    k.clone(),
                    super::super::rewrite::polar_coefficient(self, v)?,
                ));
            }
            let get = |name: &str| {
                m.0.iter()
                    .find(|(k, _)| matches!(k.node(), Node::Symbol(s) if s.name() == name))
                    .map(|(_, v)| self.unpolarify_(v))
            };
            // `cond.subs(subs)`: the lifted values, unpolarified below
            // (which leaves a function's argument lifted: `re(Ei(k))` of an
            // `Ei(k)` exponent stays `re(Ei(polar_lift(k)))`).
            let lifted = |name: &str| {
                subs.iter()
                    .find(|(k, _)| matches!(k.node(), Node::Symbol(s) if s.name() == name))
                    .map(|(_, v)| v.clone())
            };
            let cond = match check {
                Check::None | Check::NotNonPositiveInteger => self.special(Special::True),
                Check::BPositive => match lifted("b") {
                    Some(b) => self.relational(Compound::StrictGreaterThan, &b, &self.zero())?,
                    None => self.special(Special::True),
                },
                Check::ReALessOne => match lifted("a") {
                    Some(a) => self.relational(
                        Compound::StrictLessThan,
                        &self.func_(Func::Re, vec![a]),
                        &self.one(),
                    )?,
                    None => self.special(Special::True),
                },
            };
            if is_false(&cond) {
                continue;
            }
            if matches!(check, Check::NotNonPositiveInteger)
                && matches!(
                    get("a").as_ref().and_then(|a| a.as_number()),
                    Some(Number::Integer(i)) if i.is_negative() || i.is_zero()
                )
            {
                continue;
            }
            if let Some(d) = &divisor {
                let w = match d.node() {
                    Node::Symbol(s) => s.name().to_string(),
                    _ => String::new(),
                };
                if get(&w).is_some_and(|v| v.is_zero()) {
                    continue;
                }
            }
            let templs =
                self.table_terms(&key, index, &z, &t, &p, &q, &a, &b, &m, &half, &pi, &gamma)?;
            let Some(templs) = templs else {
                continue;
            };
            let sub = |e: &Expr| -> Result<Expr> {
                let e = self.subs_dict(e, &subs)?;
                self.subs(&e, &z, x)
            };
            let infinite = |e: &Expr| {
                super::super::super::has_node(e, |n| {
                    matches!(
                        n.node(),
                        Node::Special(
                            Special::Infinity
                                | Special::NegativeInfinity
                                | Special::ComplexInfinity
                        )
                    )
                })
            };
            let mut terms = vec![];
            for tl in templs {
                let fac = self.unpolarify_with(&sub(&tl.fac)?, true);
                let (coefficient, exponent) = super::super::rewrite::get_coeff_exp(self, &fac, x)?;
                let subv = |v: &[Expr]| v.iter().map(&sub).collect::<Result<Vec<_>>>();
                let gg = G {
                    an: subv(&tl.an)?,
                    ap: subv(&tl.ap)?,
                    bm: subv(&tl.bm)?,
                    bq: subv(&tl.bq)?,
                    argument: self.unpolarify_with(&sub(&tl.arg)?, true),
                };
                let all: Vec<&Expr> = gg
                    .an
                    .iter()
                    .chain(&gg.ap)
                    .chain(&gg.bm)
                    .chain(&gg.bq)
                    .chain([&gg.argument, &coefficient, &exponent])
                    .collect();
                if all.iter().any(|e| infinite(e)) {
                    continue;
                }
                // `g.subs(subs)` raising ValueError (an a_i - b_j that is a
                // positive integer): the term is skipped
                match gg.expr(self) {
                    Ok(_) => {}
                    Err(crate::error::Error::InvalidArgument(_)) => continue,
                    Err(e) => return Err(e),
                }
                terms.push(Term {
                    coefficient,
                    exponent,
                    g: gg,
                    coefficient_is_literal: false,
                    exponent_is_literal: false,
                });
            }
            if !terms.is_empty() {
                let condition = self.unpolarify_(&cond);
                return Ok(Some(Rewrite {
                    terms,
                    condition_is_literal: matches!(
                        check,
                        Check::None | Check::NotNonPositiveInteger
                    ),
                    condition,
                }));
            }
        }
        Ok(None)
    }
    #[allow(clippy::too_many_arguments)]
    fn table_terms(
        &self,
        key: &[Func],
        index: usize,
        z: &Expr,
        t: &Expr,
        p: &Expr,
        q: &Expr,
        a: &Expr,
        b: &Expr,
        m: &crate::build::matching::Repl,
        half: &Expr,
        pi: &Expr,
        gamma: &dyn Fn(Expr) -> Expr,
    ) -> Result<Option<Vec<Templ>>> {
        let one = self.one();
        let zero = self.zero();
        let tb = self.div_(t, b);
        let n_of = || -> Option<i64> {
            m.0.iter()
                .find(|(k, _)| matches!(k.node(), Node::Symbol(s) if s.name() == "n"))
                .and_then(|(_, v)| v.as_number()?.as_integer()?.to_i64())
        };
        let a1 = |r: &Expr, sgn: i64| {
            // pi**(-1/2)*(-sign*nu/2)**(1 - 2*r)
            self.mul_(vec![
                self.pow_(pi, &self.neg_(half)),
                self.pow_(
                    &self.div_(&self.mul_(vec![self.int(-sgn), b.clone()]), &self.int(2)),
                    &self.sub_(&one, &self.mul_(vec![self.int(2), r.clone()])),
                ),
            ])
        };
        Ok(Some(match key {
            [] => match index {
                0 => self.table_constant(a, z),
                1 => vec![self.tm(
                    self.div_(&self.pow_(b, &self.neg_(a)), &gamma(a.clone())),
                    vec![self.sub_(&one, a)],
                    vec![],
                    vec![zero.clone()],
                    vec![],
                    tb,
                )],
                2 => vec![self.tm(
                    self.div_(
                        &self.mul_(vec![
                            self.pow_(b, &self.sub_(a, &one)),
                            self.func_(Func::Sin, vec![self.mul_(vec![a.clone(), pi.clone()])]),
                        ]),
                        pi,
                    ),
                    vec![zero.clone(), a.clone()],
                    vec![],
                    vec![zero.clone(), a.clone()],
                    vec![],
                    tb,
                )],
                i @ 3..=6 => {
                    let r = if i < 5 { zero.clone() } else { half.clone() };
                    let sgn = if i % 2 == 1 { 1 } else { -1 };
                    let r2 = self.mul_(vec![self.int(2), r.clone()]);
                    vec![self.tm(
                        self.mul_(vec![self.pow_(a, &self.sub_(b, &r2)), a1(&r, sgn)]),
                        vec![
                            self.div_(&self.add_(vec![one.clone(), b.clone()]), &self.int(2)),
                            self.add_(vec![self.sub_(&one, &r2), self.div_(b, &self.int(2))]),
                        ],
                        vec![],
                        vec![self.div_(
                            &self.sub_(b, &self.mul_(vec![self.int(sgn), b.clone()])),
                            &self.int(2),
                        )],
                        vec![self.div_(
                            &self.add_(vec![b.clone(), self.mul_(vec![self.int(sgn), b.clone()])]),
                            &self.int(2),
                        )],
                        self.div_(t, &self.pow_(a, &self.int(2))),
                    )]
                }
                i @ 7..=10 => {
                    let r = if i < 9 { zero.clone() } else { half.clone() };
                    let sgn = if i % 2 == 1 { 1 } else { -1 };
                    let sb = self.div_(&self.mul_(vec![self.int(sgn), b.clone()]), &self.int(2));
                    vec![self.tm(
                        self.mul_(vec![
                            self.pow_(a, &self.sub_(&self.div_(b, &self.int(2)), &r)),
                            a1(&r, sgn),
                        ]),
                        vec![self.add_(vec![self.sub_(&one, &r), sb.clone()])],
                        vec![self.sub_(&self.sub_(&one, &r), &sb)],
                        vec![zero.clone(), half.clone()],
                        vec![],
                        self.div_(&self.mul_(vec![p.clone(), self.pow_(z, q)]), a),
                    )]
                }
                _ => return Ok(None),
            },
            [Func::Heaviside] => {
                let fac = self.mul_(vec![gamma(a.clone()), self.pow_(b, &self.sub_(a, &one))]);
                if index % 2 == 0 {
                    vec![self.tm(fac, vec![a.clone()], vec![], vec![], vec![zero.clone()], tb)]
                } else {
                    vec![self.tm(fac, vec![], vec![a.clone()], vec![zero.clone()], vec![], tb)]
                }
            }
            [Func::Abs] => {
                let h = self.div_(&self.sub_(&one, a), &self.int(2));
                vec![self.tm(
                    self.mul_(vec![
                        self.int(2),
                        self.func_(
                            Func::Sin,
                            vec![self.div_(&self.mul_(vec![pi.clone(), a.clone()]), &self.int(2))],
                        ),
                        gamma(self.sub_(&one, a)),
                        self.pow_(&self.func_(Func::Abs, vec![b.clone()]), &self.neg_(a)),
                    ]),
                    vec![self.sub_(&one, a)],
                    vec![h.clone()],
                    vec![zero.clone()],
                    vec![h],
                    tb,
                )]
            }
            [Func::Log] => match index {
                0 => {
                    let Some(n) = n_of() else { return Ok(None) };
                    vec![self.table_logs(n, t, true), self.table_logs(n, t, false)]
                }
                1 => {
                    let mut v = self.table_constant(&self.func_(Func::Log, vec![a.clone()]), z);
                    v.push(self.tm(
                        one.clone(),
                        vec![one.clone(), one.clone()],
                        vec![],
                        vec![one.clone()],
                        vec![zero.clone()],
                        self.div_(t, a),
                    ));
                    v
                }
                _ => {
                    let la = self.func_(Func::Log, vec![self.func_(Func::Abs, vec![a.clone()])]);
                    let mut v = self.table_constant(&la, z);
                    v.push(self.tm(
                        pi.clone(),
                        vec![one.clone(), one.clone()],
                        vec![half.clone()],
                        vec![one.clone()],
                        vec![zero.clone(), half.clone()],
                        self.div_(t, a),
                    ));
                    v
                }
            },
            [Func::Heaviside, Func::Log] | [Func::Log, Func::Heaviside] => {
                let Some(n) = n_of() else { return Ok(None) };
                vec![self.table_logs(n, t, index == 0)]
            }
            [Func::Ei] => {
                let mut v = self.table_constant(
                    &self.neg_(&self.mul_(vec![self.imaginary_unit(), pi.clone()])),
                    z,
                );
                v.push(self.tm(
                    self.int(-1),
                    vec![],
                    vec![one.clone()],
                    vec![zero.clone(), zero.clone()],
                    vec![],
                    self.mul_(vec![
                        t.clone(),
                        self.func_(Func::PolarLift, vec![self.int(-1)]),
                    ]),
                ));
                v
            }
            _ => return Ok(None),
        }))
    }
}
