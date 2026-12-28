//! `_rewrite_gamma` and `_rewrite_sin` (`sympy/integrals/transforms.py`):
//! a Mellin transform as a product of gamma functions, read as the
//! parameters of a Meijer G function.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use super::{TErr, TResult, is_false, is_true, relational_truth};
use crate::assume::facts;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Integer;

/// G parameters `(an, ap), (bm, bq)`, argument, exponent and factor.
pub(crate) struct GammaForm {
    pub an: Vec<Expr>,
    pub ap: Vec<Expr>,
    pub bm: Vec<Expr>,
    pub bq: Vec<Expr>,
    pub argument: Expr,
    pub exponent: Expr,
    pub fac: Expr,
}

/// A factor still to classify; `Sin` is `sin(a, evaluate=False)`.
#[derive(Clone)]
enum Fact {
    E(Expr),
    Sin(Expr),
}

fn fraction(e: &Expr) -> Option<(Integer, Integer)> {
    e.as_number()?.as_fraction()
}

fn gcd(a: &Integer, b: &Integer) -> Integer {
    a.gcd(b)
}

fn lcm(a: &Integer, b: &Integer) -> Integer {
    if a.is_zero() || b.is_zero() {
        return Integer::from(0);
    }
    let g = a.gcd(b);
    a.abs().div_mod_floor(&g).0.mul(&b.abs())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsGammaContextInternal {
    /// `_rewrite_sin((m, n), s, a, b)`: `(gamma1, gamma2, fac)`.
    fn mellin_rewrite_sin(
        &self,
        m: &Expr,
        n: &Expr,
        s: &Expr,
        a: &Expr,
    ) -> TResult<(Expr, Expr, Expr)>;
    /// `_rewrite_gamma(f, s, a, b)`.
    fn mellin_rewrite_gamma(
        &self,
        f: &Expr,
        s: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> TResult<GammaForm>;
}

impl TransformsGammaContextInternal for crate::Context {
    fn mellin_rewrite_sin(
        &self,
        m: &Expr,
        n: &Expr,
        s: &Expr,
        a: &Expr,
    ) -> TResult<(Expr, Expr, Expr)> {
        let pi = self.special(Special::Pi);
        let m = self.expand_mul_(&self.div_(m, &pi));
        let n = self.expand_mul_(&self.div_(n, &pi));
        let (re_n, _) = self.as_real_imag_pub(&n)?;
        let r = self.func(
            Func::Ceiling,
            &[self.sub_(&self.neg_(&self.mul_(vec![m.clone(), a.clone()])), &re_n)],
        )?;
        let ms = self.mul_(vec![m, s.clone()]);
        Ok((
            self.func(
                Func::Gamma,
                &[self.add_(vec![ms.clone(), n.clone(), r.clone()])],
            )?,
            self.func(
                Func::Gamma,
                &[self.sub_(&self.sub_(&self.sub_(&self.one(), &n), &r), &ms)],
            )?,
            self.mul_(vec![self.pow_(&self.int(-1), &r), pi]),
        ))
    }
    fn mellin_rewrite_gamma(
        &self,
        f: &Expr,
        s: &Expr,
        a: Option<&Expr>,
        b: Option<&Expr>,
    ) -> TResult<GammaForm> {
        let mut a_ = a.cloned();
        let mut b_ = b.cloned();

        // 1)
        let mut s_multipliers = vec![];
        let nodes = crate::traverse::post_order(std::slice::from_ref(f));
        let mut seen = crate::hash::ExprSet::default();
        let atoms: Vec<Expr> = nodes
            .into_iter()
            .filter(|n| seen.insert(n.clone()))
            .collect();
        let coeff_of = |arg: &Expr| {
            let arg = if matches!(arg.node(), Node::Add(_)) {
                self.as_independent(arg, std::slice::from_ref(s), None).1
            } else {
                arg.clone()
            };
            if matches!(arg.node(), Node::Mul(_)) {
                self.as_independent(&arg, std::slice::from_ref(s), Some(false))
                    .0
            } else if crate::has(&arg, s) {
                self.one()
            } else {
                arg
            }
        };
        for g in &atoms {
            if let Node::Func(Func::Gamma, args) = g.node()
                && crate::has(g, s)
            {
                s_multipliers.push(coeff_of(&args[0]));
            }
        }
        for g in &atoms {
            if let Node::Func(Func::Sin | Func::Cos | Func::Tan | Func::Cot, args) = g.node()
                && crate::has(g, s)
            {
                s_multipliers.push(self.div_(&coeff_of(&args[0]), &self.special(Special::Pi)));
            }
        }
        let s_multipliers: Vec<Expr> = s_multipliers
            .into_iter()
            .map(|x| {
                if facts(&x).extended_real() == Some(true) {
                    self.func_(Func::Abs, vec![x])
                } else {
                    x
                }
            })
            .collect();
        let mut common = self.one();
        for x in &s_multipliers {
            if fraction(x).is_none() {
                common = x.clone();
                break;
            }
        }
        let s_multipliers: Vec<Expr> = s_multipliers
            .iter()
            .map(|x| self.div_(x, &common))
            .collect();
        let fracs: Option<Vec<_>> = s_multipliers.iter().map(fraction).collect();
        let Some(fracs) = fracs.filter(|_| facts(&common).extended_real() == Some(true)) else {
            return Err(TErr::Transform("Gamma", "Nonrational multiplier".into()));
        };
        let q = fracs
            .iter()
            .fold(Integer::from(1), |acc, (_, q)| lcm(&acc, q));
        let mut s_multiplier = self.div_(&common, &self.integer(q));
        if s_multiplier == common && !fracs.is_empty() {
            let mut p = Integer::from(0);
            for (n, _) in &fracs {
                p = gcd(&p, n);
            }
            s_multiplier = self.mul_(vec![common.clone(), self.integer(p)]);
        }
        let f = self.subs(f, s, &self.div_(s, &s_multiplier))?;
        let mut fac = self.div_(&self.one(), &s_multiplier);
        let exponent = self.div_(&self.one(), &s_multiplier);
        a_ = a_.map(|a_| self.mul_(vec![a_, s_multiplier.clone()]));
        b_ = b_.map(|b_| self.mul_(vec![b_, s_multiplier.clone()]));

        // left(c, is_numer)
        // `Some(_)` for a truth value; `None` for `None` or for a relational
        // that did not evaluate (`Err` holds it: `bool()` of it raises).
        let left = |c: &Expr, is_numer: bool| -> TResult<std::result::Result<Option<bool>, Expr>> {
            let rel = |r: Expr| {
                if is_true(&r) {
                    Ok(Some(true))
                } else if is_false(&r) {
                    Ok(Some(false))
                } else {
                    Err(r)
                }
            };
            let c = self.expand(&self.func(Func::Re, std::slice::from_ref(c))?)?;
            let (a_, b_) = match (&a_, &b_) {
                (None, Some(b_)) if matches!(b_.node(), Node::Special(Special::Infinity)) => {
                    return Ok(Ok(Some(true)));
                }
                (None, None) => {
                    return Err(TErr::Err(Error::Type(
                        "'<' not supported between instances of 'Add' and 'NoneType'".into(),
                    )));
                }
                (None, Some(b_)) => {
                    return Ok(rel(self.relational(Compound::StrictLessThan, &c, b_)?));
                }
                (Some(a_), None) => {
                    return Ok(rel(self.relational(Compound::LessThan, &c, a_)?));
                }
                (Some(a_), Some(b_)) => (a_, b_),
            };
            if is_true(&self.relational(Compound::GreaterThan, &c, b_)?) {
                return Ok(Ok(Some(false)));
            }
            if is_true(&self.relational(Compound::LessThan, &c, a_)?) {
                return Ok(Ok(Some(true)));
            }
            if is_numer {
                return Ok(Ok(None));
            }
            if !self.free_symbols(a_).is_empty()
                || !self.free_symbols(b_).is_empty()
                || !self.free_symbols(&c).is_empty()
            {
                return Ok(Ok(None));
            }
            Err(TErr::Strip)
        };

        // 2)
        let (numer, denom) = self.as_numer_denom(&f);
        let mut args: Vec<(Fact, bool)> = self
            .make_mul_args(&numer)
            .into_iter()
            .map(|e| (Fact::E(e), true))
            .chain(
                self.make_mul_args(&denom)
                    .into_iter()
                    .map(|e| (Fact::E(e), false)),
            )
            .collect();
        let mut facs = vec![];
        let mut dfacs = vec![];
        let mut numer_gammas: Vec<(Expr, Expr)> = vec![];
        let mut denom_gammas: Vec<(Expr, Expr)> = vec![];
        let mut exponentials = vec![];
        let unrecognised =
            |fact: &Expr| TErr::Transform("Inverse Mellin", format!("Unrecognised form '{fact}'."));
        let linear_arg = |arg: &Expr, fact: &Expr| -> TResult<(Expr, Expr)> {
            if !self.is_polynomial_in(arg, s) {
                return Err(unrecognised(fact));
            }
            let p = self.poly_new(arg, std::slice::from_ref(s), None)?;
            let cs = self.poly_all_coeffs(&p)?;
            if cs.len() != 2 {
                return Err(unrecognised(fact));
            }
            Ok((cs[0].clone(), cs[1].clone()))
        };
        let pi = self.special(Special::Pi);
        let half_pi = self.div_(&pi, &self.int(2));
        let mut shifted = false;
        // Poles inside of the strip that belong to its left, and to its right.
        let mut inside = [vec![], vec![]];
        while let Some((fact, is_numer)) = args.pop() {
            let fact = match fact {
                Fact::Sin(a) => {
                    let sin = self.func_unevaluated(Func::Sin, std::slice::from_ref(&a))?;
                    let (g1, g2, fac_) = if is_numer {
                        (
                            self.func(Func::Gamma, &[self.div_(&a, &pi)])?,
                            self.func(Func::Gamma, &[self.sub_(&self.one(), &self.div_(&a, &pi))])?,
                            pi.clone(),
                        )
                    } else {
                        let (m, n) = linear_arg(&a, &sin)?;
                        match &a_ {
                            Some(a_) => self.mellin_rewrite_sin(&m, &n, s, a_)?,
                            None => {
                                return Err(TErr::Err(Error::Type(
                                    "unsupported operand type(s) for *: 'Mul' and 'NoneType'"
                                        .into(),
                                )));
                            }
                        }
                    };
                    args.push((Fact::E(g1), !is_numer));
                    args.push((Fact::E(g2), !is_numer));
                    if is_numer {
                        facs.push(fac_);
                    } else {
                        dfacs.push(fac_);
                    }
                    continue;
                }
                Fact::E(e) => e,
            };
            let (ugammas, lgammas, ufacs) = if is_numer {
                (&mut numer_gammas, &mut denom_gammas, &mut facs)
            } else {
                (&mut denom_gammas, &mut numer_gammas, &mut dfacs)
            };
            if !crate::has(&fact, s) {
                ufacs.push(fact);
                continue;
            }
            let pow = match fact.node() {
                Node::Pow([base, e]) => Some((base.clone(), e.clone())),
                Node::Func(Func::Exp, v) => {
                    Some((self.func(Func::ExpPolar, &[self.one()])?, v[0].clone()))
                }
                _ => None,
            };
            if let Some((base, exp_)) = pow {
                if let Some(n) = exp_
                    .as_number()
                    .and_then(|n| n.as_integer())
                    .and_then(|n| n.to_i64())
                {
                    let cond = if n < 0 { !is_numer } else { is_numer };
                    for _ in 0..n.unsigned_abs() {
                        args.push((Fact::E(base.clone()), cond));
                    }
                    continue;
                } else if !crate::has(&base, s) {
                    let (a, b) = linear_arg(&exp_, &fact)?;
                    let base = if is_numer {
                        base
                    } else {
                        self.div_(&self.one(), &base)
                    };
                    exponentials.push(self.pow_(&base, &a));
                    facs.push(self.pow_(&base, &b));
                    continue;
                }
                return Err(unrecognised(&fact));
            }
            if self.is_polynomial_in(&fact, s) {
                let p = self.poly_new(&fact, std::slice::from_ref(s), None)?;
                let cs = self.poly_all_coeffs(&p)?;
                if cs.len() != 2 {
                    let coeff = cs[0].clone();
                    let degree = cs.len() - 1;
                    let raw =
                        self.roots_poly(&p, bela_polytools::roots::RootsOpts::default(), true)?;
                    let rs = self.roots_merge(raw);
                    if rs.len() != degree {
                        return Err(TErr::Err(Error::Unsupported(
                            "_rewrite_gamma: CRootOf.all_roots".into(),
                        )));
                    }
                    ufacs.push(coeff);
                    for (r, _) in rs {
                        args.push((Fact::E(self.sub_(s, &r)), is_numer));
                    }
                    continue;
                }
                let (a, c) = (cs[0].clone(), cs[1].clone());
                ufacs.push(a.clone());
                let c = self.div_(&c, &self.neg_(&a));
                // `if left(c, is_numer):`
                let l = left(&c, is_numer)?.map_err(|r| TErr::Err(Error::RelationalTruth(r)))?;
                if l == Some(true) {
                    ugammas.push((self.one(), self.add_(vec![self.neg_(&c), self.one()])));
                    lgammas.push((self.one(), self.neg_(&c)));
                } else {
                    ufacs.push(self.int(-1));
                    ugammas.push((self.int(-1), self.add_(vec![c.clone(), self.one()])));
                    lgammas.push((self.int(-1), c));
                }
                continue;
            }
            let Node::Func(fun, fargs) = fact.node() else {
                return Err(unrecognised(&fact));
            };
            match fun {
                Func::Gamma => {
                    let (a, b) = linear_arg(&fargs[0], &fact)?;
                    if is_numer {
                        let pole = self.div_(&self.neg_(&b), &a);
                        let pos = relational_truth(&self.relational(
                            Compound::StrictGreaterThan,
                            &a,
                            &self.zero(),
                        )?)?;
                        let side = left(&pole, is_numer)?;
                        let numeric = self.free_symbols(&pole).is_empty()
                            && [&a_, &b_].iter().all(|e| {
                                e.as_ref().is_some_and(|e| self.free_symbols(e).is_empty())
                            });
                        if side == Ok(None) && numeric {
                            // The pole is inside of a loose strip. SymPy reads
                            // this as if it were on the side that the gamma
                            // function needs.
                            inside[usize::from(!pos)].push(pole.clone());
                        }
                        if side == Ok(Some(!pos)) {
                            // bela: some poles of `gamma(u)` are on the other
                            // side of the strip than the rest. They are those of
                            // `1/(u*(u + 1)*...)` in
                            // `gamma(u + k)/(u*(u + 1)*...*(u + k - 1))`.
                            let argument = |k: i64| self.add2_(&b, &self.int(k));
                            let mut k = 1;
                            while left(&self.div_(&self.neg_(&argument(k)), &a), is_numer)?
                                != Ok(Some(pos))
                            {
                                k += 1;
                                if k > SHIFTS {
                                    return Err(TErr::Err(Error::NotImplemented(
                                        "Gammas partially over the strip.".into(),
                                    )));
                                }
                            }
                            let slope = self.mul_(vec![a.clone(), s.clone()]);
                            for j in 0..k {
                                let u = self.add2_(&slope, &argument(j));
                                args.push((Fact::E(u), false));
                            }
                            ugammas.push((a.clone(), argument(k)));
                            shifted = true;
                            continue;
                        }
                    }
                    ugammas.push((a, b));
                }
                Func::Sin => args.push((Fact::Sin(fargs[0].clone()), is_numer)),
                Func::Tan => {
                    let a = fargs[0].clone();
                    args.push((Fact::Sin(a.clone()), is_numer));
                    args.push((Fact::Sin(self.sub_(&half_pi, &a)), !is_numer));
                }
                Func::Cos => {
                    let a = fargs[0].clone();
                    args.push((Fact::Sin(self.sub_(&half_pi, &a)), is_numer));
                }
                Func::Cot => {
                    let a = fargs[0].clone();
                    args.push((Fact::Sin(self.sub_(&half_pi, &a)), is_numer));
                    args.push((Fact::Sin(a), !is_numer));
                }
                _ => return Err(unrecognised(&fact)),
            }
        }
        fac = self.mul_(vec![fac, self.div_(&self.mul_(facs), &self.mul_(dfacs))]);

        // 3)
        let (mut an, mut ap, mut bm, mut bq) = (vec![], vec![], vec![], vec![]);
        let two_pi = self.mul_(vec![self.int(2), pi.clone()]);
        for (mut gammas, is_numer) in [(numer_gammas, true), (denom_gammas, false)] {
            while let Some((a, c)) = gammas.pop() {
                let minus_one = self.int(-1);
                if a != minus_one && !a.is_one() {
                    let Some(n) = a
                        .as_number()
                        .and_then(|n| n.as_integer())
                        .and_then(|n| n.to_i64())
                    else {
                        return Err(TErr::Err(Error::Type("a is not an integer".into())));
                    };
                    let p = n.abs();
                    let pe = self.int(p);
                    let newa = self.div_(&a, &pe);
                    let newc = self.div_(&c, &pe);
                    for k in 0..p {
                        gammas.push((
                            newa.clone(),
                            self.add_(vec![newc.clone(), self.mj_rat(k, p)]),
                        ));
                    }
                    let factor = self.mul_(vec![
                        self.pow_(&two_pi, &self.mj_rat(1 - p, 2)),
                        self.pow_(&pe, &self.sub_(&c, &self.half())),
                    ]);
                    if is_numer {
                        fac = self.mul_(vec![fac, factor]);
                        exponentials.push(self.pow_(&pe, &a));
                    } else {
                        fac = self.div_(&fac, &factor);
                        exponentials.push(self.pow_(&pe, &self.neg_(&a)));
                    }
                    continue;
                }
                let (plus, minus) = if is_numer {
                    (&mut an, &mut bm)
                } else {
                    (&mut bq, &mut ap)
                };
                if a.is_one() {
                    plus.push(self.sub_(&self.one(), &c));
                } else {
                    minus.push(c);
                }
            }
        }

        // bela: some line of the strip must have each of them on its side.
        for low in inside[0].iter().chain(&a_) {
            for high in inside[1].iter().chain(&b_) {
                let line = self.relational(Compound::StrictLessThan, low, high)?;
                if !inside.iter().all(Vec::is_empty) && !is_true(&line) {
                    return Err(TErr::Strip);
                }
            }
        }

        if shifted {
            cancel_common(&mut an, &mut bq);
            cancel_common(&mut bm, &mut ap);
        }

        // 5)
        let argument = self.mul_(exponentials);
        for v in [&mut an, &mut ap, &mut bm, &mut bq] {
            v.sort_by_cached_key(crate::order::sort_key);
        }
        Ok(GammaForm {
            an,
            ap,
            bm,
            bq,
            argument,
            exponent,
            fac,
        })
    }
}

/// How far a gamma function is shifted across the strip.
const SHIFTS: i64 = 16;

/// Remove what is in both lists from both: `gamma(u)/gamma(u)`.
fn cancel_common(above: &mut Vec<Expr>, below: &mut Vec<Expr>) {
    above.retain(|a| match below.iter().position(|b| a == b) {
        Some(i) => {
            below.remove(i);
            false
        }
        None => true,
    });
}
