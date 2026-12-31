//! `gammasimp` and `combsimp` from `sympy/simplify/gammasimp.py` and
//! `sympy/simplify/combsimp.py`.
//!
//! Ported from SymPy 1.14. Copyright (c) SymPy Development Team,
//! BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use num_traits::ToPrimitive;

use crate::Result;
use crate::assume::facts;
use crate::build::num::Coeff;
use crate::build::numeric_construction::int_of;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Integer, Number};
use crate::order::{ordered, sort_key, sympy_args};
use crate::per_node::PerNode;
use crate::rewrite::Target;
use crate::traverse::post_order;

fn unsupported(m: &str) -> Error {
    Error::Unsupported(format!("gammasimp: {m}"))
}

/// At a common nonpositive integer base/order specialization, the rising
/// factorial is not the limit of a gamma quotient along the parameter's
/// slope. For example, rf(n,n) at zero is 1, not the pole ratio 1/2.
fn has_coupled_rising_factorial(c: &crate::Context, e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(|node| {
        let Node::Func(Func::RisingFactorial, args) = node.node() else {
            return false;
        };
        let (base_coefficient, base) = c.as_coeff_mul(&args[0]);
        let (order_coefficient, order) = c.as_coeff_mul(&args[1]);
        base == order
            && matches!(base.node(), Node::Symbol(_))
            && facts(&base).integer() == Some(true)
            && facts(&base).positive() != Some(true)
            && [base_coefficient, order_coefficient].iter().all(
                |k| matches!(k, Coeff::Num(Number::Integer(i)) if !i.is_zero() && !i.is_negative()),
            )
    })
}

fn is_gamma(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::Gamma, _))
}

pub use crate::build::function_shape::is_function;

/// `e.has(gamma)`.
fn has_gamma(e: &Expr) -> bool {
    post_order(std::slice::from_ref(e)).iter().any(is_gamma)
}

/// `e.count(gamma)`: the gamma nodes of the tree, repeats included.
fn count_gamma(e: &Expr, memo: &mut ExprMap<usize>) -> usize {
    if let Some(n) = memo.get(e) {
        return *n;
    }
    let n = usize::from(is_gamma(e)) + e.args().iter().map(|a| count_gamma(a, memo)).sum::<usize>();
    memo.insert(e.clone(), n);
    n
}

fn small(i: &Integer) -> Result<i64> {
    i.to_i64()
        .filter(|v| v.abs() < 100_000)
        .ok_or_else(|| unsupported("a huge integer shift"))
}

/// The `(free_symbols, functions and exponents)` invariants of
/// `compute_ST`.
type St = (ExprSet, ExprSet);

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait GammasimpContext {
    /// `gammasimp(expr)`.
    fn gammasimp(&self, expr: &Expr) -> Result<Expr>;
    /// `combsimp(expr)`.
    fn combsimp(&self, expr: &Expr) -> Result<Expr>;
}

impl GammasimpContext for crate::Context {
    fn gammasimp(&self, expr: &Expr) -> Result<Expr> {
        self.check_owned(expr)?;
        if crate::build::factorial_support::has_nonfinite_factorial(expr) {
            return Ok(expr.clone());
        }
        let expr = self.rewrite(expr, Target::Gamma { piecewise: true })?;
        let nodes = post_order(std::slice::from_ref(&expr));
        if !nodes.iter().any(is_gamma) {
            return Ok(expr);
        }
        let mut f: Vec<Expr> = nodes
            .iter()
            .filter(|n| is_function(n) && !is_gamma(n))
            .cloned()
            .collect();
        // Mask only free non-gamma functions. A function involving a
        // bound symbol changes under as_dummy and must remain visible to
        // the gamma recursion (source's intersection of Function atoms).
        let renamed = self.as_dummy(&expr)?;
        let free_functions: ExprSet = post_order(&[renamed])
            .into_iter()
            .filter(is_function)
            .collect();
        f.retain(|fi| free_functions.contains(fi));
        if f.is_empty() {
            return self.gammasimp_(&expr, false);
        }
        ordered(&mut f);
        let mut to_dum: ExprMap<Expr> = ExprMap::default();
        let mut from_dum: ExprMap<Expr> = ExprMap::default();
        for fi in &f {
            let d = self.dummy(None, &[], None)?;
            let mut args = vec![];
            for a in sympy_args(fi) {
                args.push(self.gammasimp_(&a, false)?);
            }
            let simp = self.rebuild(fi.node(), args)?;
            to_dum.insert(fi.clone(), d.clone());
            from_dum.insert(d, simp);
        }
        let d = crate::subs::xreplace(std::slice::from_ref(&expr), &to_dum)?.remove(0);
        let r = self.gammasimp_(&d, false)?;
        Ok(crate::subs::xreplace(std::slice::from_ref(&r), &from_dum)?.remove(0))
    }
    fn combsimp(&self, expr: &Expr) -> Result<Expr> {
        self.check_owned(expr)?;
        if crate::build::factorial_support::has_nonfinite_factorial(expr)
            || has_coupled_rising_factorial(self, expr)
        {
            return Ok(expr.clone());
        }
        let expr = self.rewrite(expr, Target::Gamma { piecewise: false })?;
        if post_order(std::slice::from_ref(&expr))
            .iter()
            .any(|n| is_gamma(n) && facts(&n.args()[0]).integer() != Some(true))
        {
            return self.gammasimp(&expr);
        }
        let expr = self.gammasimp_(&expr, true)?;
        self.gamma_as_comb(&expr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait GammasimpContextInternal {
    fn int_e(&self, v: i64) -> Expr;
    fn add2(&self, a: &Expr, b: &Expr) -> Expr;
    fn mul2(&self, a: &Expr, b: &Expr) -> Expr;
    fn gamma_of(&self, x: &Expr) -> Expr;
    /// `_rf(a, b)` evaluated, with an unevaluated `_rf(a, b)` replaced by
    /// `gamma(a + b)/gamma(a)`.
    fn rf_(&self, a: &Expr, b: &Expr) -> Result<Expr>;
    /// `gamma(n)` as `_rf(1, (n - 1).expand())`, with `_rf` replaced by
    /// gamma functions (the same for `as_comb` and not: the first argument
    /// is always 1).
    fn gamma_via_rf(&self, n: &Expr) -> Result<Expr>;
    /// `expr.replace(gamma, lambda n: _rf(1, (n - 1).expand())).replace(_rf, ...)`.
    fn replace_gamma_rf(&self, e: &Expr) -> Result<Expr>;
    /// `_gamma_as_comb(expr)`.
    fn gamma_as_comb(&self, expr: &Expr) -> Result<Expr>;
    fn gamma_as_comb_step(&self, rv: &Expr) -> Result<Expr>;
    /// `_gammasimp(expr, as_comb)`.
    fn gammasimp_(&self, expr: &Expr, as_comb: bool) -> Result<Expr>;
    /// `gamma_factor(x)`: a gamma factor in the shallow arguments.
    fn gamma_factor(&self, x: &Expr) -> bool;
    /// `gamma_rat(x)`: the ratios of gammas rewritten when that lowers the
    /// gamma count.
    fn gamma_rat(&self, x: &Expr) -> Result<Expr>;
    /// `rule_gamma(expr, level)`.
    fn rule_gamma(&self, expr: &Expr, level: u8, as_comb: bool) -> Result<Expr>;
    /// [`Self::rule_gamma`] with the subexpressions done so far.
    fn rule_gamma_in(
        &self,
        expr: &Expr,
        level: u8,
        as_comb: bool,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr>;
    fn rule_gamma_node(
        &self,
        expr: &Expr,
        level: u8,
        as_comb: bool,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr>;
    /// The level-4 work of `rule_gamma`: collect the gammas and the other
    /// factors, apply the reflection, duplication and multiplication
    /// theorems, absorb factors into the gammas and rebuild.
    fn rule_gamma_body(&self, expr: &Expr, as_comb: bool) -> Result<Expr>;
    /// The reflection formula `gamma(x)*gamma(1 - x) = pi/sin(pi*x)`.
    fn gs_reflect(&self, gammas: &mut Vec<Expr>, numer: &mut Vec<Expr>, denom: &mut Vec<Expr>);
    /// The duplication theorem: `gamma(2*s)/gamma(s)` to
    /// `2**(2*s - 1)*gamma(s + 1/2)/sqrt(pi)`.
    fn duplicate(
        &self,
        ng: &mut Vec<Expr>,
        dg: &mut Vec<Expr>,
        no: &mut Vec<Expr>,
        dn: &mut Vec<Expr>,
    );
    /// `_mult_thm(gammas, numer, denom)`: the multiplication theorem for
    /// runs of gammas whose arguments differ by `1/n` (mod 1).
    fn mult_thm(&self, gammas: &mut Vec<Expr>, numer: &mut Vec<Expr>) -> Result<()>;
    /// `compute_ST(expr)`.
    fn compute_st(&self, inv: &ExprMap<St>, e: &Expr) -> St;
    /// `find_fuzzy(l, x)`: the index of the first factor of `l` whose
    /// ratio to `x` is free of symbols.
    fn find_fuzzy(&self, l: &[Expr], x: &Expr, inv: &ExprMap<St>) -> Result<Option<usize>>;
    /// Absorb factors into the gammas: `x*gamma(x) -> gamma(x + 1)` and
    /// `gamma(x)/(x - 1) -> gamma(x - 1)`.
    fn absorb(
        &self,
        gammas: &mut Vec<Expr>,
        numer: &mut Vec<Expr>,
        denom: &mut Vec<Expr>,
        inv: &mut ExprMap<St>,
    ) -> Result<()>;
    /// `_run(coeffs)`: Number-class coefficients, including infinities.
    /// Keep symbolic arithmetic through Mod before accessing its rational p/q.
    fn gamma_coeff_run(&self, coeffs: &mut Vec<Expr>) -> Result<Option<(i64, Expr, Vec<Expr>)>>;
}

impl GammasimpContextInternal for crate::Context {
    fn int_e(&self, v: i64) -> Expr {
        self.int(v)
    }
    fn add2(&self, a: &Expr, b: &Expr) -> Expr {
        self.add_(vec![a.clone(), b.clone()])
    }
    fn mul2(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn gamma_of(&self, x: &Expr) -> Expr {
        self.func_(Func::Gamma, vec![x.clone()])
    }
    fn rf_(&self, a: &Expr, b: &Expr) -> Result<Expr> {
        if let Some(n) = int_of(b) {
            if n.is_zero() {
                return Ok(self.one());
            }
            let n = small(n)?;
            return Ok(if n > 0 {
                self.mul_((0..n).map(|i| self.add2(a, &self.int_e(i))).collect())
            } else {
                let d = self.mul_((1..=-n).map(|i| self.sub_(a, &self.int_e(i))).collect());
                self.div_(&self.one(), &d)
            });
        }
        if let Node::Add(_) = b.node() {
            let (c, b2) = self.as_coeff_add(b);
            if let Coeff::Num(Number::Integer(c)) = &c {
                let ce = self.number(Number::Integer(c.clone()));
                if !c.is_zero() && !c.is_negative() {
                    return Ok(self.mul2(&self.rf_(a, &b2)?, &self.rf_(&self.add2(a, &b2), &ce)?));
                } else if c.is_negative() {
                    let s = self.add2(&self.add2(a, &b2), &ce);
                    return Ok(self.div_(&self.rf_(a, &b2)?, &self.rf_(&s, &self.neg_(&ce))?));
                }
            }
        }
        if let Node::Add(_) = a.node() {
            let (c, a2) = self.as_coeff_add(a);
            if let Coeff::Num(Number::Integer(c)) = &c {
                let ce = self.number(Number::Integer(c.clone()));
                if !c.is_zero() && !c.is_negative() {
                    let num = self.mul2(&self.rf_(&a2, b)?, &self.rf_(&self.add2(&a2, b), &ce)?);
                    return Ok(self.div_(&num, &self.rf_(&a2, &ce)?));
                } else if c.is_negative() {
                    let num = self.mul2(
                        &self.rf_(&a2, b)?,
                        &self.rf_(&self.add2(&a2, &ce), &self.neg_(&ce))?,
                    );
                    let s = self.add2(&self.add2(&a2, b), &ce);
                    return Ok(self.div_(&num, &self.rf_(&s, &self.neg_(&ce))?));
                }
            }
        }
        Ok(self.div_(&self.gamma_of(&self.add2(a, b)), &self.gamma_of(a)))
    }
    fn gamma_via_rf(&self, n: &Expr) -> Result<Expr> {
        let m = self.expand_(&self.sub_(n, &self.one()));
        self.rf_(&self.one(), &m)
    }
    fn replace_gamma_rf(&self, e: &Expr) -> Result<Expr> {
        self.replace_bottom_up(e, &mut |x| match x.node() {
            Node::Func(Func::Gamma, a) => Ok(Some(self.gamma_via_rf(&a[0])?)),
            _ => Ok(None),
        })
    }
    fn gamma_as_comb(&self, expr: &Expr) -> Result<Expr> {
        let expr = self.rewrite(expr, Target::Factorial)?;
        let mut err = None;
        let r = self.bottom_up(&expr, &mut |rv| match self.gamma_as_comb_step(rv) {
            Ok(r) => r,
            Err(e) => {
                err.get_or_insert(e);
                rv.clone()
            }
        });
        match err {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }
    fn gamma_as_comb_step(&self, rv: &Expr) -> Result<Expr> {
        if !matches!(rv.node(), Node::Mul(_)) {
            return Ok(rv.clone());
        }
        // rv.as_powers_dict(), in insertion order
        let mut rvd: Vec<(Expr, Expr)> = vec![];
        let bump = |rvd: &mut Vec<(Expr, Expr)>, b: Expr, e: Expr| {
            if let Some(slot) = rvd.iter_mut().find(|(k, _)| *k == b) {
                slot.1 = self.add2(&slot.1, &e);
            } else {
                rvd.push((b, e));
            }
        };
        for t in sympy_args(rv) {
            let (b, e) = self.as_base_exp(&t);
            bump(&mut rvd, b, e);
        }
        let mut nd: [Vec<Expr>; 2] = [vec![], vec![]];
        for (k, v) in rvd.iter_mut() {
            if let (Node::Func(Func::Factorial, a), Some(i)) = (k.node(), int_of(v)) {
                let n = small(i)?;
                if n > 0 {
                    nd[0].extend(std::iter::repeat_n(a[0].clone(), n as usize));
                } else {
                    nd[1].extend(std::iter::repeat_n(a[0].clone(), (-n) as usize));
                }
                *v = self.zero();
            }
        }
        if nd[0].is_empty() || nd[1].is_empty() {
            return Ok(rv.clone());
        }
        let mut hit = false;
        for m in 0..2 {
            let mut i = 0;
            while i < nd[m].len() {
                let ai = nd[m][i].clone();
                let mut found = false;
                for j in i + 1..nd[m].len() {
                    let aj = nd[m][j].clone();
                    let sum = self.add2(&ai, &aj);
                    if let Some(pos) = nd[1 - m].iter().position(|s| *s == sum) {
                        hit = true;
                        nd[1 - m].remove(pos);
                        nd[m].remove(j);
                        nd[m].remove(i);
                        let k = if self.count_ops(&ai) < self.count_ops(&aj) {
                            ai.clone()
                        } else {
                            aj.clone()
                        };
                        let b = self.func_(Func::Binomial, vec![sum, k]);
                        bump(&mut rvd, b, self.int(if m == 0 { -1 } else { 1 }));
                        found = true;
                        break;
                    }
                }
                if !found {
                    i += 1;
                }
            }
        }
        if !hit {
            return Ok(rv.clone());
        }
        let mut num: Vec<Expr> = rvd.iter().map(|(k, v)| self.pow_(k, v)).collect();
        num.extend(
            nd[0]
                .iter()
                .map(|k| self.func_(Func::Factorial, vec![k.clone()])),
        );
        let den: Vec<Expr> = nd[1]
            .iter()
            .map(|k| self.func_(Func::Factorial, vec![k.clone()]))
            .collect();
        Ok(self.div_(&self.mul_(num), &self.mul_(den)))
    }
    fn gammasimp_(&self, expr: &Expr, as_comb: bool) -> Result<Expr> {
        let expr = self.replace_gamma_rf(expr)?;
        let was = self.factor(&expr, &[])?;
        let mut expr = self.rule_gamma(&was, 0, as_comb)?;
        if expr != was {
            expr = self.factor(&expr, &[])?;
        }
        self.replace_bottom_up(&expr, &mut |x| match x.node() {
            Node::Func(Func::Gamma, a)
                if matches!(
                    a[0].as_number(),
                    Some(Number::Integer(_) | Number::Rational(_))
                ) =>
            {
                Ok(Some(self.expand_func(x, true)?))
            }
            _ => Ok(None),
        })
    }
    fn gamma_factor(&self, x: &Expr) -> bool {
        match x.node() {
            Node::Func(Func::Gamma, _) => true,
            Node::Add(a) | Node::Mul(a) => a.iter().any(|t| self.gamma_factor(t)),
            Node::Pow([b, e]) => {
                (facts(e).integer() == Some(true) || facts(b).positive() == Some(true))
                    && self.gamma_factor(b)
            }
            _ => false,
        }
    }
    fn gamma_rat(&self, x: &Expr) -> Result<Expr> {
        let mut memo = ExprMap::default();
        let was = count_gamma(x, &mut memo);
        let xx = self.replace_gamma_rf(x)?;
        Ok(if count_gamma(&xx, &mut memo) < was {
            xx
        } else {
            x.clone()
        })
    }
    fn rule_gamma(&self, expr: &Expr, level: u8, as_comb: bool) -> Result<Expr> {
        self.rule_gamma_in(expr, level, as_comb, &mut PerNode::default())
    }
    fn rule_gamma_in(
        &self,
        expr: &Expr,
        level: u8,
        as_comb: bool,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        // Below the top all calls are of level 1.
        if level != 1 || expr.args().is_empty() {
            return self.rule_gamma_node(expr, level, as_comb, known);
        }
        if let Some(done) = known.get(expr) {
            return Ok(done);
        }
        let dummies = crate::expr::dummy_count();
        let result = self.rule_gamma_node(expr, level, as_comb, known)?;
        known.keep_pure(expr, &result, dummies);
        Ok(result)
    }
    fn rule_gamma_node(
        &self,
        expr: &Expr,
        mut level: u8,
        as_comb: bool,
        known: &mut PerNode<Expr>,
    ) -> Result<Expr> {
        if expr.args().is_empty() {
            return Ok(expr.clone());
        }
        let mut expr = expr.clone();
        if level == 0 {
            let args = sympy_args(&expr);
            let mut new = Vec::with_capacity(args.len());
            for a in &args {
                new.push(self.rule_gamma_in(a, 1, as_comb, known)?);
            }
            expr = self.rebuild(expr.node(), new)?;
            level = 1;
        }
        if !matches!(expr.node(), Node::Mul(_)) {
            return Ok(expr);
        }
        if level == 1 {
            if expr.maybe_nc() {
                let (args, nc) = self.args_cnc_split(&expr);
                if args.is_empty() {
                    return Ok(expr);
                }
                if !nc.is_empty() {
                    let c = self.rule_gamma(&self.raw_mul(args), 2, as_comb)?;
                    return Ok(self.mul_(vec![c, self.raw_mul(nc)]));
                }
            }
            level = 2;
        }
        if level == 2 {
            let (mut t, mut f) = (vec![], vec![]);
            for a in sympy_args(&expr) {
                if self.gamma_factor(&a) {
                    t.push(a);
                } else {
                    f.push(a);
                }
            }
            let gamma_ind = self.mul_(f);
            let d = self.mul_(t);
            let (mut nd, mut dd) = self.as_numer_denom(&d);
            for ipass in 0..2 {
                let mut args = self.make_mul_args(&nd);
                ordered(&mut args);
                for arg in args.iter_mut() {
                    if let Node::Add(_) = arg.node() {
                        let mut terms = vec![];
                        for a in sympy_args(arg) {
                            let r = self.gamma_rat(&self.div_(&a, &dd))?;
                            terms.push(self.rule_gamma(&r, level + 1, as_comb)?);
                        }
                        let (ni, d2) = self.as_numer_denom(&self.add_(terms));
                        *arg = ni;
                        dd = d2;
                        if !has_gamma(&dd) {
                            break;
                        }
                    }
                }
                nd = self.mul_(args);
                if ipass == 0 && !self.gamma_factor(&nd) {
                    break;
                }
                std::mem::swap(&mut nd, &mut dd);
            }
            expr = self.div_(&self.mul2(&gamma_ind, &nd), &dd);
            if !(matches!(expr.node(), Node::Mul(_))
                && (self.gamma_factor(&dd) || self.gamma_factor(&nd)))
            {
                return Ok(expr);
            }
            level = 3;
        }
        if level == 3 {
            loop {
                let was = expr.clone();
                expr = self.rule_gamma(&expr, 4, as_comb)?;
                if expr == was {
                    return Ok(expr);
                }
            }
        }
        self.rule_gamma_body(&expr, as_comb)
    }
    fn rule_gamma_body(&self, expr: &Expr, as_comb: bool) -> Result<Expr> {
        let mut ng: Vec<Expr> = vec![];
        let mut dg: Vec<Expr> = vec![];
        let mut no: Vec<Expr> = vec![];
        let mut dn: Vec<Expr> = vec![];
        // explicate(p): (Some(is_gamma), items), or None for 1
        let explicate = |p: &Expr| -> Result<Option<(bool, Vec<Expr>)>> {
            if p.is_one() {
                return Ok(None);
            }
            let (b, e) = self.as_base_exp(p);
            if let Some(i) = int_of(&e) {
                // explicate repeats a Python list, so an unrepresentable
                // __index__ raises before any native expansion guard.
                if i.to_i64().and_then(|n| isize::try_from(n).ok()).is_none() {
                    return Err(Error::Overflow(
                        "cannot fit 'Integer' into an index-sized integer".into(),
                    ));
                }
                let n = small(i)?.max(0) as usize;
                return Ok(Some(if is_gamma(&b) {
                    (true, vec![b.args()[0].clone(); n])
                } else {
                    (false, vec![b; n])
                }));
            }
            Ok(Some((false, vec![p.clone()])))
        };
        let mut newargs = sympy_args(expr);
        ordered(&mut newargs);
        while let Some(a) = newargs.pop() {
            let (n, d) = self.as_numer_denom(&a);
            match explicate(&n)? {
                Some((true, l)) => ng.extend(l),
                Some((false, l)) => no.extend(l),
                None => {}
            }
            match explicate(&d)? {
                Some((true, l)) => dg.extend(l),
                Some((false, l)) => dn.extend(l),
                None => {}
            }
        }
        if !as_comb {
            self.gs_reflect(&mut ng, &mut no, &mut dn);
            self.gs_reflect(&mut dg, &mut dn, &mut no);
            self.duplicate(&mut ng, &mut dg, &mut no, &mut dn);
            self.duplicate(&mut dg, &mut ng, &mut dn, &mut no);
            self.mult_thm(&mut ng, &mut no)?;
            self.mult_thm(&mut dg, &mut dn)?;
        }
        // factor absorption
        let mut inv: ExprMap<St> = ExprMap::default();
        for e in ng.iter().chain(&dg).chain(&no).chain(&dn) {
            let st = self.compute_st(&inv, e);
            inv.insert(e.clone(), st);
        }
        self.absorb(&mut ng, &mut no, &mut dn, &mut inv)?;
        self.absorb(&mut dg, &mut dn, &mut no, &mut inv)?;
        let gm = |v: &[Expr]| self.mul_(v.iter().map(|g| self.gamma_of(g)).collect());
        let r = self.div_(&gm(&ng), &gm(&dg));
        let r = self.mul2(&r, &self.mul_(no));
        Ok(self.div_(&r, &self.mul_(dn)))
    }
    fn gs_reflect(&self, gammas: &mut Vec<Expr>, numer: &mut Vec<Expr>, denom: &mut Vec<Expr>) {
        let pi = self.special(Special::Pi);
        let one = self.one();
        let mut new = vec![];
        while let Some(g1) = gammas.pop() {
            if facts(&g1).integer() == Some(true) {
                new.push(g1);
                continue;
            }
            let mut found = false;
            for i in 0..gammas.len() {
                let n = self.sub_(&self.add2(&g1, &gammas[i]), &one);
                let Some(n) = int_of(&n).and_then(Integer::to_i64) else {
                    continue;
                };
                numer.push(pi.clone());
                denom.push(self.func_(Func::Sin, vec![self.mul2(&pi, &g1)]));
                gammas.remove(i);
                let omg = self.sub_(&one, &g1);
                let mg = self.neg_(&g1);
                if n > 0 {
                    numer.extend((0..n).map(|k| self.add2(&omg, &self.int(k))));
                } else if n < 0 {
                    denom.extend((0..-n).map(|k| self.sub_(&mg, &self.int(k))));
                }
                found = true;
                break;
            }
            if !found {
                new.push(g1);
            }
        }
        *gammas = new;
    }
    fn duplicate(
        &self,
        ng: &mut Vec<Expr>,
        dg: &mut Vec<Expr>,
        no: &mut Vec<Expr>,
        dn: &mut Vec<Expr>,
    ) {
        let two = self.int(2);
        loop {
            let mut hit = None;
            'outer: for (xi, x) in ng.iter().enumerate() {
                for (yi, y) in dg.iter().enumerate() {
                    let n = self.sub_(x, &self.mul2(&two, y));
                    if let Some(n) = int_of(&n).and_then(Integer::to_i64) {
                        hit = Some((xi, yi, n));
                        break 'outer;
                    }
                }
            }
            let Some((xi, yi, n)) = hit else {
                break;
            };
            ng.remove(xi);
            let y = dg.remove(yi);
            let y2 = self.mul2(&two, &y);
            if n > 0 {
                no.extend((0..n).map(|k| self.add2(&y2, &self.int(k))));
            } else if n < 0 {
                let y21 = self.sub_(&y2, &self.one());
                dn.extend((0..-n).map(|k| self.sub_(&y21, &self.int(k))));
            }
            ng.push(self.add2(&y, &self.half()));
            no.push(self.pow_(&two, &self.sub_(&y2, &self.one())));
            dn.push(self.pow_(&self.special(Special::Pi), &self.half()));
        }
    }
    fn mult_thm(&self, gammas: &mut Vec<Expr>, numer: &mut Vec<Expr>) -> Result<()> {
        let mut rats: Vec<(Expr, Vec<Expr>)> = vec![];
        for g in gammas.iter() {
            let (c, resid) = self.as_coeff_add(g);
            let c = c.expr(self);
            match rats.iter_mut().find(|(r, _)| *r == resid) {
                Some((_, v)) => v.push(c),
                None => rats.push((resid, vec![c])),
            }
        }
        rats.sort_by_key(|(r, _)| sort_key(r));
        let mut out = vec![];
        for (resid, coeffs) in rats {
            let mut coeffs = coeffs;
            // Python sorted compares the actual Number coefficients, which
            // include infinities as well as finite Number values.
            for i in 1..coeffs.len() {
                let mut j = i;
                while j > 0
                    && self.relational(Compound::StrictLessThan, &coeffs[j], &coeffs[j - 1])?
                        == self.special(Special::True)
                {
                    coeffs.swap(j, j - 1);
                    j -= 1;
                }
            }
            let mut new = vec![];
            while let Some((n, ui, other)) = self.gamma_coeff_run(&mut coeffs)? {
                for u in &other {
                    let con = self.sub_(&self.add2(&resid, u), &self.one());
                    let cnt = self
                        .sub_(u, &ui)
                        .as_number()
                        .and_then(|n| n.exact_value().to_integer().to_i64())
                        .ok_or_else(|| unsupported("a huge multiplication theorem shift"))?;
                    for k in 0..cnt {
                        numer.push(self.sub_(&con, &self.int(k)));
                    }
                }
                let ne = self.int(n);
                let con = self.mul2(&ne, &self.add2(&resid, &ui));
                let a = self.pow_(
                    &self.mul2(&self.int(2), &self.special(Special::Pi)),
                    &self.rat(Integer::from(n - 1), Integer::from(2)),
                );
                let b = self.pow_(&ne, &self.sub_(&self.half(), &con));
                numer.push(self.mul2(&a, &b));
                new.push(con);
            }
            out.extend(coeffs.iter().map(|c| self.add2(&resid, c)));
            out.extend(new);
        }
        *gammas = out;
        Ok(())
    }
    fn compute_st(&self, inv: &ExprMap<St>, e: &Expr) -> St {
        if let Some(st) = inv.get(e) {
            return st.clone();
        }
        let mut t = ExprSet::default();
        for n in post_order(std::slice::from_ref(e)) {
            if is_function(&n) {
                t.insert(n.clone());
            } else if let Node::Pow([_, x]) = n.node() {
                t.insert(x.clone());
            }
        }
        (self.free_symbols(e), t)
    }
    fn find_fuzzy(&self, l: &[Expr], x: &Expr, inv: &ExprMap<St>) -> Result<Option<usize>> {
        if l.is_empty() {
            return Ok(None);
        }
        let (s1, t1) = self.compute_st(inv, x);
        for (i, y) in l.iter().enumerate() {
            let (s2, t2) = &inv[y];
            if t1 != *t2 || (s1.is_disjoint(s2) && (!s1.is_empty() || !s2.is_empty())) {
                continue;
            }
            let a = self
                .free_symbols(&self.cancel(&self.div_(x, y), &[])?)
                .len();
            let b = s1.len();
            let c = s2.len();
            if a == 0 && (b > 0 || c > 0) {
                return Ok(Some(i));
            }
        }
        Ok(None)
    }
    fn absorb(
        &self,
        gammas: &mut Vec<Expr>,
        numer: &mut Vec<Expr>,
        denom: &mut Vec<Expr>,
        inv: &mut ExprMap<St>,
    ) -> Result<()> {
        let one = self.one();
        let mut new = vec![];
        while let Some(mut g) = gammas.pop() {
            let mut cont = true;
            while cont {
                cont = false;
                if let Some(i) = self.find_fuzzy(numer, &g, inv)? {
                    let y = numer.remove(i);
                    if y != g {
                        let q = self.div_(&y, &g);
                        let st = self.compute_st(inv, &q);
                        inv.insert(q.clone(), st);
                        numer.push(q);
                    }
                    g = self.add2(&g, &one);
                    cont = true;
                }
                let gm1 = self.sub_(&g, &one);
                if let Some(i) = self.find_fuzzy(denom, &gm1, inv)? {
                    let y = denom.remove(i);
                    if y != gm1 {
                        let q = self.div_(&gm1, &y);
                        let st = self.compute_st(inv, &q);
                        inv.insert(q.clone(), st);
                        numer.push(q);
                    }
                    g = gm1;
                    cont = true;
                }
            }
            new.push(g);
        }
        *gammas = new;
        Ok(())
    }
    fn gamma_coeff_run(&self, coeffs: &mut Vec<Expr>) -> Result<Option<(i64, Expr, Vec<Expr>)>> {
        let mut u = vec![];
        for c in coeffs.iter() {
            if !u.contains(c) {
                u.push(c.clone());
            }
        }
        for i in 0..u.len() {
            let dj: Vec<(Expr, usize)> = (i + 1..u.len())
                .map(|j| {
                    Ok((
                        self.func(Func::Mod, &[self.sub_(&u[j], &u[i]), self.one()])?,
                        j,
                    ))
                })
                .collect::<Result<_>>()?;
            for (one, _) in &dj {
                let rational = match one.as_number() {
                    Some(Number::Integer(_)) => continue,
                    Some(Number::Rational(r)) => r,
                    _ => {
                        return Err(Error::Attribute(format!(
                            "'{}' object has no attribute 'p'",
                            crate::order::class_name(one),
                        )));
                    }
                };
                if !rational.numer().is_one() || rational.denom().is_one() {
                    continue;
                }
                let nn = rational
                    .denom()
                    .to_i64()
                    .filter(|v| *v < 100_000)
                    .ok_or_else(|| unsupported("a huge multiplication theorem run"))?;
                let mut got = vec![i];
                let mut get: Vec<i64> = (1..nn).collect();
                let mut complete = false;
                for (d, j) in &dj {
                    let m = self.mul2(&self.int(nn), d);
                    if let Some(m) = int_of(&m).and_then(Integer::to_i64) {
                        if let Some(p) = get.iter().position(|v| *v == m) {
                            get.remove(p);
                            got.push(*j);
                            if get.is_empty() {
                                complete = true;
                                break;
                            }
                        }
                    }
                }
                if complete {
                    let vals: Vec<Expr> = got.iter().map(|j| u[*j].clone()).collect();
                    for c in &vals {
                        let p = coeffs.iter().position(|x| x == c).expect("present");
                        coeffs.remove(p);
                    }
                    return Ok(Some((nn, vals[0].clone(), vals[1..].to_vec())));
                }
            }
        }
        Ok(None)
    }
}
