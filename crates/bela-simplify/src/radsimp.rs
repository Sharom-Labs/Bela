//! `radsimp` and its helpers from `sympy/simplify/radsimp.py`
//! (`collect_const`, `collect_sqrt`, `rad_rationalize`, `split_surds`,
//! `_split_gcd`), with the general `Factors` class of
//! `sympy/core/exprtools.py` that `collect_const` and `radsimp` divide
//! with.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::{Fact, ask, facts};
use crate::build::expr_factors::is_number_node;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node, Special};
use crate::number::{Integer, Number};
use crate::order::{Key, iterable_key, node_count, ordered, sort_key, sympy_args};
use crate::traverse::post_order;

/// A `collected` item of `radsimp`: the radicands and their coefficients.
type Collected = (Vec<Expr>, Vec<Expr>);

const WORK_LIMIT: usize = 4_096;
const RADICAL_DEGREE_LIMIT: u64 = 32;

// Conjugate expansion grows with the degree of the radical extension.
// Refuse before attempting numeric recognition or polynomial expansion.
fn manageable_denominator(d: &Expr) -> bool {
    let mut degree = 1u64;
    let mut seen = std::collections::HashSet::new();
    // Representatives of the rational square classes generated so far.
    // Products such as sqrt(6) add no degree when sqrt(2) and sqrt(3)
    // are present. Since a/b and a*b differ by a square, integer
    // products and exact square tests suffice; no factoring is needed.
    let mut square_classes = vec![Integer::ONE];
    for term in post_order(std::slice::from_ref(d)) {
        let Node::Pow([base, exponent]) = term.node() else {
            continue;
        };
        let Some(Number::Rational(q)) = exponent.as_number() else {
            continue;
        };
        // The conjugate loop can regenerate this principal radical rather
        // than eliminating it. Do not force-denest on a nonreal base.
        if facts(base).extended_real() == Some(false) {
            return false;
        }
        if seen.insert((base.clone(), q.denom().clone())) {
            let index = q.denom().to_i64().unwrap_or(i64::MAX).unsigned_abs();
            let square_class = if index == 2 {
                match base.as_number() {
                    Some(Number::Integer(a)) if !a.is_negative() && !a.is_zero() => Some(a.clone()),
                    Some(Number::Rational(a)) if !a.numer().is_negative() => {
                        Some(a.numer().mul(a.denom()))
                    }
                    _ => None,
                }
                .filter(|a| a.bit_length() <= 256)
            } else {
                None
            };
            if let Some(a) = &square_class
                && square_classes.iter().any(|b| a.mul(b).nth_root(2).1)
            {
                continue;
            }
            degree = degree.saturating_mul(index);
            if degree > RADICAL_DEGREE_LIMIT {
                return false;
            }
            if let Some(a) = square_class {
                let products: Vec<_> = square_classes.iter().map(|b| a.mul(b)).collect();
                square_classes.extend(products);
            }
        }
    }
    true
}

thread_local! {
    /// The `TypeError` of `nrad > max_terms` for a `max_terms` that can't
    /// be compared with an int (`radsimp(e, max_terms=None)`).
    static MAX_TERMS_ERROR: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Whether no `max_terms` error is in force (see `crate::par`).
pub(crate) fn at_default() -> bool {
    MAX_TERMS_ERROR.with(|m| m.borrow().is_none())
}

/// Run `f` with `message` as the `TypeError` raised where `radsimp`
/// first compares a count of radicals with `max_terms`.
pub fn with_max_terms_error<T>(message: Option<String>, f: impl FnOnce() -> T) -> T {
    crate::install_residual();
    struct Restore(Option<String>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let prev = self.0.take();
            MAX_TERMS_ERROR.with(|m| *m.borrow_mut() = prev);
        }
    }
    let _restore = Restore(MAX_TERMS_ERROR.with(|m| m.replace(message)));
    f()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RadsimpContext {
    /// `collect_const(expr, *vars, Numbers=numbers)`; `vars` empty means
    /// every numeric factor.
    fn collect_const(&self, expr: &Expr, vars: &[Expr], numbers: bool) -> Result<Expr>;
    /// `collect_sqrt(expr)` (`evaluate=True`).
    fn collect_sqrt(&self, expr: &Expr) -> Result<Expr>;
    /// `collect_sqrt(expr, evaluate=False)`: the terms and the number of
    /// terms with a square root.
    fn collect_sqrt_terms(&self, expr: &Expr) -> Result<(Vec<Expr>, usize)>;
    /// `split_surds(expr)`: `(g, a, b)` with `expr = a*sqrt(g) + b`.
    fn split_surds(&self, expr: &Expr) -> Result<(Expr, Expr, Expr)>;
    /// `rad_rationalize(num, den)`.
    fn rad_rationalize(&self, num: &Expr, den: &Expr) -> Result<(Expr, Expr)>;
    /// `radsimp(expr, symbolic, max_terms)`: rationalize the denominator.
    fn radsimp(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr>;
}

impl RadsimpContext for crate::Context {
    fn collect_const(&self, expr: &Expr, vars: &[Expr], numbers: bool) -> Result<Expr> {
        let mut expr = expr.clone();
        if !matches!(expr.node(), Node::Add(_)) {
            return Ok(expr);
        }
        let recurse = vars.is_empty();
        let mut vars: Vec<Expr> = if recurse {
            let mut vs: Vec<Expr> = vec![];
            for a in sympy_args(&expr) {
                for m in self.make_mul_args(&a) {
                    if crate::assume::is_number(&m) && !vs.contains(&m) {
                        vs.push(m);
                    }
                }
            }
            vs
        } else {
            let mut vs: Vec<Expr> = vec![];
            for v in vars {
                if !vs.contains(v) {
                    vs.push(v.clone());
                }
            }
            vs
        };
        if !numbers {
            vars.retain(|v| !is_number_node(v));
        }
        ordered(&mut vars);
        let mut vi = 0;
        while vi < vars.len() {
            let v = vars[vi].clone();
            vi += 1;
            let fv = self.gfactors(&v);
            // `terms`, a dict in insertion order
            let mut terms: Vec<(Expr, Vec<Expr>)> = vec![];
            let mut push = |k: Expr, t: Expr| match terms.iter_mut().find(|(kk, _)| *kk == k) {
                Some(e) => e.1.push(t),
                None => terms.push((k, vec![t])),
            };
            for m in self.make_add_args(&expr) {
                let f = self.gfactors(&m);
                let (q, r) = self.gfactors_div(&f, &fv)?;
                if r.is_one() {
                    let changed = q.0.iter().any(|(k, now)| {
                        f.get(k).is_some_and(|was| {
                            matches!(was.as_number(), Some(Number::Integer(_)))
                                && !matches!(now.as_number(), Some(Number::Integer(_)))
                        })
                    });
                    if !changed {
                        push(v.clone(), self.gfactors_expr(&q));
                        continue;
                    }
                }
                push(self.one(), m);
            }
            let mut keys: Vec<Expr> = terms.iter().map(|(k, _)| k.clone()).collect();
            ordered(&mut keys);
            let mut args = vec![];
            let mut hit = false;
            let mut uneval = false;
            for k in keys {
                let vs = terms.iter().find(|(kk, _)| *kk == k).unwrap().1.clone();
                if k.is_one() {
                    args.extend(vs);
                    continue;
                }
                let val = if vs.len() > 1 {
                    let s = self.add_(vs);
                    hit = true;
                    if recurse && s != expr {
                        vars.push(s.clone());
                    }
                    s
                } else {
                    vs[0].clone()
                };
                if numbers && is_number_node(&k) && matches!(val.node(), Node::Add(_)) {
                    args.push(self.keep_coeff_with(&k, &val, true, true));
                    uneval = true;
                } else {
                    args.push(self.mul_(vec![k, val]));
                }
            }
            if hit {
                expr = if uneval {
                    self.unevaluated_add(args)
                } else {
                    self.add_(args)
                };
                if !matches!(expr.node(), Node::Add(_)) {
                    break;
                }
            }
        }
        Ok(expr)
    }
    fn collect_sqrt(&self, expr: &Expr) -> Result<Expr> {
        let (coeff, d) = self.collect_sqrt_parts(expr)?;
        Ok(self.mul_(vec![coeff, d]))
    }
    fn collect_sqrt_terms(&self, expr: &Expr) -> Result<(Vec<Expr>, usize)> {
        let (coeff, expr0) = self.as_content_primitive(expr, true);
        let (_, d) = self.collect_sqrt_parts(expr)?;
        let hit = expr0 != d;
        let mut args = self.make_add_args(&d);
        ordered(&mut args);
        let mut nrad = 0;
        for a in args.iter_mut() {
            if self.make_mul_args(a).iter().any(Self::is_sqrt_factor) {
                nrad += 1;
            }
            *a = self.mul_(vec![a.clone(), coeff.clone()]);
        }
        if !(hit || nrad > 0) {
            args = vec![self.add_(args)];
        }
        Ok((args, nrad))
    }
    fn split_surds(&self, expr: &Expr) -> Result<(Expr, Expr, Expr)> {
        let mut args = sympy_args(expr);
        args.sort_by_key(sort_key);
        let coeff_muls: Vec<(Expr, Expr)> = args
            .iter()
            .map(|x| {
                let (c, m) = self.as_coeff_mul_rational(x);
                (c.expr(self), m)
            })
            .collect();
        let mut surds: Vec<Expr> = coeff_muls
            .iter()
            .filter(|(_, s)| matches!(s.node(), Node::Pow(_)))
            .map(|(_, s)| self.pow_(s, &self.int(2)))
            .collect();
        surds.sort_by_key(sort_key);
        if surds.is_empty() {
            // `_split_gcd(*surds)` reads `a[0]`.
            return Err(crate::Error::Index("tuple index out of range".into()));
        }
        let (g, b1, b2) = self.split_gcd_exprs(&surds)?;
        let mut g2 = g.clone();
        if b2.is_empty() && b1.len() >= 2 {
            let b1n: Vec<Expr> = b1
                .iter()
                .map(|x| self.div_(x, &g))
                .filter(|x| !x.is_one())
                .collect();
            // (`_split_gcd` of nothing raises, as in SymPy.)
            if b1n.is_empty() {
                return Err(crate::Error::Index("tuple index out of range".into()));
            }
            let (g1, _, _) = self.split_gcd_exprs(&b1n)?;
            g2 = self.mul_(vec![g, g1]);
        }
        let g2e = g2;
        let mut a1v = vec![];
        let mut a2v = vec![];
        for (c, s) in &coeff_muls {
            if let Node::Pow([s1, x]) = s.node() {
                if x.as_number()
                    .is_some_and(|n| *n == Number::rational(1.into(), 2.into()).unwrap())
                {
                    let in_b1 = b1.contains(s1);
                    if in_b1 {
                        let r = self.sqrt_(&self.div_(s1, &g2e));
                        a1v.push(self.mul_(vec![c.clone(), r]));
                    } else {
                        a2v.push(self.mul_(vec![c.clone(), s.clone()]));
                    }
                    continue;
                }
            }
            a2v.push(self.mul_(vec![c.clone(), s.clone()]));
        }
        Ok((g2e, self.add_(a1v), self.add_(a2v)))
    }
    fn rad_rationalize(&self, num: &Expr, den: &Expr) -> Result<(Expr, Expr)> {
        let (mut num, mut den) = (num.clone(), den.clone());
        while matches!(den.node(), Node::Add(_)) {
            crate::interrupt::check()?;
            let (g, a, b) = self.split_surds(&den)?;
            let a = self.mul_(vec![a, self.sqrt_(&g)]);
            num = self.mexpand_(&self.mul_(vec![self.sub_(&a, &b), num]));
            den = self
                .mexpand_(&self.sub_(&self.pow_(&a, &self.int(2)), &self.pow_(&b, &self.int(2))));
        }
        Ok((num, den))
    }
    fn radsimp(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr> {
        let (result, exhausted) = crate::interrupt::with_work_limit(WORK_LIMIT, || {
            self.radsimp_inner(expr, symbolic, max_terms)
        });
        match result {
            Err(err @ Error::Foreign(_)) => Err(err),
            _ if exhausted => Ok(expr.clone()),
            result => result,
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RadsimpContextInternal {
    fn radsimp_inner(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr>;
    fn is_sqrt_factor(m: &Expr) -> bool;
    fn collect_sqrt_parts(&self, expr: &Expr) -> Result<(Expr, Expr)>;
    /// `_split_gcd(*a)` of expressions, with `gcd` of polynomials (the
    /// integers' gcd for two integers).
    fn split_gcd_exprs(&self, a: &[Expr]) -> Result<(Expr, Vec<Expr>, Vec<Expr>)>;
    fn sqrt_(&self, e: &Expr) -> Expr;
    fn recip(&self, e: &Expr) -> Expr;
    /// `ispow2(d, log2)` inside `radsimp`.
    fn ispow2(&self, d: &Expr, log2: bool, symbolic: bool) -> bool;
    fn radsimp_handle(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr>;
    fn explicit_radical_conjugate(&self, den: &Expr) -> bool;
    /// `_num(rterms)` inside `radsimp`: the multiplier that clears the
    /// radicals of `sum(sqrt(A)*a for A, a in rterms)`.
    fn radsimp_num(&self, rterms: &[(Expr, Expr)]) -> Expr;
}

impl RadsimpContextInternal for crate::Context {
    fn radsimp_inner(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr> {
        crate::interrupt::check()?;
        if !Self::is_expr_node(expr) {
            let args = sympy_args(expr)
                .iter()
                .map(|a| self.radsimp_inner(a, symbolic, max_terms))
                .collect::<Result<Vec<_>>>()?;
            if args.is_empty() {
                return Ok(expr.clone());
            }
            return self.rebuild(expr.node(), args);
        }
        let (coeff, rest) = self.as_coeff_add(expr);
        let rest = self.normal(&rest);
        let old = self.fraction(&rest, false);
        let h = self.radsimp_handle(&rest, symbolic, max_terms)?;
        let (mut n, mut d) = self.fraction(&h, false);
        if old != (n.clone(), d.clone()) {
            if !d.args().is_empty() {
                let was = (n.clone(), d.clone());
                n = self.signsimp(&n, false);
                d = self.signsimp(&d, false);
                let u = self.gfactors(&self.unevaluated_mul(vec![n.clone(), self.recip(&d)]));
                let ps = u.0.iter().map(|(k, v)| self.pow_(k, v)).collect();
                let u = self.unevaluated_mul(ps);
                (n, d) = self.fraction(&u, false);
                if old == (n.clone(), d.clone()) {
                    (n, d) = was;
                }
            }
            n = self.expand_mul_deep(&n);
            if d.as_number().is_some() || matches!(d.node(), Node::Add(_)) {
                let g = self.gcd_terms_full(
                    &self.unevaluated_mul(vec![n.clone(), self.recip(&d)]),
                    true,
                    true,
                );
                let (n2, d2) = self.fraction(&g, false);
                if d2.as_number().is_some() || self.count_ops(&d2) <= self.count_ops(&d) {
                    n = self.signsimp(&n2, true);
                    d = self.signsimp(&d2, true);
                    if let Node::Mul(_) = n.node() {
                        if sympy_args(&n)[0].as_number().is_some() {
                            n = self.mul_(sympy_args(&n));
                        }
                    }
                }
            }
        }
        let coeff = coeff.expr(self);
        let guarded = symbolic && old.1 != d && self.explicit_radical_conjugate(&old.1);
        let rest = self.unevaluated_mul(vec![n, self.recip(&d)]);
        if guarded {
            let zero = self.relational(Compound::Equality, &d, &self.zero())?;
            let rationalized = self.add_(vec![coeff, rest]);
            return Ok(self.piecewise(
                vec![(expr.clone(), zero), (rationalized, self.boolean(true))],
                true,
            ));
        }
        // `coeff + rest` is `Number.__add__`: two numbers are added as
        // numbers (`Float._new`: `0.0 + 0` is the integer 0).
        if let (Some(a), Some(b)) = (coeff.as_number(), rest.as_number())
            && let Some(s) = a.add(b)
        {
            return Ok(self.number(s));
        }
        Ok(self.add_(vec![coeff, rest]))
    }

    fn is_sqrt_factor(m: &Expr) -> bool {
        match m.node() {
            Node::Pow([_, x]) => {
                matches!(x.as_number(), Some(Number::Rational(r)) if r.denom() == &Integer::from(2))
            }
            Node::Special(Special::ImaginaryUnit) => true,
            _ => false,
        }
    }
    fn collect_sqrt_parts(&self, expr: &Expr) -> Result<(Expr, Expr)> {
        let (coeff, expr) = self.as_content_primitive(expr, true);
        let mut vars: Vec<Expr> = vec![];
        for a in self.make_add_args(&expr) {
            for m in self.make_mul_args(&a) {
                if crate::assume::is_number(&m) && Self::is_sqrt_factor(&m) && !vars.contains(&m) {
                    vars.push(m);
                }
            }
        }
        if vars.is_empty() {
            // `collect_const` with no vars would collect every number.
            return Ok((coeff, expr));
        }
        let d = self.collect_const(&expr, &vars, false)?;
        Ok((coeff, d))
    }
    fn split_gcd_exprs(&self, a: &[Expr]) -> Result<(Expr, Vec<Expr>, Vec<Expr>)> {
        let mut g = a[0].clone();
        let mut b1 = vec![g.clone()];
        let mut b2 = vec![];
        for x in &a[1..] {
            let g1 = match (g.as_number(), x.as_number()) {
                (Some(Number::Integer(p)), Some(Number::Integer(q))) => {
                    self.number(Number::Integer(p.gcd(q)))
                }
                _ => crate::ext::polys::polys().gcd(self, &g, x, &[])?,
            };
            if g1.is_one() {
                b2.push(x.clone());
            } else {
                g = g1;
                b1.push(x.clone());
            }
        }
        Ok((g, b1, b2))
    }
    fn sqrt_(&self, e: &Expr) -> Expr {
        self.pow_(
            e,
            &self.number(Number::rational(1.into(), 2.into()).unwrap()),
        )
    }
    fn recip(&self, e: &Expr) -> Expr {
        self.pow_(e, &self.int(-1))
    }
    fn ispow2(&self, d: &Expr, log2: bool, symbolic: bool) -> bool {
        let Node::Pow([_, e]) = d.node() else {
            return false;
        };
        let q = match e.as_number() {
            Some(Number::Rational(r)) => Some(r.denom().clone()),
            Some(Number::Integer(_)) => Some(Integer::from(1)),
            _ => None,
        };
        if q.as_ref() == Some(&Integer::from(2)) {
            return true;
        }
        let de = (q.is_none() && symbolic).then(|| self.fraction(e, false).1);
        if de
            .as_ref()
            .is_some_and(|x| x.as_number() == Some(&Number::int(2)))
        {
            return true;
        }
        if log2 {
            let q = match (&q, &de) {
                (Some(q), _) => q.clone(),
                (None, Some(x)) => match x.as_number() {
                    Some(Number::Integer(i)) => i.clone(),
                    _ => Integer::from(1),
                },
                _ => Integer::from(1),
            };
            if !q.is_one() {
                let big = q.to_big();
                if big > num_bigint::BigInt::from(0)
                    && (&big & (&big - 1u32)) == num_bigint::BigInt::from(0)
                {
                    return true;
                }
            }
        }
        false
    }
    /// In this two-term class the conjugate removes a genuine positive
    /// square root without any forced branch identity. Multiplication by
    /// it is valid except when it vanishes; preserve the original there.
    fn explicit_radical_conjugate(&self, den: &Expr) -> bool {
        let Node::Add(terms) = den.node() else {
            return false;
        };
        let [a, b] = terms.as_ref() else { return false };
        let body = |term: &Expr| {
            let (c, e) = self.as_coeff_mul_rational(term);
            c.is_rational().then_some(e)
        };
        let real_symbol =
            |e: &Expr| matches!(e.node(), Node::Symbol(_)) && ask(e, Fact::Real) == Some(true);
        let positive_root = |e: &Expr| {
            matches!(e.node(), Node::Pow([y, exp]) if matches!(y.node(), Node::Symbol(_))
                && ask(y, Fact::Positive) == Some(true)
                && exp.as_number() == Some(&Number::rational(1.into(), 2.into()).unwrap()))
        };
        let (Some(a), Some(b)) = (body(a), body(b)) else {
            return false;
        };
        (real_symbol(&a) && positive_root(&b)) || (real_symbol(&b) && positive_root(&a))
    }
    fn radsimp_handle(&self, expr: &Expr, symbolic: bool, max_terms: usize) -> Result<Expr> {
        crate::interrupt::check()?;
        if expr.args().is_empty() {
            return Ok(expr.clone());
        }
        if !Self::is_expr_node(expr) {
            let args = sympy_args(expr)
                .iter()
                .map(|a| self.radsimp_handle(a, symbolic, max_terms))
                .collect::<Result<Vec<_>>>()?;
            return self.rebuild(expr.node(), args);
        }
        let h = |e: &Expr| self.radsimp_handle(e, symbolic, max_terms);
        let (n, d) = self.fraction(expr, false);
        if d.args().is_empty() && n.args().is_empty() {
            return Ok(expr.clone());
        } else if !n.args().is_empty() {
            let args = sympy_args(&n).iter().map(h).collect::<Result<Vec<_>>>()?;
            let n = self.rebuild(n.node(), args)?;
            return Ok(self.unevaluated_mul(vec![n, h(&self.recip(&d))?]));
        } else if !n.is_one() {
            return Ok(self.unevaluated_mul(vec![n, h(&self.recip(&d))?]));
        } else if let Node::Mul(_) = d.node() {
            let parts = sympy_args(&d)
                .iter()
                .map(|di| h(&self.recip(di)))
                .collect::<Result<Vec<_>>>()?;
            return Ok(self.unevaluated_mul(parts));
        }
        // `expr` is 1/d, d not a product.
        if !symbolic && !self.free_symbols(&d).is_empty() {
            return Ok(expr.clone());
        }
        let manageable = manageable_denominator(&d);
        if !manageable && MAX_TERMS_ERROR.with(|m| m.borrow().is_none()) {
            return Ok(expr.clone());
        }
        if self.ispow2(&d, false, symbolic) {
            let Node::Pow([b, x]) = d.node() else {
                unreachable!()
            };
            let d2 = self.pow_(
                &self.sqrtdenest(&self.sqrt_(b), 3)?,
                &self.fraction(x, false).0,
            );
            if d2 != d {
                return h(&self.recip(&d2));
            }
        } else if let Node::Pow([b, x]) = d.node() {
            if ask(x, Fact::Integer) == Some(true) || ask(b, Fact::Positive) == Some(true) {
                return Ok(self.pow_(&h(&self.recip(b))?, x));
            }
        }
        if !(matches!(d.node(), Node::Add(_)) || self.ispow2(&d, false, symbolic)) {
            let args = sympy_args(&d).iter().map(h).collect::<Result<Vec<_>>>()?;
            return Ok(self.recip(&self.rebuild(d.node(), args)?));
        }
        let mut keep = true;
        let mut d = self.mexpand_(&d);
        if d.args().is_empty() {
            return Ok(self.recip(&d));
        }
        if manageable && crate::assume::is_number(&d) {
            let nd = self.nsimplify(&d, &crate::nsimplify::NsimplifyOpts::default())?;
            if nd.as_number().is_some() && self.equals_is_true(&nd, &d)? {
                return Ok(self.recip(&nd));
            }
        }
        let mut n = self.one();
        loop {
            crate::interrupt::check()?;
            // collect similar terms
            let mut collected: Vec<(Vec<Expr>, Vec<Expr>)> = vec![];
            for m in self.make_add_args(&d) {
                crate::interrupt::check()?;
                let mut p2 = vec![];
                let mut other = vec![];
                for i in self.make_mul_args(&m) {
                    crate::interrupt::check()?;
                    if self.ispow2(&i, true, symbolic) {
                        let Node::Pow([b, x]) = i.node() else {
                            unreachable!()
                        };
                        if x.as_number() == Some(&Number::rational(1.into(), 2.into()).unwrap()) {
                            p2.push(b.clone());
                        } else if half_power_radicand_exact(b, x) {
                            p2.push(self.pow_(b, &self.mul_(vec![self.int(2), x.clone()])));
                        } else {
                            // `b**x = sqrt(b**(2*x))` fails off the
                            // nonnegative reals (x = 3/2, b = -1 + 2i):
                            // keep the factor opaque.
                            other.push(i.clone());
                        }
                    } else if matches!(i.node(), Node::Special(Special::ImaginaryUnit)) {
                        p2.push(self.int(-1));
                    } else {
                        other.push(i);
                    }
                }
                ordered(&mut p2);
                let o = self.mul_(other);
                match collected.iter_mut().find(|(k, _)| *k == p2) {
                    Some(e) => e.1.push(o),
                    None => collected.push((p2, vec![o])),
                }
            }
            // `ordered(collected.items())`: by node count, then the
            // sort key of the (tuple, list) pair.
            let mut keyed: Vec<(f64, Key, Collected)> = collected
                .into_iter()
                .map(|(k, v)| {
                    let nodes = 1.0
                        + (1.0 + k.iter().map(node_count).sum::<f64>())
                        + (1.0 + v.iter().map(node_count).sum::<f64>());
                    let key = iterable_key(
                        "tuple",
                        vec![
                            iterable_key("tuple", k.iter().map(sort_key).collect()),
                            iterable_key("list", v.iter().map(sort_key).collect()),
                        ],
                    );
                    (nodes, key, (k, v))
                })
                .collect();
            keyed.sort_by(|a, b| {
                a.0.partial_cmp(&b.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.1.cmp(&b.1))
            });
            let rterms: Vec<(Expr, Expr)> = keyed
                .into_iter()
                .map(|(_, _, (k, v))| (self.mul_(k), self.add_(v)))
                .collect();
            let nrad = rterms.len() - usize::from(rterms[0].0.is_one());
            if nrad < 1 {
                break;
            } else if let Some(m) = MAX_TERMS_ERROR.with(|m| m.borrow().clone()) {
                return Err(Error::Type(m));
            } else if !manageable || nrad > max_terms {
                keep = false;
                break;
            }
            if rterms.len() > 4 {
                let ok = rterms.iter().all(|(x, y)| {
                    matches!(x.as_number(), Some(Number::Integer(_)))
                        && matches!(
                            self.pow_(y, &self.int(2)).as_number(),
                            Some(Number::Integer(_) | Number::Rational(_))
                        )
                });
                if ok {
                    let terms = rterms
                        .iter()
                        .map(|(x, y)| self.mul_(vec![self.sqrt_(x), y.clone()]))
                        .collect();
                    let (nd, dd) = self.rad_rationalize(&self.one(), &self.raw_add(terms))?;
                    n = self.mul_(vec![n, nd]);
                    d = dd;
                } else {
                    keep = false;
                }
                break;
            }
            let num = self.powsimp(
                &self.radsimp_num(&rterms),
                false,
                crate::powsimp::Combine::All,
                false,
            );
            n = self.mul_(vec![n, num.clone()]);
            let old_d = d;
            let md = self.mexpand_(&self.mul_(vec![old_d.clone(), num]));
            // Never with force: it takes every symbol for positive, which turns
            // Abs(x) and re(x) into x and im(x) into 0.
            d = self.powdenest(&md);
            if d == old_d
                || post_order(std::slice::from_ref(&d)).iter().any(|x| {
                    x.is_zero()
                        || matches!(
                            x.node(),
                            Node::Special(Special::NaN | Special::ComplexInfinity)
                        )
                })
            {
                return Ok(expr.clone());
            }
            if d.args().is_empty() {
                break;
            }
        }
        if !keep {
            return Ok(expr.clone());
        }
        Ok(self.unevaluated_mul(vec![n, self.recip(&d)]))
    }
    fn radsimp_num(&self, rterms: &[(Expr, Expr)]) -> Expr {
        let m = |xs: Vec<Expr>| self.mul_(xs);
        let i = |k: i64| self.int(k);
        let sq = |e: &Expr| self.sqrt_(e);
        let p = |e: &Expr, k: i64| self.pow_(e, &self.int(k));
        match rterms.len() {
            1 => sq(&rterms[0].0),
            2 => {
                let ((a_, a), (b_, b)) = (&rterms[0], &rterms[1]);
                self.add_(vec![
                    m(vec![sq(a_), a.clone()]),
                    m(vec![i(-1), sq(b_), b.clone()]),
                ])
            }
            3 => {
                let ((a_, a), (b_, b), (c_, c)) = (&rterms[0], &rterms[1], &rterms[2]);
                let f1 = self.add_(vec![
                    m(vec![sq(a_), a.clone()]),
                    m(vec![sq(b_), b.clone()]),
                    m(vec![i(-1), sq(c_), c.clone()]),
                ]);
                let f2 = self.add_(vec![
                    m(vec![i(2), sq(a_), sq(b_), a.clone(), b.clone()]),
                    m(vec![i(-1), a_.clone(), p(a, 2)]),
                    m(vec![i(-1), b_.clone(), p(b, 2)]),
                    m(vec![c_.clone(), p(c, 2)]),
                ]);
                m(vec![f1, f2])
            }
            _ => {
                let ((a_, a), (b_, b), (c_, c), (d_, d)) =
                    (&rterms[0], &rterms[1], &rterms[2], &rterms[3]);
                let f1 = self.add_(vec![
                    m(vec![sq(a_), a.clone()]),
                    m(vec![sq(b_), b.clone()]),
                    m(vec![i(-1), sq(c_), c.clone()]),
                    m(vec![i(-1), sq(d_), d.clone()]),
                ]);
                let f2 = self.add_(vec![
                    m(vec![i(2), sq(a_), sq(b_), a.clone(), b.clone()]),
                    m(vec![i(-1), a_.clone(), p(a, 2)]),
                    m(vec![i(-1), b_.clone(), p(b, 2)]),
                    m(vec![i(-2), sq(c_), sq(d_), c.clone(), d.clone()]),
                    m(vec![c_.clone(), p(c, 2)]),
                    m(vec![d_.clone(), p(d, 2)]),
                ]);
                let f3 = self.add_(vec![
                    m(vec![
                        i(-8),
                        sq(a_),
                        sq(b_),
                        sq(c_),
                        sq(d_),
                        a.clone(),
                        b.clone(),
                        c.clone(),
                        d.clone(),
                    ]),
                    m(vec![p(a_, 2), p(a, 4)]),
                    m(vec![i(-2), a_.clone(), b_.clone(), p(a, 2), p(b, 2)]),
                    m(vec![i(-2), a_.clone(), c_.clone(), p(a, 2), p(c, 2)]),
                    m(vec![i(-2), a_.clone(), d_.clone(), p(a, 2), p(d, 2)]),
                    m(vec![p(b_, 2), p(b, 4)]),
                    m(vec![i(-2), b_.clone(), c_.clone(), p(b, 2), p(c, 2)]),
                    m(vec![i(-2), b_.clone(), d_.clone(), p(b, 2), p(d, 2)]),
                    m(vec![p(c_, 2), p(c, 4)]),
                    m(vec![i(-2), c_.clone(), d_.clone(), p(c, 2), p(d, 2)]),
                    m(vec![p(d_, 2), p(d, 4)]),
                ]);
                m(vec![f1, f2, f3])
            }
        }
    }
}

/// Whether `b**x == sqrt(b**(2*x))` holds for every value of `b`:
/// for a rational `0 < x <= 1/2` the principal branches agree
/// (`|2*x*arg(b)| <= pi`), and for a nonnegative base with a real
/// exponent both sides are `exp(x*log(b))`.
fn half_power_radicand_exact(b: &Expr, x: &Expr) -> bool {
    if let Some(Number::Rational(r)) = x.as_number() {
        let (p, q) = (r.numer().to_big(), r.denom().to_big());
        if p > num_bigint::BigInt::from(0) && p * 2u32 <= q {
            return true;
        }
    }
    ask(b, Fact::Nonnegative) == Some(true) && ask(x, Fact::Real) == Some(true)
}
