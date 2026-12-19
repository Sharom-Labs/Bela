//! `trigsimp(expr, old=True)` (`trigsimp_old`, `_trigsimp` and
//! `__trigsimp` of `sympy/simplify/trigsimp.py`): trigonometric
//! simplification by pattern matching (`_trigpats`: quotients like
//! `sin/cos -> tan`, the addition formulas, `sin**2 + cos**2 -> 1` and the
//! artifacts they leave), then the exponential form when it factors.
//!
//! The sets of `trigsimp_old` (the trigonometric symbols) are kept in
//! sorted order here.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use crate::Result;
use crate::assume::{Fact, facts};
use crate::expr::{Expr, Func, Node, Special, WildProperty};
use crate::order::sympy_args;
use crate::traverse::post_order;

use crate::build::matching::Repl;

fn is_trig(f: Func) -> bool {
    use Func::*;
    matches!(f, Sin | Cos | Tan | Cot | Sec | Csc | Sinc)
}

fn is_hyp(f: Func) -> bool {
    use Func::*;
    matches!(f, Sinh | Cosh | Tanh | Coth | Sech | Csch)
}

fn has_func(e: &Expr, p: impl Fn(Func) -> bool) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(f, _) if p(*f)))
}

fn has_trigs(e: &Expr) -> bool {
    has_func(e, |f| is_trig(f) || is_hyp(f))
}

/// A Wild property: the expression has no `f` (`Wild(exclude=[f])`).
#[derive(Debug)]
struct NoFunc(Func);

impl WildProperty for NoFunc {
    fn id(&self) -> u64 {
        0x7419_0000 + self.0 as u64
    }
    fn test(&self, e: &Expr) -> bool {
        !has_func(e, |g| g == self.0)
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The patterns of `_trigpats()`.
pub(crate) struct TrigPats {
    a: Expr,
    b: Expr,
    c: Expr,
    d: Expr,
    division: Vec<(Expr, Expr, Expr, Expr)>,
    add: Vec<(Expr, Expr)>,
    identity: Vec<(Expr, Expr)>,
    artifacts: Vec<(Expr, Expr, Func)>,
}

/// The `trigsimp_groebner` options of `trigsimp(old=True, method=...)`.
#[derive(Clone, Debug)]
pub struct OldGroebner {
    pub hints: Vec<super::trigsimp_groebner::TrigHint>,
    pub quick: bool,
    pub order: bela_polys::orderings::MonomialOrder,
    pub polynomial: bool,
}

impl Default for OldGroebner {
    fn default() -> Self {
        OldGroebner {
            hints: vec![],
            quick: false,
            order: bela_polys::orderings::MonomialOrder::Grlex,
            polynomial: false,
        }
    }
}

/// The method of `trigsimp_old` and of the `trigsimp` calls it makes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OldMethod {
    Matching,
    Groebner,
    Combined,
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TrigsimpOldContext {
    /// `trigsimp_old(expr, first=True, deep, recursive, method)`; the
    /// `trigsimp` calls it makes on separated factors use `inner` (SymPy's
    /// `trigsimp(v, first=False, ...)`), and `groebner` are the options of
    /// `trigsimp_groebner` (hints, quick, order, polynomial).
    fn trigsimp_old(
        &self,
        expr: &Expr,
        deep: bool,
        method: OldMethod,
        inner: &dyn Fn(&Expr) -> Result<Expr>,
        groebner: &OldGroebner,
    ) -> Result<Expr>;
}

impl TrigsimpOldContext for crate::Context {
    fn trigsimp_old(
        &self,
        expr: &Expr,
        deep: bool,
        method: OldMethod,
        inner: &dyn Fn(&Expr) -> Result<Expr>,
        groebner: &OldGroebner,
    ) -> Result<Expr> {
        self.check(expr)?;
        if !has_trigs(expr) {
            return Ok(expr.clone());
        }
        let mut expr = expr.clone();
        let mut trigsyms: Vec<Expr> = vec![];
        for t in post_order(std::slice::from_ref(&expr)) {
            if matches!(t.node(), Node::Func(f, _) if is_trig(*f) || is_hyp(*f)) {
                for s in self.free_symbols_sorted(&t) {
                    if !trigsyms.contains(&s) {
                        trigsyms.push(s);
                    }
                }
            }
        }
        if trigsyms.len() > 1 {
            let dd = self.separatevars(&expr, false)?;
            let mut parts = None;
            if matches!(dd.node(), Node::Mul(_)) {
                let sep = self.separatevars(&dd, false)?;
                if let Some((v, coeff)) = self.separatevars_split(&sep, &[])? {
                    let mut all: Vec<Expr> = v.into_iter().map(|(_, x)| x).collect();
                    all.push(coeff);
                    parts = Some(all);
                }
            }
            if let Some(vals) = parts {
                let mut e = self.one();
                for v in vals {
                    let was = v.clone();
                    let v = self.expand_mul_deep(&v);
                    let mut vnew = inner(&v)?;
                    if vnew == v {
                        vnew = was;
                    }
                    e = self.mul_(vec![e, vnew]);
                }
                expr = e;
            } else if matches!(dd.node(), Node::Add(_)) {
                for s in &trigsyms {
                    let (r, e) = self.as_independent_sym(&expr, s);
                    if !r.is_zero() {
                        expr = self.add_(vec![r, inner(&e)?]);
                        if !matches!(expr.node(), Node::Add(_)) {
                            break;
                        }
                    }
                }
            }
        }
        let p = self.tp_patterns()?;
        let combined_hints = [
            super::trigsimp_groebner::TrigHint::N(2),
            super::trigsimp_groebner::TrigHint::Func(Func::Tan),
        ];
        let g = groebner;
        let run = |hints: &[super::trigsimp_groebner::TrigHint], polynomial: bool| {
            if deep {
                self.trigsimp_groebner_deep(&expr, hints, g.quick, g.order, polynomial)
            } else {
                self.trigsimp_groebner(&expr, hints, g.quick, g.order, polynomial)
            }
        };
        match method {
            OldMethod::Matching => self.tp_trigsimp(&p, &expr, deep),
            OldMethod::Groebner => run(&g.hints, g.polynomial),
            OldMethod::Combined => {
                let r = run(&combined_hints, true)?;
                self.tp_trigsimp(&p, &r, deep)
            }
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TrigsimpOldContextInternal {
    fn tp_patterns(&self) -> Result<TrigPats>;
    /// `_dotrig(a, b)`.
    fn tp_dotrig(a: &Expr, b: &Expr) -> bool;
    /// `_replace_mul_fpowxgpow(expr, f, g, rexp, h, rexph)`: `negate` for
    /// `rexp`/`rexph` `_midn` (else `_idn`); `h` `None` for `_one`.
    fn tp_fpowxgpow(
        &self,
        expr: &Expr,
        f: Func,
        g: Func,
        neg_rexp: bool,
        h: Option<Func>,
        neg_rexph: bool,
    ) -> Expr;
    /// `_match_div_rewrite(expr, i)`.
    fn tp_match_div_rewrite(&self, expr: &Expr, i: usize) -> Option<Expr>;
    fn tp_get(m: &Repl, k: &Expr) -> Option<Expr>;
    fn tp_subs(&self, e: &Expr, m: &Repl) -> Result<Expr>;
    /// `_trigsimp(expr, deep)`.
    fn tp_trigsimp(&self, p: &TrigPats, expr: &Expr, deep: bool) -> Result<Expr>;
    /// `__trigsimp(expr, deep)`.
    fn tp_trigsimp_inner(&self, p: &TrigPats, expr: &Expr, deep: bool) -> Result<Expr>;
}

impl TrigsimpOldContextInternal for crate::Context {
    fn tp_patterns(&self) -> Result<TrigPats> {
        use Func::*;
        let a = self.wild("a", &[], vec![], vec![])?;
        let b = self.wild("b", &[], vec![], vec![])?;
        let c = self.wild("c", &[], vec![], vec![])?;
        let d = self.wild("d", &[(Fact::Commutative, false)], vec![], vec![])?;
        let f = |g: Func, x: &Expr| self.func_(g, vec![x.clone()]);
        let pw = |x: Expr, e: &Expr| self.pow_(&x, e);
        let mul = |v: Vec<Expr>| self.mul_(v);
        let add = |v: Vec<Expr>| self.add_(v);
        let neg = |x: Expr| self.neg_(&x);
        let inv = |x: Expr| self.pow_(&x, &self.int(-1));
        let one = self.one();
        let two = self.int(2);
        let minus = |e: &Expr| self.neg_(e);
        let division = vec![
            (
                mul(vec![
                    a.clone(),
                    pw(f(Sin, &b), &c),
                    pw(f(Cos, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Tan, &b), &c)]),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![a.clone(), pw(f(Tan, &b), &c), pw(f(Cos, &b), &c)]),
                mul(vec![a.clone(), pw(f(Sin, &b), &c)]),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![a.clone(), pw(f(Cot, &b), &c), pw(f(Sin, &b), &c)]),
                mul(vec![a.clone(), pw(f(Cos, &b), &c)]),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(f(Tan, &b), &c),
                    pw(f(Sin, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Cos, &b), &minus(&c))]),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(f(Cot, &b), &c),
                    pw(f(Cos, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Sin, &b), &minus(&c))]),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![a.clone(), pw(f(Cot, &b), &c), pw(f(Tan, &b), &c)]),
                a.clone(),
                f(Sin, &b),
                f(Cos, &b),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(add(vec![f(Cos, &b), one.clone()]), &c),
                    pw(add(vec![f(Cos, &b), neg(one.clone())]), &c),
                ]),
                mul(vec![a.clone(), pw(neg(pw(f(Sin, &b), &two)), &c)]),
                add(vec![f(Cos, &b), one.clone()]),
                add(vec![f(Cos, &b), neg(one.clone())]),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(add(vec![f(Sin, &b), one.clone()]), &c),
                    pw(add(vec![f(Sin, &b), neg(one.clone())]), &c),
                ]),
                mul(vec![a.clone(), pw(neg(pw(f(Cos, &b), &two)), &c)]),
                add(vec![f(Sin, &b), one.clone()]),
                add(vec![f(Sin, &b), neg(one.clone())]),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(f(Sinh, &b), &c),
                    pw(f(Cosh, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Tanh, &b), &c)]),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![a.clone(), pw(f(Tanh, &b), &c), pw(f(Cosh, &b), &c)]),
                mul(vec![a.clone(), pw(f(Sinh, &b), &c)]),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![a.clone(), pw(f(Coth, &b), &c), pw(f(Sinh, &b), &c)]),
                mul(vec![a.clone(), pw(f(Cosh, &b), &c)]),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(f(Tanh, &b), &c),
                    pw(f(Sinh, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Cosh, &b), &minus(&c))]),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![
                    a.clone(),
                    pw(f(Coth, &b), &c),
                    pw(f(Cosh, &b), &minus(&c)),
                ]),
                mul(vec![a.clone(), pw(f(Sinh, &b), &minus(&c))]),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![a.clone(), pw(f(Coth, &b), &c), pw(f(Tanh, &b), &c)]),
                a.clone(),
                one.clone(),
                one.clone(),
            ),
            (
                mul(vec![
                    c.clone(),
                    add(vec![f(Tanh, &a), f(Tanh, &b)]),
                    inv(add(vec![one.clone(), mul(vec![f(Tanh, &a), f(Tanh, &b)])])),
                ]),
                mul(vec![f(Tanh, &add(vec![a.clone(), b.clone()])), c.clone()]),
                one.clone(),
                one.clone(),
            ),
        ];
        let ab = add(vec![a.clone(), b.clone()]);
        let amb = add(vec![a.clone(), neg(b.clone())]);
        let cm = |x: Vec<Expr>| {
            let mut v = vec![c.clone()];
            v.extend(x);
            mul(v)
        };
        let add_m = vec![
            (
                add(vec![
                    cm(vec![f(Sin, &a), f(Cos, &b)]),
                    cm(vec![f(Cos, &a), f(Sin, &b)]),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Sin, &ab), c.clone()]), d.clone()]),
            ),
            (
                add(vec![
                    cm(vec![f(Cos, &a), f(Cos, &b)]),
                    neg(cm(vec![f(Sin, &a), f(Sin, &b)])),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Cos, &ab), c.clone()]), d.clone()]),
            ),
            (
                add(vec![
                    cm(vec![f(Sin, &a), f(Cos, &b)]),
                    neg(cm(vec![f(Cos, &a), f(Sin, &b)])),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Sin, &amb), c.clone()]), d.clone()]),
            ),
            (
                add(vec![
                    cm(vec![f(Cos, &a), f(Cos, &b)]),
                    cm(vec![f(Sin, &a), f(Sin, &b)]),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Cos, &amb), c.clone()]), d.clone()]),
            ),
            (
                add(vec![
                    cm(vec![f(Sinh, &a), f(Cosh, &b)]),
                    cm(vec![f(Sinh, &b), f(Cosh, &a)]),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Sinh, &ab), c.clone()]), d.clone()]),
            ),
            (
                add(vec![
                    cm(vec![f(Cosh, &a), f(Cosh, &b)]),
                    cm(vec![f(Sinh, &a), f(Sinh, &b)]),
                    d.clone(),
                ]),
                add(vec![mul(vec![f(Cosh, &ab), c.clone()]), d.clone()]),
            ),
        ];
        let bc = add(vec![b.clone(), c.clone()]);
        let am = |x: Expr| mul(vec![a.clone(), x]);
        let sq = |x: Expr| pw(x, &two);
        let identity = vec![
            (
                am(sq(f(Sin, &b))),
                add(vec![a.clone(), neg(am(sq(f(Cos, &b))))]),
            ),
            (
                am(sq(f(Tan, &b))),
                add(vec![am(sq(inv(f(Cos, &b)))), neg(a.clone())]),
            ),
            (
                am(sq(f(Cot, &b))),
                add(vec![am(sq(inv(f(Sin, &b)))), neg(a.clone())]),
            ),
            (
                am(f(Sin, &bc)),
                am(add(vec![
                    mul(vec![f(Sin, &b), f(Cos, &c)]),
                    mul(vec![f(Sin, &c), f(Cos, &b)]),
                ])),
            ),
            (
                am(f(Cos, &bc)),
                am(add(vec![
                    mul(vec![f(Cos, &b), f(Cos, &c)]),
                    neg(mul(vec![f(Sin, &b), f(Sin, &c)])),
                ])),
            ),
            (
                am(f(Tan, &bc)),
                am(mul(vec![
                    add(vec![f(Tan, &b), f(Tan, &c)]),
                    inv(add(vec![
                        one.clone(),
                        neg(mul(vec![f(Tan, &b), f(Tan, &c)])),
                    ])),
                ])),
            ),
            (
                am(sq(f(Sinh, &b))),
                add(vec![am(sq(f(Cosh, &b))), neg(a.clone())]),
            ),
            (
                am(sq(f(Tanh, &b))),
                add(vec![a.clone(), neg(am(sq(inv(f(Cosh, &b)))))]),
            ),
            (
                am(sq(f(Coth, &b))),
                add(vec![a.clone(), am(sq(inv(f(Sinh, &b))))]),
            ),
            (
                am(f(Sinh, &bc)),
                am(add(vec![
                    mul(vec![f(Sinh, &b), f(Cosh, &c)]),
                    mul(vec![f(Sinh, &c), f(Cosh, &b)]),
                ])),
            ),
            (
                am(f(Cosh, &bc)),
                am(add(vec![
                    mul(vec![f(Cosh, &b), f(Cosh, &c)]),
                    mul(vec![f(Sinh, &b), f(Sinh, &c)]),
                ])),
            ),
            (
                am(f(Tanh, &bc)),
                am(mul(vec![
                    add(vec![f(Tanh, &b), f(Tanh, &c)]),
                    inv(add(vec![one.clone(), mul(vec![f(Tanh, &b), f(Tanh, &c)])])),
                ])),
            ),
        ];
        let ad = mul(vec![a.clone(), d.clone()]);
        let adm = |x: Expr| mul(vec![a.clone(), d.clone(), x]);
        let artifacts = vec![
            (
                add(vec![a.clone(), neg(am(sq(f(Cos, &b)))), c.clone()]),
                add(vec![am(sq(f(Sin, &b))), c.clone()]),
                Cos,
            ),
            (
                add(vec![a.clone(), neg(am(sq(inv(f(Cos, &b))))), c.clone()]),
                add(vec![neg(am(sq(f(Tan, &b)))), c.clone()]),
                Cos,
            ),
            (
                add(vec![a.clone(), neg(am(sq(inv(f(Sin, &b))))), c.clone()]),
                add(vec![neg(am(sq(f(Cot, &b)))), c.clone()]),
                Sin,
            ),
            (
                add(vec![a.clone(), neg(am(sq(f(Cosh, &b)))), c.clone()]),
                add(vec![neg(am(sq(f(Sinh, &b)))), c.clone()]),
                Cosh,
            ),
            (
                add(vec![a.clone(), neg(am(sq(inv(f(Cosh, &b))))), c.clone()]),
                add(vec![am(sq(f(Tanh, &b))), c.clone()]),
                Cosh,
            ),
            (
                add(vec![a.clone(), am(sq(inv(f(Sinh, &b)))), c.clone()]),
                add(vec![am(sq(f(Coth, &b))), c.clone()]),
                Sinh,
            ),
            (
                add(vec![ad.clone(), neg(adm(sq(f(Cos, &b)))), c.clone()]),
                add(vec![adm(sq(f(Sin, &b))), c.clone()]),
                Cos,
            ),
            (
                add(vec![ad.clone(), neg(adm(sq(inv(f(Cos, &b))))), c.clone()]),
                add(vec![neg(adm(sq(f(Tan, &b)))), c.clone()]),
                Cos,
            ),
            (
                add(vec![ad.clone(), neg(adm(sq(inv(f(Sin, &b))))), c.clone()]),
                add(vec![neg(adm(sq(f(Cot, &b)))), c.clone()]),
                Sin,
            ),
            (
                add(vec![ad.clone(), neg(adm(sq(f(Cosh, &b)))), c.clone()]),
                add(vec![neg(adm(sq(f(Sinh, &b)))), c.clone()]),
                Cosh,
            ),
            (
                add(vec![ad.clone(), neg(adm(sq(inv(f(Cosh, &b))))), c.clone()]),
                add(vec![adm(sq(f(Tanh, &b))), c.clone()]),
                Cosh,
            ),
            (
                add(vec![ad.clone(), adm(sq(inv(f(Sinh, &b)))), c.clone()]),
                add(vec![adm(sq(f(Coth, &b))), c.clone()]),
                Sinh,
            ),
        ];
        Ok(TrigPats {
            a,
            b,
            c,
            d,
            division,
            add: add_m,
            identity,
            artifacts,
        })
    }
    fn tp_dotrig(a: &Expr, b: &Expr) -> bool {
        std::mem::discriminant(a.node()) == std::mem::discriminant(b.node())
            && ((has_func(a, is_trig) && has_func(b, is_trig))
                || (has_func(a, is_hyp) && has_func(b, is_hyp)))
    }
    fn tp_fpowxgpow(
        &self,
        expr: &Expr,
        f: Func,
        g: Func,
        neg_rexp: bool,
        h: Option<Func>,
        neg_rexph: bool,
    ) -> Expr {
        let mut fargs: Vec<(Expr, Expr)> = vec![];
        let mut gargs: Vec<(Expr, Expr)> = vec![];
        let mut args = vec![];
        let add_to = |v: &mut Vec<(Expr, Expr)>, k: &Expr, e: &Expr| match v
            .iter_mut()
            .find(|(x, _)| x == k)
        {
            Some(slot) => slot.1 = self.add_(vec![slot.1.clone(), e.clone()]),
            None => v.push((k.clone(), e.clone())),
        };
        for x in sympy_args(expr) {
            let isfg = matches!(x.node(), Node::Func(h, _) if *h == f || *h == g);
            if matches!(x.node(), Node::Pow(_)) || isfg {
                let (b, e) = self.as_base_exp(&x);
                if facts(&b).positive() == Some(true) || facts(&e).integer() == Some(true) {
                    if let Node::Func(bf, ba) = b.node() {
                        if *bf == f {
                            add_to(&mut fargs, &ba[0], &e);
                            continue;
                        } else if *bf == g {
                            add_to(&mut gargs, &ba[0], &e);
                            continue;
                        }
                    }
                }
            }
            args.push(x);
        }
        let common: Vec<Expr> = fargs
            .iter()
            .filter(|(k, _)| gargs.iter().any(|(j, _)| j == k))
            .map(|(k, _)| k.clone())
            .collect();
        let mut hit = false;
        for key in common {
            let fi = fargs.iter().position(|(k, _)| *k == key).expect("present");
            let gi = gargs.iter().position(|(k, _)| *k == key).expect("present");
            let fe = fargs[fi].1.clone();
            let ge = gargs[gi].1.clone();
            let rge = if neg_rexp { self.neg_(&ge) } else { ge.clone() };
            if fe == rge {
                fargs.remove(fi);
                gargs.remove(gi);
                let hk = match h {
                    Some(h) => self.func_(h, vec![key.clone()]),
                    None => self.one(),
                };
                let he = if neg_rexph { self.neg_(&fe) } else { fe };
                args.push(self.pow_(&hk, &he));
                hit = true;
            }
        }
        if !hit {
            return expr.clone();
        }
        for (k, e) in fargs.into_iter().rev() {
            args.push(self.pow_(&self.func_(f, vec![k]), &e));
        }
        for (k, e) in gargs.into_iter().rev() {
            args.push(self.pow_(&self.func_(g, vec![k]), &e));
        }
        self.mul_(args)
    }
    fn tp_match_div_rewrite(&self, expr: &Expr, i: usize) -> Option<Expr> {
        use Func::*;
        let r = |f, g, ne, h, nh| Some(self.tp_fpowxgpow(expr, f, g, ne, h, nh));
        match i {
            0 => r(Sin, Cos, true, Some(Tan), false),
            1 => r(Tan, Cos, false, Some(Sin), false),
            2 => r(Cot, Sin, false, Some(Cos), false),
            3 => r(Tan, Sin, true, Some(Cos), true),
            4 => r(Cot, Cos, true, Some(Sin), true),
            5 => r(Cot, Tan, false, None, false),
            8 => r(Sinh, Cosh, true, Some(Tanh), false),
            9 => r(Tanh, Cosh, false, Some(Sinh), false),
            10 => r(Coth, Sinh, false, Some(Cosh), false),
            11 => r(Tanh, Sinh, true, Some(Cosh), true),
            12 => r(Coth, Cosh, true, Some(Sinh), true),
            13 => r(Coth, Tanh, false, None, false),
            _ => None,
        }
    }
    fn tp_get(m: &Repl, k: &Expr) -> Option<Expr> {
        m.0.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone())
    }
    fn tp_subs(&self, e: &Expr, m: &Repl) -> Result<Expr> {
        self.subs_dict(e, &m.0)
    }
    fn tp_trigsimp(&self, p: &TrigPats, expr: &Expr, deep: bool) -> Result<Expr> {
        if has_trigs(expr) {
            return self.tp_trigsimp_inner(p, expr, deep);
        }
        Ok(expr.clone())
    }
    fn tp_trigsimp_inner(&self, p: &TrigPats, expr: &Expr, deep: bool) -> Result<Expr> {
        let (a, b, c, d) = (&p.a, &p.b, &p.c, &p.d);
        let mut expr = expr.clone();
        if matches!(expr.node(), Node::Mul(_)) {
            if !crate::assume::commutes(&expr) {
                let (com, nc) = self.args_cnc_split(&expr);
                let t = self.tp_trigsimp(p, &self.mul_(com), deep)?;
                expr = self.mul_(vec![t, self.mul_(nc)]);
            } else {
                for (i, (pattern, simp, ok1, ok2)) in p.division.iter().enumerate() {
                    if !Self::tp_dotrig(&expr, pattern) {
                        continue;
                    }
                    if let Some(newexpr) = self.tp_match_div_rewrite(&expr, i) {
                        if newexpr != expr {
                            expr = newexpr;
                            break;
                        }
                        continue;
                    }
                    // use SymPy matching instead
                    let Some(res) = self.pattern_match(&expr, pattern, false)? else {
                        continue;
                    };
                    if res.0.is_empty() {
                        continue;
                    }
                    let Some(rc) = Self::tp_get(&res, c).filter(|v| !v.is_zero()) else {
                        continue;
                    };
                    if facts(&rc).integer() != Some(true) {
                        if facts(&self.tp_subs(ok1, &res)?).positive() != Some(true) {
                            continue;
                        }
                        if facts(&self.tp_subs(ok2, &res)?).positive() != Some(true) {
                            continue;
                        }
                    }
                    // if "a" contains any of trig or hyperbolic funcs with
                    // argument "b" then skip the simplification
                    let ra = Self::tp_get(&res, a).unwrap_or_else(|| self.zero());
                    let rb = Self::tp_get(&res, b);
                    let clash = post_order(std::slice::from_ref(&ra)).iter().any(|w| {
                        matches!(w.node(), Node::Func(f, x) if (is_trig(*f) || is_hyp(*f)) && Some(&x[0]) == rb.as_ref())
                    });
                    if clash {
                        continue;
                    }
                    expr = self.tp_subs(simp, &res)?;
                    break;
                }
            }
        }
        if matches!(expr.node(), Node::Add(_)) {
            let old_args = sympy_args(&expr);
            let mut args = vec![];
            for term in &old_args {
                let (term, nc) = if !crate::assume::commutes(term) {
                    let (com, nc) = self.args_cnc_split(term);
                    (self.mul_(com), self.mul_(nc))
                } else {
                    (term.clone(), self.one())
                };
                let mut term = self.tp_trigsimp(p, &term, deep)?;
                for (pattern, result) in &p.identity {
                    if let Some(res) = self.pattern_match(&term, pattern, false)? {
                        term = self.tp_subs(result, &res)?;
                        break;
                    }
                }
                args.push(self.mul_(vec![term, nc]));
            }
            if args != old_args {
                let e = self.add_(args);
                let ex = self.expand_(&e);
                // min(expr, expand(expr), key=count_ops)
                expr = if self.count_ops(&ex) < self.count_ops(&e) {
                    ex
                } else {
                    e
                };
            }
            if matches!(expr.node(), Node::Add(_)) {
                for (pattern, result) in &p.add {
                    if !Self::tp_dotrig(&expr, pattern) {
                        continue;
                    }
                    expr = self.tr10i(&expr)?;
                    if has_func(&expr, is_hyp) {
                        let Some(res) = self.pattern_match(&expr, pattern, false)? else {
                            continue;
                        };
                        let (Some(ra), Some(rb)) = (Self::tp_get(&res, a), Self::tp_get(&res, b))
                        else {
                            continue;
                        };
                        let rd = Self::tp_get(&res, d).unwrap_or_else(|| self.zero());
                        let clash = post_order(std::slice::from_ref(&rd)).iter().any(|w| {
                            matches!(w.node(), Node::Func(f, x) if (is_trig(*f) || is_hyp(*f)) && (x[0] == ra || x[0] == rb))
                        });
                        if clash {
                            continue;
                        }
                        expr = self.tp_subs(result, &res)?;
                        break;
                    }
                }
            }
            // Reduce any lingering artifacts
            for (pattern, result, ex) in &p.artifacts {
                if !Self::tp_dotrig(&expr, pattern) {
                    continue;
                }
                let prop: Arc<dyn WildProperty> = Arc::new(NoFunc(*ex));
                let a_t = self.wild("a", &[], vec![], vec![prop])?;
                let pattern = self.subs_(pattern, a, &a_t)?;
                let result = self.subs_(result, a, &a_t)?;
                let mut m = self.pattern_match(&expr, &pattern, false)?;
                let mut was: Option<Expr> = None;
                while let Some(mm) = m.as_ref().filter(|mm| !mm.0.is_empty()) {
                    if was.as_ref() == Some(&expr) {
                        break;
                    }
                    was = Some(expr.clone());
                    let ma = Self::tp_get(mm, &a_t).unwrap_or_else(|| self.zero());
                    let mc = Self::tp_get(mm, c).unwrap_or_else(|| self.zero());
                    if ma.is_zero()
                        || sympy_args(&mc).contains(&self.neg_(&ma))
                        || self.add_(vec![ma.clone(), mc.clone()]).is_zero()
                    {
                        break;
                    }
                    if let Some(md) = Self::tp_get(mm, d) {
                        if self
                            .add_(vec![self.mul_(vec![ma.clone(), md]), mc.clone()])
                            .is_zero()
                        {
                            break;
                        }
                    }
                    expr = self.tp_subs(&result, mm)?;
                    let mut next =
                        self.pattern_match(&expr, &pattern, false)?.ok_or_else(|| {
                            crate::Error::Attribute(
                                "'NoneType' object has no attribute 'setdefault'".into(),
                            )
                        })?;
                    if Self::tp_get(&next, c).is_none() {
                        next.insert(c, &self.zero());
                    }
                    m = Some(next);
                }
            }
        } else if matches!(expr.node(), Node::Mul(_) | Node::Pow(_))
            || (deep && !expr.args().is_empty())
        {
            let new = sympy_args(&expr)
                .iter()
                .map(|x| self.tp_trigsimp(p, x, deep))
                .collect::<Result<Vec<_>>>()?;
            expr = self.rebuild(expr.node(), new)?;
        }
        // the exponential form, if it factors
        if has_trigs(&expr) {
            let exps = |e: &Expr| -> Vec<Expr> {
                post_order(std::slice::from_ref(e))
                    .into_iter()
                    .filter(|n| {
                        matches!(n.node(), Node::Func(Func::Exp, _))
                            || matches!(n.node(), Node::Pow([b, _]) if matches!(b.node(), Node::Special(Special::E)))
                    })
                    .collect()
            };
            let e0 = exps(&expr);
            let mut new = if deep {
                self.rewrite(&expr, crate::rewrite::Target::Exp)?
            } else {
                self.rewrite_node(&expr, &sympy_args(&expr), crate::rewrite::Target::Exp)?
                    .unwrap_or_else(|| expr.clone())
            };
            let fnew = self.factor(&new, &[])?;
            if fnew != new && self.count_ops(&fnew) < self.count_ops(&new) {
                new = fnew;
            }
            if exps(&new).iter().all(|x| e0.contains(x)) {
                expr = new;
            }
        }
        Ok(expr)
    }
}
