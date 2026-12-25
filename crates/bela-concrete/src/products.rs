//! `Product.doit` and `product` from `sympy/concrete/products.py`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::Number;
use crate::order::sympy_args;

use crate::build::concrete::{iab, is_product};
use crate::build::power_options::Combine;
use crate::build::predicates::ExprKind;
use crate::build::summation_support::{has, is_nan, unsupported};

mod infinite;
use infinite::InfiniteProductsContext as _;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ProductsContextInternal {
    /// `Product.doit`, registered with the kernel (`build::concrete_doit`).
    fn concrete_product_doit(&self, e: &Expr, deep: bool) -> Result<Expr>;
    /// `Product(f, (k, a, n)).doit()`.
    fn product_of(&self, f: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Expr>;
    /// `Product._eval_product(term, (k, a, n))`.
    fn eval_product(&self, term: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Option<Expr>>;
    /// `Product._eval_product_direct`.
    fn eval_product_direct(&self, term: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Expr>;
}

impl ProductsContextInternal for crate::Context {
    fn concrete_product_doit(&self, e: &Expr, deep: bool) -> Result<Expr> {
        let args = e.args();
        let limits = &args[1..];
        let mut reps: ExprMap<Expr> = ExprMap::default();
        for xab in limits {
            if let Some(d) = self.dummy_with_inherited(xab)? {
                reps.insert(xab.args()[0].clone(), d);
            }
        }
        if !reps.is_empty() {
            let undo: ExprMap<Expr> = reps.iter().map(|(k, v)| (v.clone(), k.clone())).collect();
            let replaced = self.xreplace_one(e, &reps);
            let did = if crate::build::concrete::is_limits(&replaced) {
                self.limits_doit(&replaced, deep)?
            } else if deep {
                self.doit(&replaced)?
            } else {
                replaced
            };
            return Ok(self.xreplace_one(&did, &undo));
        }
        // Before any limit is evaluated: another one may have no closed form.
        if !crate::matrix_node::is_matrix(&args[0]) && self.has_empty_sequence(e) == Some(true) {
            return Ok(self.one());
        }
        let mut f = args[0].clone();
        for (index, limit) in limits.iter().enumerate() {
            let (i, mut a, mut b) = iab(limit);
            let dif = self.sub_(&b, &a);
            if facts(&dif).integer() == Some(true) && facts(&dif).negative() == Some(true) {
                let one = self.one();
                (a, b) = (self.add_(vec![b, one.clone()]), self.sub_(&a, &one));
                f = self.div_(&one, &f);
            }
            match self.eval_product(&f, &i, &a, &b)? {
                Some(g) if !is_nan(&g) => f = g,
                _ => {
                    let pf = self.powsimp(&f, false, Combine::All, false);
                    return self.limits_new_(Compound::Product, &pf, limits[index..].to_vec(), 1);
                }
            }
        }
        if matches!(f.node(), Node::Func(Func::Piecewise, _)) {
            // The original product in a fallback arm must stay held.
            Ok(f)
        } else if deep {
            self.doit(&f)
        } else {
            Ok(self.powsimp(&f, false, Combine::All, false))
        }
    }
    fn product_of(&self, f: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Expr> {
        let p = self.product1(f, k, a, n)?;
        if is_product(&p) {
            self.limits_doit(&p, true)
        } else {
            self.doit(&p)
        }
    }
    fn eval_product(&self, term: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Option<Expr>> {
        let one = self.one();
        let count = || self.add_(vec![self.sub_(n, a), one.clone()]);
        if !self.free_symbols(term).contains(k) {
            if facts(&self.sub_(term, &one)).zero() == Some(true) {
                return Ok(Some(one.clone()));
            }
            if *n == self.oo() && !self.free_symbols(term).is_empty() {
                if facts(a).integer() != Some(true)
                    || !matches!(term.node(), Node::Symbol(_) | Node::Add(_))
                    || crate::assume::ask(term, crate::assume::Fact::Commutative) != Some(true)
                {
                    return Ok(None);
                }
                // Take the limit of the integer partial products, not c**oo.
                let zero = self.zero();
                let eq = |x: &Expr, y: &Expr| self.relational(Compound::Equality, x, y);
                let abs = self.func_r(Func::Abs, vec![term.clone()])?;
                let growing = self.and_or(
                    true,
                    vec![
                        eq(&self.im_(term), &zero)?,
                        self.relational(Compound::StrictGreaterThan, &self.re_(term), &one)?,
                    ],
                )?;
                let lim = self.make_tuple_arg(&[k.clone(), a.clone(), n.clone()])?;
                let held = self.limits_new_(Compound::Product, term, vec![lim], 1)?;
                return Ok(Some(self.piecewise(
                    vec![
                        (
                            zero.clone(),
                            self.relational(Compound::StrictLessThan, &abs, &one)?,
                        ),
                        (one.clone(), eq(term, &one)?),
                        (self.oo(), growing),
                        (held, self.boolean(true)),
                    ],
                    true,
                )));
            }
            return Ok(Some(self.pow_(term, &count())));
        }
        if a == n {
            return Ok(Some(self.subs_(term, k, a)?));
        }
        if let Some(r) = self.eval_product_delta(term, k, a, n)? {
            return Ok(Some(r));
        }
        if *n == self.oo()
            && let Some(value) = self.infinite_product(term, k, a)?
        {
            return Ok(Some(value));
        }
        let dif = self.sub_(n, a);
        let definite = matches!(dif.as_number(), Some(Number::Integer(_)));
        if definite && self.is_lt(&dif, &self.int(100)) == Some(true) {
            return Ok(Some(self.eval_product_direct(term, k, a, n)?));
        }
        let kk = [k.clone()];
        // The rising factorials have no value for an infinite number of factors.
        if *n != self.oo() && self.is_expr_kind(term, &kk, ExprKind::Polynomial) == Some(true) {
            let poly = self.poly_new(term, &kk, None)?;
            let raw = self.roots_poly(&poly, bela_polytools::roots::RootsOpts::default(), true)?;
            let mut big_a = one.clone();
            let mut q = one.clone();
            let mut m_total = 0i64;
            for (r, m) in self.roots_merge(raw) {
                let mm = self.int(m as i64);
                m_total += m as i64;
                let rf = self.func_(Func::RisingFactorial, vec![self.sub_(a, &r), count()]);
                big_a = self.mul_(vec![big_a, self.pow_(&rf, &mm)]);
                q = self.mul_(vec![q, self.pow_(&self.sub_(n, &r), &mm)]);
            }
            if m_total < self.poly_degree(&poly, 0).unwrap_or(0) {
                return Ok(None);
            }
            let lc = self.poly_lc(&poly);
            let r = self.mul_(vec![self.pow_(&lc, &count()), big_a]);
            return Ok(Some(r));
        }
        match term.node() {
            Node::Add(_) => {
                let factored = self.factor_terms(term, false, true, true);
                if let Node::Mul(_) = factored.node() {
                    return self.eval_product(&factored, k, a, n);
                }
            }
            Node::Mul(_) if *n == self.oo() => {
                // Partial products of the factors may only be taken apart when
                // all but one of them converge to a number that isn't zero.
                let kk = std::slice::from_ref(k);
                let (rational, others): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(term).into_iter().partition(|x| {
                        self.is_expr_kind(x, kk, ExprKind::RationalFunction) == Some(true)
                    });
                let rational = self.mul_(rational);
                let mut factors = others;
                if !rational.is_one() {
                    factors.push(rational);
                }
                if factors.len() < 2 {
                    return Ok(None);
                }
                let (mut values, mut held) = (vec![], vec![]);
                for t in factors {
                    match self.eval_product(&t, k, a, n)? {
                        Some(p)
                            if facts(&p).zero() == Some(false)
                                && facts(&p).finite() == Some(true) =>
                        {
                            values.push(p);
                        }
                        _ => held.push(t),
                    }
                }
                if values.is_empty() {
                    return Ok(None);
                }
                if !held.is_empty() {
                    let lim = self.make_tuple_arg(&[k.clone(), a.clone(), n.clone()])?;
                    let held = self.mul_(held);
                    values.push(self.limits_new_(Compound::Product, &held, vec![lim], 1)?);
                }
                return Ok(Some(self.mul_(values)));
            }
            Node::Mul(_) => {
                let (with_k, without): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(term).into_iter().partition(|x| has(x, k));
                let without_k = self.raw_mul(without);
                if with_k.len() >= 2 {
                    let mut exclude = Vec::new();
                    let mut include = Vec::new();
                    for t in with_k {
                        match self.eval_product(&t, k, a, n)? {
                            Some(p) => exclude.push(p),
                            None => include.push(t),
                        }
                    }
                    if exclude.is_empty() {
                        return Ok(None);
                    }
                    let arg = self.raw_mul(include);
                    let big_a = self.mul_(exclude);
                    let big_b = self.product_of(&arg, k, a, n)?;
                    let w = self.pow_(&without_k, &count());
                    return Ok(Some(self.mul_(vec![self.mul_(vec![w, big_a]), big_b])));
                }
                let p = match self.eval_product(&with_k[0], k, a, n)? {
                    Some(p) => p,
                    None => self.product_of(&with_k[0], k, a, n)?,
                };
                let w = self.pow_(&without_k, &count());
                return Ok(Some(self.mul_(vec![w, p])));
            }
            Node::Pow([base, ex]) => {
                if !has(base, k) {
                    let s = self.summation1(ex, k, a, n)?;
                    return Ok(Some(self.pow_(base, &s)));
                } else if !has(ex, k)
                    // A principal power does not distribute over a product
                    // across its branch cut. An integer power or positive
                    // factors give a valid closed form; otherwise leave the
                    // symbolic product for finite specialization.
                    && (facts(ex).integer() == Some(true)
                        || facts(base).positive() == Some(true))
                {
                    if let Some(p) = self.eval_product(base, k, a, n)?
                        && (!p.is_zero() || facts(ex).positive() == Some(true))
                    {
                        return Ok(Some(self.pow_(&p, ex)));
                    }
                }
            }
            Node::Compound(Compound::Product, _) => {
                let evaluated = self.limits_doit(term, true)?;
                return match self.eval_product(&evaluated, k, a, n)? {
                    None => Ok(Some(self.product1(&evaluated, k, a, n)?)),
                    Some(f) => Ok(Some(f)),
                };
            }
            _ => {}
        }
        if definite {
            return Ok(Some(self.eval_product_direct(term, k, a, n)?));
        }
        Ok(None)
    }
    fn eval_product_direct(&self, term: &Expr, k: &Expr, a: &Expr, n: &Expr) -> Result<Expr> {
        let dif = self.sub_(n, a);
        let Some(Number::Integer(d)) = dif.as_number() else {
            return Err(unsupported("direct product with symbolic bounds"));
        };
        let d = d
            .to_i64()
            .ok_or_else(|| unsupported("a product of too many terms"))?;
        let mut terms = Vec::new();
        for j in 0..=d {
            let at = self.add_(vec![a.clone(), self.int(j)]);
            terms.push(self.subs_(term, k, &at)?);
        }
        Ok(self.mul_(terms))
    }
}
