//! `factor_terms` and `gcd_terms`: pull common factors out of sums without
//! expanding (`x**3 - x/4 -> x*(x**2 - 1/4)`).
//!
//! Ported from SymPy 1.14 (`sympy/core/exprtools.py`: `factor_terms`,
//! `gcd_terms`, `_gcd_terms`, `Term`, `Factors`, and the
//! `as_content_primitive` methods).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::num::Coeff;
use crate::expr::{Context, Expr, Node};
use crate::hash::ExprMap;
use crate::number::{Integer, Number};
use crate::order::sympy_args;
use crate::per_node::PerNode;

/// `Factors`: a product as `base -> integer exponent`, in insertion order.
#[derive(Clone, Debug, Default)]
struct Factors(Vec<(Expr, Integer)>);

impl Factors {
    fn get(&self, b: &Expr) -> Option<&Integer> {
        self.0.iter().find(|(k, _)| k == b).map(|(_, e)| e)
    }

    fn set(&mut self, b: Expr, e: Integer) {
        match self.0.iter_mut().find(|(k, _)| *k == b) {
            Some(slot) => slot.1 = e,
            None => self.0.push((b, e)),
        }
    }

    fn remove(&mut self, b: &Expr) {
        self.0.retain(|(k, _)| k != b);
    }

    fn mul(&self, other: &Factors) -> Factors {
        let mut f = self.clone();
        for (b, e) in &other.0 {
            match f.get(b).cloned() {
                Some(cur) => {
                    let s = cur.add(e);
                    if s.is_zero() {
                        f.remove(b);
                    } else {
                        f.set(b.clone(), s);
                    }
                }
                None => f.set(b.clone(), e.clone()),
            }
        }
        f
    }

    /// `Factors.normal`: cancel common factors between `self` and `other`.
    fn normal(&self, other: &Factors) -> (Factors, Factors) {
        let mut s = self.clone();
        let mut o = other.clone();
        for (b, se) in &self.0 {
            let Some(oe) = other.get(b) else { continue };
            let d = se.sub(oe);
            if d.is_zero() {
                s.remove(b);
                o.remove(b);
            } else if d > Integer::ZERO {
                s.set(b.clone(), d);
                o.remove(b);
            } else {
                s.remove(b);
                o.set(b.clone(), d.neg());
            }
        }
        (s, o)
    }

    fn gcd(&self, other: &Factors) -> Factors {
        let mut f = Factors::default();
        for (b, e) in &self.0 {
            if let Some(oe) = other.get(b) {
                f.set(b.clone(), if e < oe { e.clone() } else { oe.clone() });
            }
        }
        f
    }

    fn as_expr(&self, c: &Context) -> Expr {
        let args = self
            .0
            .iter()
            .map(|(f, e)| {
                if e.is_one() {
                    f.clone()
                } else {
                    let (b, be) = c.as_base_exp(f);
                    let ee = c.keep_coeff(&c.number(Number::Integer(e.clone())), &be);
                    c.pow_(&b, &ee)
                }
            })
            .collect();
        c.mul_(args)
    }
}

/// `Term`: `coeff * numer / denom`.
#[derive(Clone, Debug)]
pub(crate) struct Term {
    coeff: Coeff,
    numer: Factors,
    denom: Factors,
}

/// `factor_terms` options.
#[derive(Clone, Copy)]
pub(crate) struct FtOpts {
    radical: bool,
    clear: bool,
    fraction: bool,
    sign: bool,
}

#[cfg(test)]
#[path = "factor/limit_tests.rs"]
mod limit_tests;
#[cfg(test)]
#[path = "factor/pure_hooks_tests.rs"]
mod pure_hooks_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FactorContext {
    /// `gcd_terms(terms, isprimitive, clear, fraction)`: of the terms of a
    /// list (`list`), or of an expression `terms[0]`.
    fn gcd_terms_api(
        &self,
        terms: &[Expr],
        list: bool,
        isprimitive: bool,
        clear: bool,
        fraction: bool,
    ) -> crate::Result<Expr>;
    /// `gcd_terms(e, isprimitive=False, clear, fraction)` for any
    /// expression: a sum is factored, and the arguments of other nodes are
    /// processed in turn.
    fn gcd_terms_full_run(&self, e: &Expr, clear: bool, fraction: bool) -> Expr;
    /// `gcd_terms(terms)` for a list of terms (`isprimitive=False`,
    /// `clear=True`), as `together` calls it.
    fn gcd_terms_list(&self, terms: &[Expr], fraction: bool) -> Expr;
    /// `factor_terms(e)`: pull common factors out of sums without expanding.
    fn factor_terms_pub(&self, e: &Expr) -> crate::Result<Expr>;
    /// `factor_terms(e, radical, clear, fraction, sign)`.
    fn factor_terms_opts(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> crate::Result<Expr>;
    /// `factor_terms(e, radical=False, clear, fraction, sign)`.
    fn factor_terms_run(&self, e: &Expr, clear: bool, fraction: bool, sign: bool) -> Expr;
    /// `factor_terms(e, radical, clear, fraction, sign)`.
    fn factor_terms_r_run(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> Expr;
}

impl FactorContext for crate::Context {
    fn gcd_terms_api(
        &self,
        terms: &[Expr],
        list: bool,
        isprimitive: bool,
        clear: bool,
        fraction: bool,
    ) -> crate::Result<Expr> {
        if !terms.iter().all(|t| self.owns(t)) {
            return Err(crate::Error::ContextMismatch);
        }
        if list {
            return Ok(self.gcd_terms_addlike(terms, isprimitive, clear, fraction));
        }
        let e = &terms[0];
        if let Node::Add(_) = e.node() {
            return Ok(self.gcd_terms_addlike(&sympy_args(e), isprimitive, clear, fraction));
        }
        Ok(self.gcd_terms_any(e, isprimitive, clear, fraction))
    }
    fn gcd_terms_full_run(&self, e: &Expr, clear: bool, fraction: bool) -> Expr {
        self.gcd_terms_any(e, false, clear, fraction)
    }
    fn gcd_terms_list(&self, terms: &[Expr], fraction: bool) -> Expr {
        let (mut cont, mut numer, denom) = self.gcd_terms_inner(terms, fraction);
        if let Node::Add(_) = numer.node() {
            let (c, p) = self.primitive(&numer);
            cont = self.mul_(vec![cont, self.number(c)]);
            numer = p;
        }
        let (coeff, factors) = self.as_coeff_mul(&cont);
        // gcd_terms uses factors*numer/denom, not Mul(factors, numer).
        let rest = self
            .py_mul(&factors, &numer)
            .and_then(|product| self.py_div(&product, &denom))
            .unwrap_or_else(|error| {
                crate::build::defer_error(error);
                self.nan()
            });
        self.keep_coeff_with(&coeff.expr(self), &rest, true, false)
    }
    fn factor_terms_pub(&self, e: &Expr) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        Ok(self.factor_terms(e, false, false, true))
    }
    fn factor_terms_opts(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        Ok(self.factor_terms_r(e, radical, clear, fraction, sign))
    }
    fn factor_terms_run(&self, e: &Expr, clear: bool, fraction: bool, sign: bool) -> Expr {
        self.factor_terms_r(e, false, clear, fraction, sign)
    }
    fn factor_terms_r_run(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
        fraction: bool,
        sign: bool,
    ) -> Expr {
        let mut memo = crate::hash::ExprMap::default();
        let o = FtOpts {
            radical,
            clear,
            fraction,
            sign,
        };
        self.factor_terms_rec(e, o, &mut memo)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FactorContextInternal {
    fn term(&self, t: &Expr) -> Term;
    fn term_mul(&self, a: &Term, b: &Term) -> Term;
    fn term_inv(&self, a: &Term) -> Term;
    fn term_gcd(&self, a: &Term, b: &Term) -> Term;
    fn term_expr(&self, t: &Term) -> Expr;
    /// `mask(terms)` of `gcd_terms`: the noncommutative part of each term
    /// replaced by a fresh `Dummy`, and the replacements.
    fn gcd_terms_mask(&self, terms: &[Expr]) -> (Vec<Expr>, ExprMap<Expr>);
    /// `_gcd_terms(terms, isprimitive=True, fraction)`: `(cont, numer, denom)`,
    /// with the terms masked first (`gcd_terms`) and `numer` unmasked.
    fn gcd_terms_inner(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr);
    /// [`Context::gcd_terms_unmasked`] for the other modules.
    fn gcd_terms_unmasked_pub_run(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr);
    /// `_gcd_terms(terms, isprimitive=True, fraction)` of commutative terms.
    fn gcd_terms_unmasked(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr);
    /// `gcd_terms(p, isprimitive=True, clear, fraction)` for a sum `p`.
    fn gcd_terms(&self, p: &Expr, clear: bool, fraction: bool) -> Expr;
    /// `gcd_terms(terms, isprimitive, clear, fraction)` for a sum's terms
    /// or a list of terms.
    fn gcd_terms_addlike(
        &self,
        terms: &[Expr],
        isprimitive: bool,
        clear: bool,
        fraction: bool,
    ) -> Expr;
    /// `gcd_terms(e, isprimitive, clear, fraction)` for any expression.
    fn gcd_terms_any(&self, e: &Expr, isprimitive: bool, clear: bool, fraction: bool) -> Expr;
    /// [`Self::gcd_terms_any`] with the subexpressions done so far.
    fn gcd_terms_any_in(
        &self,
        e: &Expr,
        options: (bool, bool, bool),
        known: &mut PerNode<Expr>,
    ) -> Expr;
    fn factor_terms_rec(&self, e: &Expr, o: FtOpts, memo: &mut crate::hash::ExprMap<Expr>) -> Expr;
    fn factor_terms_guarded(
        &self,
        e: &Expr,
        o: FtOpts,
        memo: &mut crate::hash::ExprMap<Expr>,
    ) -> Expr;
}

/// The number that `e`, a power of a number, is. It stays a power where a limit
/// on the work ends or the user stops the computation, and then its result
/// isn't used.
fn number_or_nan(e: &Expr) -> Coeff {
    Coeff::of(e).unwrap_or(Coeff::NaN)
}

impl FactorContextInternal for crate::Context {
    fn term(&self, t: &Expr) -> Term {
        if let Some(c) = Coeff::of(t).filter(Coeff::is_rational) {
            return Term {
                coeff: c,
                numer: Factors::default(),
                denom: Factors::default(),
            };
        }
        // `term.as_coeff_mul()`: a bare negative Float splits off its
        // sign, but NegativeInfinity.is_negative is False (not finite).
        let (coeff, rest) = match Coeff::of(t).filter(Coeff::is_number_class) {
            Some(c) if c.is_negative() && c.is_finite() == Some(true) => {
                (Coeff::int(-1), c.neg().expr(self))
            }
            Some(_) => (Coeff::int(1), t.clone()),
            None => self.as_coeff_mul_rational(t),
        };
        let mut coeff = coeff;
        let mut numer = Factors::default();
        let mut denom = Factors::default();
        for factor in self.make_mul_args(&rest) {
            if factor.is_one() {
                continue;
            }
            let (mut base, exp) = self.decompose_power(&factor);
            if let Node::Add(_) = base.node() {
                let (cont, prim) = self.primitive(&base);
                base = prim;
                let ce = self.pow_(
                    &self.number(cont),
                    &self.number(Number::Integer(exp.clone())),
                );
                coeff = coeff.mul(&number_or_nan(&ce));
            }
            if exp > Integer::ZERO {
                let cur = numer.get(&base).cloned().unwrap_or(Integer::ZERO);
                numer.set(base, cur.add(&exp));
            } else {
                let cur = denom.get(&base).cloned().unwrap_or(Integer::ZERO);
                denom.set(base, cur.add(&exp.neg()));
            }
        }
        Term {
            coeff,
            numer,
            denom,
        }
    }
    fn term_mul(&self, a: &Term, b: &Term) -> Term {
        let coeff = a.coeff.mul(&b.coeff);
        let numer = a.numer.mul(&b.numer);
        let denom = a.denom.mul(&b.denom);
        let (numer, denom) = numer.normal(&denom);
        Term {
            coeff,
            numer,
            denom,
        }
    }
    fn term_inv(&self, a: &Term) -> Term {
        let inv = self.div_(&self.one(), &a.coeff.expr(self));
        Term {
            coeff: number_or_nan(&inv),
            numer: a.denom.clone(),
            denom: a.numer.clone(),
        }
    }
    fn term_gcd(&self, a: &Term, b: &Term) -> Term {
        let coeff = match (a.coeff.as_number(), b.coeff.as_number()) {
            (Some(x), Some(y)) if x.is_exact() && y.is_exact() => {
                if y.is_zero() {
                    Coeff::int(0)
                } else {
                    let (p1, q1) = x.as_fraction().unwrap();
                    let (p2, q2) = y.as_fraction().unwrap();
                    let g = q1.gcd(&q2);
                    let lcm = q1.mul(&q2).div_mod_floor(&g).0;
                    Coeff::Num(Number::rational(p1.gcd(&p2), lcm).unwrap())
                }
            }
            _ => Coeff::int(1),
        };
        Term {
            coeff,
            numer: a.numer.gcd(&b.numer),
            denom: a.denom.gcd(&b.denom),
        }
    }
    fn term_expr(&self, t: &Term) -> Expr {
        // Term.as_expr is coeff*(numer.as_expr()/denom.as_expr()),
        // using Python operators (not Mul construction). AccumBounds
        // and other arithmetic subclasses must get their dispatch hooks.
        self.py_div(&t.numer.as_expr(self), &t.denom.as_expr(self))
            .and_then(|q| self.py_mul(&t.coeff.expr(self), &q))
            .unwrap_or_else(|error| {
                crate::build::defer_error(error);
                self.nan()
            })
    }
    fn gcd_terms_mask(&self, terms: &[Expr]) -> (Vec<Expr>, ExprMap<Expr>) {
        let mut reps = ExprMap::default();
        let masked = terms
            .iter()
            .map(|a| {
                if crate::assume::commutes(a) {
                    return a.clone();
                }
                let (mut c, nc) = self.args_cnc_split(a);
                if !nc.is_empty() {
                    let d = self.dummy(None, &[], None).expect("no assumptions");
                    reps.insert(d.clone(), self.mul_(nc));
                    c.push(d);
                }
                self.mul_(c)
            })
            .collect();
        (masked, reps)
    }
    fn gcd_terms_inner(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr) {
        if terms.iter().any(Expr::maybe_nc) {
            let (masked, reps) = self.gcd_terms_mask(terms);
            if !reps.is_empty() {
                let (cont, numer, denom) = self.gcd_terms_unmasked(&masked, fraction);
                return (cont, self.xreplace_one(&numer, &reps), denom);
            }
        }
        self.gcd_terms_unmasked(terms, fraction)
    }
    fn gcd_terms_unmasked_pub_run(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr) {
        self.gcd_terms_unmasked(terms, fraction)
    }
    fn gcd_terms_unmasked(&self, terms: &[Expr], fraction: bool) -> (Expr, Expr, Expr) {
        let mut ts: Vec<Term> = terms
            .iter()
            .filter(|t| !t.is_zero())
            .map(|t| self.term(t))
            .collect();
        if ts.is_empty() {
            return (self.zero(), self.zero(), self.one());
        }
        if ts.len() == 1 {
            let t = &ts[0];
            return (
                t.coeff.expr(self),
                t.numer.as_expr(self),
                t.denom.as_expr(self),
            );
        }
        let mut cont = ts[0].clone();
        for t in &ts[1..] {
            cont = self.term_gcd(&cont, t);
        }
        let inv = self.term_inv(&cont);
        for t in ts.iter_mut() {
            *t = self.term_mul(t, &inv);
        }
        let (numers, denom) = if fraction {
            let mut denom = ts[0].denom.clone();
            for t in &ts[1..] {
                // Factors.lcm
                for (b, e) in &t.denom.0 {
                    match denom.get(b).cloned() {
                        Some(cur) if cur >= *e => {}
                        _ => denom.set(b.clone(), e.clone()),
                    }
                }
            }
            let numers = ts
                .iter()
                .map(|t| {
                    // denom.quo(t.denom)
                    let mut q = denom.clone();
                    for (b, e) in &t.denom.0 {
                        if let Some(cur) = q.get(b).cloned() {
                            let d = cur.sub(e);
                            if d > Integer::ZERO {
                                q.set(b.clone(), d);
                            } else {
                                q.remove(b);
                            }
                        }
                    }
                    let numer = t.numer.mul(&q);
                    self.py_mul(&t.coeff.expr(self), &numer.as_expr(self))
                        .unwrap_or_else(|error| {
                            crate::build::defer_error(error);
                            self.nan()
                        })
                })
                .collect::<Vec<_>>();
            (numers, denom.as_expr(self))
        } else {
            (ts.iter().map(|t| self.term_expr(t)).collect(), self.one())
        };
        (self.term_expr(&cont), self.add_(numers), denom)
    }
    fn gcd_terms(&self, p: &Expr, clear: bool, fraction: bool) -> Expr {
        let terms = sympy_args(p);
        let (cont, mut numer, denom) = self.gcd_terms_inner(&terms, fraction);
        let (mut coeff, factors) = self.as_coeff_mul(&cont);
        if !clear {
            let (c, coeff_rest) = self.as_coeff_mul(&coeff.expr(self));
            if !c.is_integer() && matches!(numer.node(), Node::Add(_)) {
                let (n, d) = self.as_numer_denom(&c.expr(self));
                let new_numer = self.div_(&numer, &d);
                if sympy_args(&new_numer)
                    .iter()
                    .any(|a| self.as_coeff_mul(a).0.is_integer())
                {
                    numer = new_numer;
                    let nc = self.mul_(vec![n, coeff_rest]);
                    coeff = Coeff::of(&nc).unwrap_or(Coeff::int(1));
                }
            }
        }
        // gcd_terms uses factors*numer/denom, not Mul(factors, numer).
        let rest = self
            .py_mul(&factors, &numer)
            .and_then(|product| self.py_div(&product, &denom))
            .unwrap_or_else(|error| {
                crate::build::defer_error(error);
                self.nan()
            });
        self.keep_coeff_with(&coeff.expr(self), &rest, clear, false)
    }
    fn gcd_terms_addlike(
        &self,
        terms: &[Expr],
        isprimitive: bool,
        clear: bool,
        fraction: bool,
    ) -> Expr {
        let (mut cont, mut numer, denom) = self.gcd_terms_inner(terms, fraction);
        if !isprimitive {
            if let Node::Add(_) = numer.node() {
                let (c, p) = self.primitive(&numer);
                cont = self.mul_(vec![cont, self.number(c)]);
                numer = p;
            }
        }
        let (mut coeff, factors) = self.as_coeff_mul(&cont);
        if !clear {
            let (c, coeff_rest) = self.as_coeff_mul(&coeff.expr(self));
            if !c.is_integer() && matches!(numer.node(), Node::Add(_)) {
                let (n, d) = self.as_numer_denom(&c.expr(self));
                let new_numer = self.div_(&numer, &d);
                if sympy_args(&new_numer)
                    .iter()
                    .any(|a| self.as_coeff_mul(a).0.is_integer())
                {
                    numer = new_numer;
                    let nc = self.mul_(vec![n, coeff_rest]);
                    coeff = Coeff::of(&nc).unwrap_or(Coeff::int(1));
                }
            }
        }
        // gcd_terms uses factors*numer/denom, not Mul(factors, numer).
        let rest = self
            .py_mul(&factors, &numer)
            .and_then(|product| self.py_div(&product, &denom))
            .unwrap_or_else(|error| {
                crate::build::defer_error(error);
                self.nan()
            });
        self.keep_coeff_with(&coeff.expr(self), &rest, clear, false)
    }
    fn gcd_terms_any(&self, e: &Expr, isprimitive: bool, clear: bool, fraction: bool) -> Expr {
        self.gcd_terms_any_in(e, (isprimitive, clear, fraction), &mut PerNode::default())
    }
    fn gcd_terms_any_in(
        &self,
        e: &Expr,
        options: (bool, bool, bool),
        known: &mut PerNode<Expr>,
    ) -> Expr {
        let (isprimitive, clear, fraction) = options;
        if e.args().is_empty() {
            return e.clone();
        }
        if let Some(done) = known.get(e) {
            return done;
        }
        let dummies = crate::expr::dummy_count();
        let mut rec = |a: &Expr| self.gcd_terms_any_in(a, options, known);
        let result = match e.node() {
            Node::Add(_) => self.gcd_terms_addlike(&sympy_args(e), isprimitive, clear, fraction),
            Node::Mul(_) => {
                let (c, rest) = self.as_coeff_mul_rational(e);
                let args: Vec<Expr> = self.make_mul_args(&rest).iter().map(&mut rec).collect();
                self.keep_coeff_with(&c.expr(self), &self.mul_(args), clear, false)
            }
            // A Dict keeps its keys (some may be lost otherwise).
            Node::Opaque(c, _) if c.name() == "Dict" => {
                let pairs = e.args();
                let pairs: Vec<Expr> = pairs
                    .iter()
                    .map(|p| match p.args() {
                        [k, v] => self.tuple_(vec![k.clone(), rec(v)]),
                        _ => p.clone(),
                    })
                    .collect();
                self.rebuild(e.node(), pairs).unwrap_or_else(|_| e.clone())
            }
            _ => {
                let args: Vec<Expr> = e.args().iter().map(rec).collect();
                self.rebuild(e.node(), args).unwrap_or_else(|_| e.clone())
            }
        };
        known.keep_pure(e, &result, dummies);
        result
    }
    fn factor_terms_rec(&self, e: &Expr, o: FtOpts, memo: &mut crate::hash::ExprMap<Expr>) -> Expr {
        crate::recursion::nested_or(|| e.clone(), || self.factor_terms_guarded(e, o, memo))
    }
    fn factor_terms_guarded(
        &self,
        e: &Expr,
        o: FtOpts,
        memo: &mut crate::hash::ExprMap<Expr>,
    ) -> Expr {
        let FtOpts {
            radical,
            clear,
            fraction,
            sign,
        } = o;
        if !crate::pure::verifying()
            && let Some(r) = memo.get(e)
        {
            crate::pure::hit();
            if e.needs_host() && crate::pure::debug() {
                let fresh = crate::pure::verify(|| {
                    self.factor_terms_guarded(e, o, &mut crate::hash::ExprMap::default())
                });
                crate::pure::check(r, &fresh);
            }
            return r.clone();
        }
        let dummies = crate::expr::dummy_count();
        let keep = !e.has_impure_opaque() && !crate::pure::verifying();
        let r = match e.node() {
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => e.clone(),
            Node::Compound(
                crate::expr::Compound::Sum
                | crate::expr::Compound::Integral
                | crate::expr::Compound::NonElementaryIntegral,
                _,
            ) => self.factor_sum_int(e, radical, clear, fraction, sign),
            Node::Pow(_) | Node::Func(..) => {
                let args = sympy_args(e);
                let new: Vec<Expr> = args
                    .iter()
                    .map(|a| self.factor_terms_rec(a, o, memo))
                    .collect();
                if new == args {
                    e.clone()
                } else {
                    self.rebuild_or_defer(e.node(), new)
                }
            }
            _ => {
                let (mut cont, mut p) = self.as_content_primitive_r(e, radical, clear);
                if let Node::Add(_) = p.node() {
                    let mut list: Vec<Expr> = self
                        .make_add_args(&p)
                        .iter()
                        .map(|a| self.factor_terms_rec(a, o, memo))
                        .collect();
                    let m1 = self.int(-1);
                    let all_neg = list.iter().all(|a| {
                        let c = self.as_coeff_mul(a).0.expr(self);
                        self.extract_multiplicatively(&c, &m1).is_some()
                    });
                    if all_neg {
                        cont = self.neg_(&cont);
                        list = list.iter().map(|a| self.neg_(a)).collect();
                    }
                    // gcd_terms reconstructs powers and would expand a
                    // deliberately factored exponent such as -(1 + I).
                    // Shield these terms exactly as factor_terms does.
                    let mut special = crate::hash::ExprMap::default();
                    for term in &mut list {
                        let (_, exponent) = self.as_base_exp(term);
                        if matches!(exponent.node(), Node::Mul(_))
                            && exponent != self.mul_(sympy_args(&exponent))
                        {
                            let dummy =
                                self.dummy(None, &[], None).expect("consistent assumptions");
                            special.insert(dummy.clone(), term.clone());
                            *term = dummy;
                        }
                    }
                    // Add._from_args preserves the recursive results' order.
                    // Re-sorting them changes floating-point accumulation in
                    // gcd_terms, even when the final sum is canonicalized.
                    let raw = self.ordered_assoc(list, Node::Add, 0);
                    let factored = self.gcd_terms(&raw, clear, fraction);
                    p = self.xreplace_one(&factored, &special);
                } else if !p.args().is_empty() {
                    let new = sympy_args(&p)
                        .iter()
                        .map(|a| self.factor_terms_rec(a, o, memo))
                        .collect();
                    p = self.rebuild_or_defer(p.node(), new);
                }
                self.keep_coeff_with(&cont, &p, clear, sign)
            }
        };
        if keep && dummies == crate::expr::dummy_count() {
            memo.insert(e.clone(), r.clone());
        }
        r
    }
}
