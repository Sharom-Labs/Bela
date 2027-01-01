//! `trigsimp` (the `matching` method, `futrig`, and the `fu` method),
//! `_trigsimp_inverse` and `exptrigsimp`.
//!
//! Ported from SymPy 1.14 (`sympy/simplify/trigsimp.py`), Copyright (c)
//! SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::fu::{
    Dict, Strat, func_of, greedy, has_hyp, has_trig, has_where, ident, is_hyp, is_trig, leaf,
    nodes, trig_count,
};
use crate::Result;
use crate::assume::facts;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::fu::product_rules::Tr8Memo;
use crate::order::sympy_args;
use crate::per_node::PerNode;
use crate::rewrite::Target;
use std::cell::RefCell;

thread_local! {
    /// `futrig`'s rule tree applied to one node: `simplify` runs `trigsimp`
    /// on several forms of an expression, which share their subexpressions.
    static FUTRIG: crate::build::memo::Memo<(), Result<Expr>> = Default::default();
}

/// Empty the `futrig` memo.
pub(crate) fn clear_memo() {
    crate::build::memo::clear(&FUTRIG);
}

/// `_is_Expr(e)`.
fn is_expr_tree(e: &Expr) -> bool {
    fn search(e: &Expr, known: &mut PerNode<()>) -> bool {
        if known.get(e).is_some() {
            return true;
        }
        let all = match e.node() {
            Node::Compound(Compound::Derivative, a) => search(&a[0], known),
            _ => Context::is_expr_node(e) && e.args().iter().all(|a| search(a, known)),
        };
        if all && !e.args().is_empty() {
            known.keep(e, &());
        }
        all
    }
    search(e, &mut PerNode::default())
}

/// RR-to-QQ factorization would have to materialize an integer shift
/// outside the coefficient backend's range. Isolate unrelated additive
/// terms in that domain; keep 1.14's ordinary finite Fu normal forms.
fn needs_coefficient_isolation(e: &Expr) -> bool {
    has_where(e, |term| {
        matches!(term.as_number(), Some(crate::Number::Float(value))
            if value.mpf().exp.abs().to_i64().is_none())
    })
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TrigsimpContext {
    /// `trigsimp(expr, inverse, method=method)` for the `matching` and
    /// `fu` methods: the implementation `install` registers for
    /// `Context::trigsimp` (`crate::ext::simplify`).
    fn trigsimp_run(&self, e: &Expr, method: &str, inverse: bool) -> Result<Expr>;
    /// `trigsimp(e, method=method)`, for the inner calls of
    /// `trigsimp(old=True)`.
    fn trigsimp_method(&self, e: &Expr, method: &str) -> Result<Expr>;
    fn trigsimp_(&self, e: &Expr, method: &str, inverse: bool) -> Result<Expr>;
    /// `futrig(e, hyper=hyper)`.
    fn futrig(&self, e: &Expr, hyper: bool) -> Result<Expr>;
    /// `exptrigsimp(expr)`.
    fn exptrigsimp(&self, expr: &Expr) -> Result<Expr>;
}

impl TrigsimpContext for crate::Context {
    fn trigsimp_run(&self, e: &Expr, method: &str, inverse: bool) -> Result<Expr> {
        self.check(e)?;
        self.trigsimp_(e, method, inverse)
    }
    fn trigsimp_method(&self, e: &Expr, method: &str) -> Result<Expr> {
        self.trigsimp_(e, method, false)
    }
    fn trigsimp_(&self, e: &Expr, method: &str, inverse: bool) -> Result<Expr> {
        // `Relational._eval_trigsimp`
        if let Node::Compound(k, a) = e.node() {
            if k.is_relational() {
                let l = self.trigsimp_(&a[0], method, false)?;
                let r = self.trigsimp_(&a[1], method, false)?;
                return self.rebuild(e.node(), vec![l, r]);
            }
        }
        let r = match method {
            "matching" => self.futrig(e, true)?,
            "fu" => self.fu_(e)?,
            "none" => e.clone(),
            "groebner" => self.trigsimp_groebner_deep(
                e,
                &[],
                false,
                bela_polys::orderings::MonomialOrder::Grlex,
                false,
            )?,
            "combined" => {
                let hints = [
                    super::trigsimp_groebner::TrigHint::N(2),
                    super::trigsimp_groebner::TrigHint::Func(Func::Tan),
                ];
                let g = self.trigsimp_groebner_deep(
                    e,
                    &hints,
                    false,
                    bela_polys::orderings::MonomialOrder::Grlex,
                    true,
                )?;
                self.futrig(&g, true)?
            }
            "old" => self.trigsimp_old(
                e,
                false,
                super::trigsimp_old::OldMethod::Matching,
                &|v| self.trigsimp_(v, "matching", false),
                &super::trigsimp_old::OldGroebner::default(),
            )?,
            _ => {
                return Err(crate::error::Error::Unsupported(format!(
                    "trigsimp: unknown method {method}"
                )));
            }
        };
        if inverse {
            return self.trigsimp_inverse(&r);
        }
        Ok(r)
    }
    fn futrig(&self, e: &Expr, hyper: bool) -> Result<Expr> {
        #[cfg(feature = "fu-profile")]
        let _profile = crate::fu_profile::Span::new("futrig", 0, e);
        if e.args().is_empty() {
            return Ok(e.clone());
        }
        let old = e.clone();
        let tr8_memo = RefCell::new(Tr8Memo::for_traversal(e));
        let mut e = self.bu_pure(e, &mut |x| self.futrig_one_memo(x, &tr8_memo))?;
        if hyper && has_hyp(&e) {
            let (independent, active) = if matches!(e.node(), Node::Add(_))
                && !e.maybe_nc()
                && needs_coefficient_isolation(&e)
            {
                let (independent, active) = self.futrig_split_add(&e, true)?;
                (Some(independent), active)
            } else {
                (None, e.clone())
            };
            let (t, back) = self.hyper_as_trig(&active)?;
            let t = self.bu_pure(&t, &mut |x| self.futrig_one_memo(x, &tr8_memo))?;
            e = self.hyper_as_trig_back(&t, &back)?;
            if let Some(independent) = independent {
                e = self.add_(vec![independent, e]);
            }
        }
        if e != old && matches!(e.node(), Node::Mul(_)) {
            let a0 = sympy_args(&e)[0].clone();
            if matches!(
                a0.as_number(),
                Some(crate::Number::Integer(_) | crate::Number::Rational(_))
            ) {
                let (c, r) = self.as_coeff_mul(&e);
                e = self.py_mul(&c.expr(self), &r)?;
            }
        }
        Ok(e)
    }
    fn exptrigsimp(&self, expr: &Expr) -> Result<Expr> {
        self.check(expr)?;
        self.exptrigsimp_(expr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TrigsimpContextInternal {
    /// `_eapply(func, e, cond)`.
    fn eapply(
        &self,
        func: &dyn Fn(&Expr) -> Result<Expr>,
        e: &Expr,
        cond: Option<&dyn Fn(&Expr) -> bool>,
    ) -> Result<Expr>;
    /// Master's `_split_add`: leave unrelated additive terms out of Fu's
    /// factorization trials, while keeping numeric terms, shared symbolic
    /// coefficients and related exponentials available for identities.
    fn futrig_split_add(&self, e: &Expr, hyper: bool) -> Result<(Expr, Expr)>;
    /// `_futrig(e)`.
    fn futrig_one_memo(&self, e: &Expr, tr8_memo: &RefCell<Tr8Memo>) -> Result<Expr>;
    fn futrig_one(&self, e: &Expr, tr8_memo: &RefCell<Tr8Memo>) -> Result<Expr>;
    /// `_trigsimp_inverse(rv)`.
    fn trigsimp_inverse(&self, rv: &Expr) -> Result<Expr>;
    fn trigsimp_inverse_f(&self, rv: &Expr) -> Result<Expr>;
    fn exptrigsimp_(&self, expr: &Expr) -> Result<Expr>;
    fn exptrigsimp_f(&self, rv: &Expr) -> Result<Expr>;
    /// `trigsimp` for `simplify` (`deep=True` is ignored by SymPy).
    fn trigsimp_for_simplify(&self, e: &Expr) -> Result<Expr>;
}

impl TrigsimpContextInternal for crate::Context {
    fn eapply(
        &self,
        func: &dyn Fn(&Expr) -> Result<Expr>,
        e: &Expr,
        cond: Option<&dyn Fn(&Expr) -> bool>,
    ) -> Result<Expr> {
        if !Self::is_expr_node(e) {
            return Ok(e.clone());
        }
        if is_expr_tree(e) || e.args().is_empty() {
            return func(e);
        }
        let mut new = vec![];
        for ei in sympy_args(e) {
            if cond.is_none_or(|c| c(&ei)) {
                new.push(self.eapply(func, &ei, None)?);
            } else {
                new.push(ei);
            }
        }
        self.rebuild(e.node(), new)
    }
    fn futrig_split_add(&self, e: &Expr, hyper: bool) -> Result<(Expr, Expr)> {
        let has_class: fn(&Expr) -> bool = if hyper { has_hyp } else { has_trig };
        let is_class: fn(&Expr) -> bool = if hyper { is_hyp } else { is_trig };
        let terms = sympy_args(e);
        let mut coefficients = vec![];
        let mut symbols = crate::hash::ExprSet::default();
        for term in terms.iter().filter(|term| has_class(term)) {
            let coefficient = if matches!(term.node(), Node::Mul(_)) {
                self.mul_(
                    sympy_args(term)
                        .into_iter()
                        .filter(|arg| !has_class(arg))
                        .collect(),
                )
            } else {
                self.one()
            };
            coefficients.push(coefficient);
            for atom in crate::traverse::post_order(std::slice::from_ref(term)) {
                if is_class(&atom) {
                    symbols.extend(self.free_symbols(&atom.args()[0]));
                }
            }
        }
        let related_exp = |term: &Expr| {
            has_where(term, |atom| {
                let argument = match atom.node() {
                    Node::Func(Func::Exp, args) => &args[0],
                    Node::Pow([base, exponent])
                        if matches!(base.node(), Node::Special(Special::E)) =>
                    {
                        exponent
                    }
                    _ => return false,
                };
                !self.free_symbols(argument).is_disjoint(&symbols)
                    && (hyper
                        || has_where(argument, |node| {
                            matches!(node.node(), Node::Special(Special::ImaginaryUnit))
                        }))
            })
        };
        let (mut independent, mut active) = (vec![], vec![]);
        for term in terms {
            let mut related =
                has_class(&term) || crate::assume::is_number(&term) || related_exp(&term);
            if !related {
                for coefficient in &coefficients {
                    if crate::assume::is_number(&self.py_div(&term, coefficient)?) {
                        related = true;
                        break;
                    }
                }
            }
            if related {
                active.push(term);
            } else {
                independent.push(term);
            }
        }
        Ok((self.add_(independent), self.add_(active)))
    }
    fn futrig_one_memo(&self, e: &Expr, tr8_memo: &RefCell<Tr8Memo>) -> Result<Expr> {
        if !has_trig(e) {
            return Ok(e.clone());
        }
        // An answer that numbered Dummies isn't kept: a hit would skip
        // numbering them.
        let dummies = crate::expr::dummy_count();
        crate::build::memo::memoized_if(
            &FUTRIG,
            4096,
            self,
            e,
            (),
            || self.futrig_one(e, tr8_memo),
            |r| r.is_ok() && crate::expr::dummy_count() == dummies,
        )
    }
    fn futrig_one(&self, e: &Expr, tr8_memo: &RefCell<Tr8Memo>) -> Result<Expr> {
        if !has_trig(e) {
            return Ok(e.clone());
        }
        let additive =
            matches!(e.node(), Node::Add(_)) && !e.maybe_nc() && needs_coefficient_isolation(e);
        let (coeff, e) = if additive {
            let (independent, active) = self.futrig_split_add(e, false)?;
            (Some(independent), active)
        } else if let Node::Mul(_) = e.node() {
            // `e.as_independent(TrigonometricFunction)`
            if e.maybe_nc() {
                // Noncommutative factors: dependent from the first one
                // that depends on.
                let (c, nc) = self.args_cnc_split(e);
                let (mut dep, mut indep): (Vec<Expr>, Vec<Expr>) =
                    c.into_iter().partition(has_trig);
                if let Some(i) = nc.iter().position(has_trig) {
                    indep.extend_from_slice(&nc[..i]);
                    dep.extend_from_slice(&nc[i..]);
                } else {
                    indep.extend(nc.iter().cloned());
                }
                let dep = if nc.is_empty() {
                    self.unevaluated_mul(dep)
                } else {
                    self.mul_unevaluated(dep)?
                };
                (Some(self.mul_(indep)), dep)
            } else {
                let (dep, indep): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(e).into_iter().partition(has_trig);
                (Some(self.mul_(indep)), self.unevaluated_mul(dep))
            }
        } else {
            (None, e.clone())
        };
        let lops = |x: &Expr| {
            #[cfg(feature = "fu-profile")]
            let _profile = crate::fu_profile::Span::new("lops", 0, x);
            #[cfg(feature = "fu-profile")]
            let key = vec![
                crate::fu_profile::run("L", 0, x, || trig_count(x)) as f64,
                crate::fu_profile::run("count_ops", 0, x, || self.count_ops(x)) as f64,
                crate::fu_profile::run("nodes", 0, x, || nodes(x)),
                x.args().len() as f64,
                f64::from(matches!(x.node(), Node::Add(_))),
            ];
            #[cfg(feature = "fu-profile")]
            return key;
            #[cfg(not(feature = "fu-profile"))]
            vec![
                trig_count(x) as f64,
                self.count_ops(x) as f64,
                nodes(x),
                x.args().len() as f64,
                f64::from(matches!(x.node(), Node::Add(_))),
            ]
        };
        let trigs = |x: &Expr| has_trig(x);
        let trigs: &dyn Fn(&Expr) -> bool = &trigs;
        let ea = move |f: &dyn Fn(&Expr) -> Result<Expr>, x: &Expr| self.eapply(f, x, Some(trigs));
        let factor = |x: &Expr| self.fu_factor(x);
        let mexpand = |x: &Expr| Ok(self.mexpand_(x));
        let expand_mul = |x: &Expr| Ok(self.expand_mul_deep(x));
        let tree = Strat::Min(vec![
            ident(),
            Strat::Chain(vec![
                leaf(|x| self.tr3(x)),
                leaf(|x| self.tr1(x)),
                leaf(|x| self.tr12(x, true)),
                leaf(move |x| ea(&factor, x)),
                leaf(|x| self.tr2(x)),
                Strat::Min(vec![ident(), leaf(move |x| ea(&mexpand, x))]),
                leaf(|x| self.tr2i(x, false)),
                leaf(move |x| ea(&|i| self.fu_factor(&self.fu_normal(i)), x)),
                leaf(|x| self.tr14(x, true)),
                leaf(|x| self.tr5(x, 4, false)),
                leaf(|x| self.tr10(x, true)),
                leaf(|x| self.tr11(x, None)),
                leaf(|x| self.tr11_(x)),
                leaf(|x| self.tr6(x, 4, false)),
                leaf(move |x| ea(&factor, x)),
                leaf(|x| self.tr14(x, true)),
                Strat::Min(vec![ident(), leaf(move |x| ea(&mexpand, x))]),
                leaf(|x| self.tr10i(x)),
                leaf(|x| self.trmorrie(x)),
                Strat::Min(vec![
                    ident(),
                    leaf(|x| self.tr8_shared(x, true, &mut tr8_memo.borrow_mut())),
                ]),
                Strat::Min(vec![ident(), leaf(|x| self.tr2i(&self.tr2(x)?, false))]),
                Strat::Min(vec![
                    leaf(move |x| ea(&expand_mul, &self.tr5(x, 4, false)?)),
                    leaf(move |x| ea(&expand_mul, &self.tr15(x, 4, false)?)),
                ]),
                Strat::Min(vec![
                    leaf(move |x| ea(&expand_mul, &self.tr6(x, 4, false)?)),
                    leaf(move |x| ea(&expand_mul, &self.tr16(x, 4, false)?)),
                ]),
                leaf(|x| self.tr111(x)),
                Strat::Min(vec![ident(), leaf(|x| self.tr2i(x, false))]),
                Strat::Min(vec![
                    ident(),
                    leaf(move |x| ea(&expand_mul, &self.tr22(x, 4, false)?)),
                ]),
                leaf(|x| self.tr1(x)),
                leaf(|x| self.tr2(x)),
                leaf(|x| self.tr2i(x, false)),
                Strat::Min(vec![
                    ident(),
                    leaf(move |x| {
                        ea(
                            &|i| Ok(self.factor_terms(i, false, false, true)),
                            &self.tr12(x, true)?,
                        )
                    }),
                ]),
            ]),
        ]);
        let e = greedy(&tree, &e, &lops)?;
        Ok(match coeff {
            Some(c) if additive => self.add_(vec![c, e]),
            Some(c) => self.py_mul(&c, &e)?,
            None => e,
        })
    }
    fn trigsimp_inverse(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |x| self.trigsimp_inverse_f(x))
    }
    fn trigsimp_inverse_f(&self, rv: &Expr) -> Result<Expr> {
        // `Pow.inverse()` is None (for a base other than E), and
        // `isinstance(rv.args[0], None)` raises.
        if matches!(rv.node(), Node::Pow(_)) {
            return Err(crate::error::Error::Type(
                "isinstance() arg 2 must be a type, a tuple of types, or a union".into(),
            ));
        }
        let inv = match func_of(rv) {
            Some(Func::Asin) => Some(Func::Sin),
            Some(Func::Acos) => Some(Func::Cos),
            Some(Func::Atan) => Some(Func::Tan),
            Some(Func::Acot) => Some(Func::Cot),
            Some(Func::Asec) => Some(Func::Sec),
            Some(Func::Acsc) => Some(Func::Csc),
            _ => None,
        };
        if let Some(g) = inv {
            let a = &rv.args()[0];
            if func_of(a) == Some(g) {
                return Ok(a.args()[0].clone());
            }
        }
        if let Node::Func(Func::Atan2, a) = rv.node() {
            let (y, x) = (&a[0], &a[1]);
            if self.coeff_isneg(y) {
                let t = self.func_(Func::Atan2, vec![self.neg_(y), x.clone()]);
                return Ok(self.neg_(&self.trigsimp_inverse_f(&t)?));
            } else if self.coeff_isneg(x) {
                let t = self.func_(Func::Atan2, vec![y.clone(), self.neg_(x)]);
                return Ok(self.sub_(&self.special(Special::Pi), &self.trigsimp_inverse_f(&t)?));
            }
            let check = !x.args().is_empty() && !y.args().is_empty() && x.args()[0] == y.args()[0];
            if check {
                if func_of(y) == Some(Func::Sin) && func_of(x) == Some(Func::Cos) {
                    return Ok(x.args()[0].clone());
                }
                if func_of(y) == Some(Func::Cos) && func_of(x) == Some(Func::Sin) {
                    let p2 = self.div_(&self.special(Special::Pi), &self.int(2));
                    return Ok(self.sub_(&p2, &x.args()[0]));
                }
            }
        }
        Ok(rv.clone())
    }
    fn exptrigsimp_(&self, expr: &Expr) -> Result<Expr> {
        let newexpr = self.bu(expr, &mut |e| {
            let mut choices = vec![e.clone()];
            if has_where(e, |n| is_trig(n) || is_hyp(n)) {
                choices.push(self.rewrite(e, Target::Exp)?);
            }
            choices.push(self.rewrite(e, Target::Cos)?);
            let mut best = choices[0].clone();
            let mut m = self.count_ops(&best);
            for c in &choices[1..] {
                let k = self.count_ops(c);
                if k < m {
                    best = c.clone();
                    m = k;
                }
            }
            Ok(best)
        })?;
        let mut newexpr = self.bu(&newexpr, &mut |rv| self.exptrigsimp_f(rv))?;
        if has_hyp(&newexpr) {
            let (e, back) = self.hyper_as_trig(&newexpr)?;
            newexpr = self.hyper_as_trig_back(&self.tr2i(&e, false)?, &back)?;
        }
        if has_trig(&newexpr) {
            newexpr = self.tr2i(&newexpr, false)?;
        }
        let i = self.imaginary_unit();
        let has_i = |e: &Expr| has_where(e, |n| *n == i);
        if !(has_i(&newexpr) && !has_i(expr)) {
            return Ok(newexpr);
        }
        Ok(expr.clone())
    }
    fn exptrigsimp_f(&self, rv: &Expr) -> Result<Expr> {
        if !matches!(rv.node(), Node::Mul(_)) {
            return Ok(rv.clone());
        }
        if rv.maybe_nc() {
            // `as_powers_dict` loses the order of several noncommutative
            // factors: only the commutative part is simplified then.
            let (c, nc) = self.args_cnc_split(rv);
            if nc.len() > 1 {
                let f = self.exptrigsimp_f(&self.mul_(c))?;
                return Ok(self.mul_(vec![f, self.mul_(nc)]));
            }
        }
        let e1 = self.special(Special::E);
        let mut rvd: Dict<Expr> = self.powers_dict(rv);
        let mut newd = rvd.clone();
        let signlog = |expr: &Expr| -> Option<(i64, Expr)> {
            let one = |ex: &Expr| -> Option<Expr> {
                if *ex == e1 {
                    return Some(self.one());
                }
                match ex.node() {
                    Node::Func(Func::Exp, a) => Some(a[0].clone()),
                    Node::Pow([b, x]) if *b == e1 => Some(x.clone()),
                    _ => None,
                }
            };
            if let Some(x) = one(expr) {
                return Some((1, x));
            }
            one(&self.neg_(expr)).map(|x| (-1, x))
        };
        let get0 = |d: &Dict<Expr>, k: &Expr| d.get(k).cloned().unwrap_or_else(|| self.zero());
        let mut ee = get0(&rvd, &e1);
        if !rvd.contains(&e1) {
            rvd.set(e1.clone(), self.zero());
        }
        let add_to = |d: &mut Dict<Expr>, k: Expr, v: &Expr| {
            let cur = get0(d, &k);
            d.set(k, self.fa(&cur, v));
        };
        for (k, m) in rvd.0.clone() {
            if !matches!(k.node(), Node::Add(_)) {
                continue;
            }
            let ka = sympy_args(&k);
            if ka.len() != 2 {
                continue;
            }
            let c = ka[0].clone();
            let Some((sign, x)) = signlog(&self.div_(&ka[1], &c)) else {
                continue;
            };
            if x.is_zero() {
                continue;
            }
            // `(c*y)**m` is `c**m*y**m` only for an integer `m` or a positive
            // factor: `(E - 1)**(1/3)` is not `(-1)**(1/3)*(1 - E)**(1/3)`.
            let whole = facts(&m).integer() == Some(true);
            if !whole && facts(&c).positive() != Some(true) {
                continue;
            }
            add_to(&mut newd, k.clone(), &self.neg_(&m));
            let two = self.int(2);
            let target = self.div_(&self.fm(&self.neg_(&x), &m), &two);
            let sx = self.fm(&self.int(sign), &self.func_(Func::Exp, vec![x.clone()]));
            let xh = self.div_(&x, &two);
            if ee == target {
                add_to(&mut newd, e1.clone(), &self.neg_(&ee));
                ee = self.zero();
                let key = if sign == 1 {
                    self.fm(&self.fm(&two, &c), &self.func_(Func::Cosh, vec![xh]))
                } else {
                    self.fm(
                        &self.fm(&self.int(-2), &c),
                        &self.func_(Func::Sinh, vec![xh]),
                    )
                };
                add_to(&mut newd, key, &m);
            } else {
                let k2 = self.sub_(&self.one(), &sx);
                // `newd[k2]` of a defaultdict(int)
                if !newd.contains(&k2) {
                    newd.set(k2.clone(), self.zero());
                }
                if *newd.get(&k2).unwrap() == self.neg_(&m) {
                    newd.pop(&k2);
                    let key = if sign == 1 {
                        self.div_(&self.neg_(&c), &self.func_(Func::Tanh, vec![xh]))
                    } else {
                        self.fm(&self.neg_(&c), &self.func_(Func::Tanh, vec![xh]))
                    };
                    add_to(&mut newd, key, &m);
                } else {
                    add_to(&mut newd, self.fa(&self.one(), &sx), &m);
                    add_to(&mut newd, c.clone(), &m);
                }
            }
        }
        // `Mul(*[k**newd[k] for k in newd])`: the operator, so a bounds
        // base goes through `AccumBounds.__pow__` (even for exponent 1).
        let factors = newd
            .0
            .iter()
            .map(|(k, v)| self.py_pow(k, v))
            .collect::<Result<Vec<_>>>()?;
        Ok(self.mul_(factors))
    }
    fn trigsimp_for_simplify(&self, e: &Expr) -> Result<Expr> {
        self.trigsimp_(e, "matching", false)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_10.rs"));
