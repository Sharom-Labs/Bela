//! General content, coefficient and factor decomposition used by constructors.
use super::num::Coeff;
use crate::expr::{Context, Expr, Node};
use crate::number::{Integer, Number};
use crate::order::sympy_args;

thread_local! {
    /// `as_content_primitive` of sums, products and powers.
    static CONTENT_PRIMITIVE: super::memo::Memo<(bool, bool), (Expr, Expr)> = Default::default();
}

/// Empty the `as_content_primitive` memo.
pub(super) fn clear_memo() {
    super::memo::clear(&CONTENT_PRIMITIVE);
}

impl Context {
    /// `e.args_cnc()` (with `split_1`): the commutative factors of
    /// `Mul.make_args(e)` before the first noncommutative one, and the
    /// rest.
    pub fn args_cnc_split(&self, e: &Expr) -> (Vec<Expr>, Vec<Expr>) {
        let mut args = self.make_mul_args(e);
        let i = args
            .iter()
            .position(|a| !crate::assume::commutes(a))
            .unwrap_or(args.len());
        let nc = args.split_off(i);
        if let Some(n) = args.first().and_then(Coeff::of) {
            if n.is_number_class() && n.is_negative() && !n.is_minus_one() {
                args.splice(0..1, [self.int(-1), n.neg().expr(self)]);
            }
        }
        (args, nc)
    }

    /// `e.as_content_primitive(radical=False, clear)`.
    pub fn as_content_primitive(&self, e: &Expr, clear: bool) -> (Expr, Expr) {
        self.as_content_primitive_r(e, false, clear)
    }

    /// SymPy's `e.as_content_primitive(radical, clear)`: `(c, p)` with
    /// `e == c*p`, `c` a positive Rational pulled out of the sums, products
    /// and powers of `e` (with `radical`, also a common radical of a sum's
    /// terms).
    pub fn content_primitive(
        &self,
        e: &Expr,
        radical: bool,
        clear: bool,
    ) -> crate::Result<(Expr, Expr)> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        Ok(self.as_content_primitive_r(e, radical, clear))
    }

    /// `e.as_content_primitive(radical, clear)`. `factor_terms` asks for
    /// the content of every sum and product, and again for each of their
    /// terms, so the answers for compound expressions are kept.
    pub fn as_content_primitive_r(&self, e: &Expr, radical: bool, clear: bool) -> (Expr, Expr) {
        if matches!(e.node(), Node::Add(_) | Node::Mul(_) | Node::Pow(_)) {
            let dummies = crate::expr::dummy_count();
            crate::recursion::nested_or(
                || (self.one(), e.clone()),
                || {
                    super::memo::memoized_checked(
                        &CONTENT_PRIMITIVE,
                        16384,
                        self,
                        e,
                        (radical, clear),
                        || self.as_content_primitive_uncached(e, radical, clear),
                        |_| crate::expr::dummy_count() == dummies,
                    )
                },
            )
        } else {
            self.as_content_primitive_uncached(e, radical, clear)
        }
    }

    fn as_content_primitive_uncached(&self, e: &Expr, radical: bool, clear: bool) -> (Expr, Expr) {
        match e.node() {
            Node::Number(n) if n.is_exact() => {
                if n.is_zero() {
                    (self.one(), e.clone())
                } else if n.is_positive() {
                    (e.clone(), self.one())
                } else {
                    (self.number(n.neg()), self.int(-1))
                }
            }
            Node::Add(_) => {
                let parts = sympy_args(e)
                    .iter()
                    .map(|a| {
                        let (c, p) = self.as_content_primitive_r(a, radical, clear);
                        self.keep_coeff(&c, &p)
                    })
                    .collect();
                let sum = self.add_(parts);
                let (con, mut prim) = match sum.node() {
                    Node::Add(_) => {
                        let (c, p) = self.primitive(&sum);
                        (self.number(c), p)
                    }
                    _ => {
                        // Expr.primitive on a reconstructed non-sum:
                        // zero has unit content (not (0, 1)), and rational
                        // content must remain positive.
                        if sum.is_zero() {
                            (self.one(), self.zero())
                        } else {
                            let (c, p) = self.as_coeff_mul(&sum);
                            if c.is_rational() {
                                if c.is_negative() {
                                    (c.neg().expr(self), self.neg_(&p))
                                } else {
                                    (c.expr(self), p)
                                }
                            } else {
                                (self.one(), sum.clone())
                            }
                        }
                    }
                };
                let mut con = con;
                if !clear
                    && !matches!(con.as_number(), Some(Number::Integer(_)))
                    && matches!(prim.node(), Node::Add(_))
                {
                    let (n, d) = self.as_numer_denom(&con);
                    let p2 = self.div_(&prim, &d);
                    let ints = sympy_args(&p2)
                        .iter()
                        .any(|a| self.as_coeff_mul(a).0.is_integer());
                    if ints {
                        prim = p2;
                        con = n;
                    }
                }
                if radical && matches!(prim.node(), Node::Add(_)) {
                    prim = self.remove_common_radical(&prim);
                }
                (con, prim)
            }
            Node::Mul(_) => {
                let mut coef = Coeff::int(1);
                let mut args = Vec::new();
                for a in sympy_args(e) {
                    let (c, p) = self.as_content_primitive_r(&a, radical, clear);
                    coef = coef.mul(&Coeff::of(&c).unwrap_or(Coeff::int(1)));
                    if !p.is_one() {
                        args.push(p);
                    }
                }
                (coef.expr(self), self.mul_(args))
            }
            Node::Pow(_) => {
                let (b, ex) = self.as_base_exp(e);
                let (bc, bp) = self.as_content_primitive_r(&b, radical, clear);
                let b = self.keep_coeff(&bc, &bp);
                let (ce, pe) = self.as_content_primitive_r(&ex, radical, clear);
                if b.as_number().is_some_and(Number::is_exact) {
                    let (h, t) = self.as_coeff_add(&pe);
                    if h.is_rational() && !b.is_zero() {
                        let ceh = Coeff::of(&ce).unwrap().mul(&h);
                        let mut cpow = self.pow_(&b, &ceh.expr(self));
                        let mut r = self.zero();
                        if !cpow.as_number().is_some_and(Number::is_exact) {
                            let (p, q) = ceh.as_fraction().unwrap();
                            let (iceh, rr) = p.div_mod_floor(&q);
                            cpow = self.pow_(&b, &self.number(Number::Integer(iceh)));
                            r = self.number(Number::Integer(rr));
                            // r/ce/ceh.q
                            let q_e = self.number(Number::Integer(q));
                            r = self.div_(&self.div_(&r, &ce), &q_e);
                        }
                        let inner = self.add_(vec![t, r]);
                        let ex2 = self.keep_coeff(&ce, &inner);
                        return (cpow, self.pow_(&b, &ex2));
                    }
                }
                let ex = self.keep_coeff(&ce, &pe);
                if ex.as_number().is_some_and(Number::is_exact) && matches!(b.node(), Node::Mul(_))
                {
                    let (h, t) = self.as_content_primitive_r(&b, radical, clear);
                    let hp = self.pow_(&h, &ex);
                    let (c, m) = self.as_coeff_mul(&hp);
                    let (m, me) = self.as_base_exp(&m);
                    if m.is_one() || me == ex {
                        return (c.expr(self), self.pow_(&self.keep_coeff(&m, &t), &ex));
                    }
                }
                (self.one(), self.pow_(&b, &ex))
            }
            _ => (self.one(), e.clone()),
        }
    }

    /// `Add.as_content_primitive(radical=True)`'s last step: divide out a
    /// radical common to all terms of the primitive sum `prim`.
    fn remove_common_radical(&self, prim: &Expr) -> Expr {
        use crate::number::Integer;
        let args = sympy_args(prim);
        // Per term: denominator q -> product of |b|**p over b**(p/q).
        let mut rads: Vec<Vec<(Integer, Integer)>> = vec![];
        let mut common: Option<Vec<Integer>> = None;
        for m in &args {
            let mut term: Vec<(Integer, Integer)> = vec![];
            for ai in self.make_mul_args(m) {
                if let Node::Pow([b, x]) = ai.node() {
                    if let (Some(Number::Integer(bi)), Some(Number::Rational(r))) =
                        (b.as_number(), x.as_number())
                    {
                        let (p, q) = (r.numer().clone(), r.denom().clone());
                        let Some(p) = p.to_u32() else { continue };
                        let v = bi.abs().pow(p);
                        match term.iter_mut().find(|(k, _)| *k == q) {
                            Some(t) => t.1 = t.1.mul(&v),
                            None => term.push((q, v)),
                        }
                    }
                }
            }
            if term.is_empty() {
                return prim.clone();
            }
            let qs: Vec<Integer> = term.iter().map(|(q, _)| q.clone()).collect();
            common = Some(match common {
                None => qs,
                Some(c) => c.into_iter().filter(|q| qs.contains(q)).collect(),
            });
            if common.as_ref().unwrap().is_empty() {
                return prim.clone();
            }
            rads.push(term);
        }
        let mut g_parts = vec![];
        for q in common.unwrap_or_default() {
            let mut g = Integer::from(0);
            for r in &rads {
                let v = &r.iter().find(|(k, _)| *k == q).unwrap().1;
                g = g.gcd(v);
            }
            if !g.is_one() {
                let ex = self.number(Number::rational(Integer::from(1), q).unwrap());
                g_parts.push(self.pow_(&self.number(Number::Integer(g)), &ex));
            }
        }
        if g_parts.is_empty() {
            return prim.clone();
        }
        let g = self.mul_(g_parts);
        let new: Vec<Expr> = args.iter().map(|a| self.div_(a, &g)).collect();
        self.mul_(vec![g, self.add_(new)])
    }

    /// `_keep_coeff(coeff, factors, clear, sign)`.
    pub fn keep_coeff_with(&self, coeff: &Expr, factors: &Expr, clear: bool, sign: bool) -> Expr {
        let (coeff, factors) = match (Coeff::of(coeff), Coeff::of(factors)) {
            (Some(c), _) if c.is_number_class() => (c, factors.clone()),
            (_, Some(f)) if f.is_number_class() => (f, coeff.clone()),
            _ => return self.mul_(vec![coeff.clone(), factors.clone()]),
        };
        let ce = coeff.expr(self);
        if factors.is_one() {
            return ce;
        }
        if coeff.is_one() {
            return factors;
        }
        if coeff.is_minus_one() && !sign {
            return self.neg_(&factors);
        }
        match factors.node() {
            Node::Add(_) => {
                if !clear && coeff.is_rational() && !coeff.is_integer() {
                    let args: Vec<(Expr, Expr)> = sympy_args(&factors)
                        .iter()
                        .map(|i| {
                            let (ci, m) = self.as_coeff_mul(i);
                            (self.keep_coeff_with(&ci.expr(self), &ce, true, false), m)
                        })
                        .collect();
                    if args
                        .iter()
                        .any(|(ci, _)| matches!(ci.as_number(), Some(Number::Integer(_))))
                    {
                        let terms = args
                            .into_iter()
                            .map(|(ci, m)| {
                                if ci.is_one() {
                                    m
                                } else {
                                    // Mul._from_args preserves the coefficient
                                    // first, even for held products like -1*1.
                                    self.ordered_assoc(vec![ci, m], Node::Mul, 1)
                                }
                            })
                            .collect();
                        return self.ordered_assoc(terms, Node::Add, 0);
                    }
                }
                self.raw_mul(vec![ce, factors])
            }
            Node::Mul(_) => {
                let mut margs = sympy_args(&factors);
                match Coeff::of(&margs[0]).filter(Coeff::is_number_class) {
                    Some(m0) => {
                        let m = m0.mul(&coeff);
                        if m.is_one() {
                            margs.remove(0);
                        } else {
                            margs[0] = m.expr(self);
                        }
                    }
                    None => margs.insert(0, ce),
                }
                self.raw_mul(margs)
            }
            _ => {
                let m = self.coeff_times(&coeff, &factors);
                if Coeff::of(&m).is_some_and(|c| c.is_number_class())
                    && !Coeff::of(&factors).is_some_and(|c| c.is_number_class())
                {
                    self.raw_mul(vec![ce, factors])
                } else {
                    m
                }
            }
        }
    }

    /// `decompose_power(factor)`.
    pub fn decompose_power(&self, factor: &Expr) -> (Expr, Integer) {
        let (base, exp) = self.as_base_exp(factor);
        if let Some(n) = Coeff::of(&exp).filter(Coeff::is_number_class) {
            return match n {
                Coeff::Num(Number::Integer(i)) => (base, i),
                Coeff::Num(Number::Rational(r)) => {
                    let root = self.pow_(&base, &self.rat(Integer::ONE, r.denom().clone()));
                    (root, r.numer().clone())
                }
                _ => (factor.clone(), Integer::ONE),
            };
        }
        let (co, tail) = self.as_coeff_mul_rational(&exp);
        match co.as_fraction() {
            Some((p, q)) if p == Integer::Small(-1) && q.is_one() => {
                (self.pow_(&base, &tail), Integer::Small(-1))
            }
            Some((p, q)) if !(p.is_one() && q.is_one()) => {
                let inv = self.rat(Integer::ONE, q);
                let tail = self.keep_coeff(&inv, &tail);
                (self.pow_(&base, &tail), p)
            }
            _ => (factor.clone(), Integer::ONE),
        }
    }
}

#[cfg(test)]
#[path = "factor_support/pure_hooks_tests.rs"]
mod pure_hooks_tests;
