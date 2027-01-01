//! Helpers that SymPy's automatic evaluation calls into: `as_numer_denom`,
//! `Add.primitive` and `signsimp` (with its `sub_pre`/`sub_post` passes).

use super::num::Coeff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Integer, Number};
use crate::order::{SortKeys, sympy_args};
use crate::traverse::post_order;

thread_local! {
    /// `e.as_numer_denom()` of sums, products and powers.
    static NUMER_DENOM: super::memo::Memo<(), (Expr, Expr)> = Default::default();
}

/// Empty the `as_numer_denom` memo.
pub(super) fn clear_memo() {
    super::memo::clear(&NUMER_DENOM);
}

impl Context {
    /// `e.as_numer_denom()`.
    pub fn as_numer_denom(&self, e: &Expr) -> (Expr, Expr) {
        if e.args().is_empty() {
            return self.as_numer_denom_uncached(e);
        }
        crate::recursion::nested_or(
            || (e.clone(), self.one()),
            || self.as_numer_denom_memoized(e),
        )
    }

    fn as_numer_denom_memoized(&self, e: &Expr) -> (Expr, Expr) {
        // Callers that walk an expression ask again for every subterm
        // (`powsimp`, the sign handlers, `unrad`, domain construction).
        match e.node() {
            Node::Add(_) | Node::Mul(_) | Node::Pow(_) => {
                super::memo::memoized(&NUMER_DENOM, 8192, self, e, (), || {
                    self.as_numer_denom_uncached(e)
                })
            }
            _ => self.as_numer_denom_uncached(e),
        }
    }

    fn as_numer_denom_uncached(&self, e: &Expr) -> (Expr, Expr) {
        match e.node() {
            // A noncommutative power stays whole.
            Node::Pow(_) | Node::Func(Func::Exp | Func::ExpPolar, _)
                if !crate::assume::commutes(e) =>
            {
                (e.clone(), self.one())
            }
            Node::Number(Number::Rational(r)) => (
                self.number(Number::Integer(r.numer().clone())),
                self.number(Number::Integer(r.denom().clone())),
            ),
            Node::Mul(_) => {
                let (ns, ds): (Vec<Expr>, Vec<Expr>) =
                    sympy_args(e).iter().map(|f| self.as_numer_denom(f)).unzip();
                (self.mul_(ns), self.mul_(ds))
            }
            // A noncommutative power is its own numerator.
            Node::Pow(_) if !crate::assume::commutes(e) => (e.clone(), self.one()),
            Node::Pow(_) => self.pow_numer_denom(e),
            Node::Add(_) => self.add_numer_denom(e),
            // `ExpBase.as_numer_denom` (exp and exp_polar): a negative
            // exponent goes below.
            Node::Func(f @ (Func::Exp | Func::ExpPolar), a) => {
                let x = &a[0];
                let mut neg = facts(x).negative() == Some(true);
                if !neg && facts(&self.neg_(x)).negative() != Some(true) {
                    neg = self.could_extract_minus_sign(x);
                }
                if neg {
                    (self.one(), self.func_(*f, vec![self.neg_(x)]))
                } else {
                    (e.clone(), self.one())
                }
            }
            _ => (e.clone(), self.one()),
        }
    }

    /// `Pow.as_numer_denom`.
    fn pow_numer_denom(&self, e: &Expr) -> (Expr, Expr) {
        let (base, mut exp) = self.as_base_exp(e);
        let (mut n, mut d) = self.as_numer_denom(&base);
        let fe = facts(&exp);
        let mut neg_exp = fe.negative();
        if matches!(exp.node(), Node::Mul(_))
            && neg_exp != Some(true)
            && fe.positive() != Some(true)
        {
            neg_exp = Some(self.could_extract_minus_sign(&exp));
        }
        let int_exp = fe.integer();
        if !(facts(&d).extended_real() == Some(true) || int_exp == Some(true)) {
            n = base.clone();
            d = self.one();
        }
        let dnonpos = facts(&d).nonpositive();
        if dnonpos == Some(true) {
            n = self.neg_(&n);
            d = self.neg_(&d);
        } else if dnonpos.is_none() && int_exp != Some(true) {
            n = base.clone();
            d = self.one();
        }
        if neg_exp == Some(true) {
            std::mem::swap(&mut n, &mut d);
            exp = self.neg_(&exp);
        }
        // An absent factor stays absent even if the exponent may be
        // infinite. Inserting a held 1**exp here can change definedness and
        // make a subsequent fraction split return its own input as numerator.
        match (n.is_one(), d.is_one()) {
            (true, true) => (e.clone(), d),
            (true, false) => (n, self.pow_(&d, &exp)),
            (false, true) => (self.pow_(&n, &exp), d),
            (false, false) => (self.pow_(&n, &exp), self.pow_(&d, &exp)),
        }
    }

    /// `Add.primitive()`: `(content, primitive)` with rational content.
    pub fn primitive(&self, e: &Expr) -> (Number, Expr) {
        let args = sympy_args(e);
        let mut terms: Vec<(Integer, Integer, Expr)> = Vec::with_capacity(args.len());
        let mut inf = false;
        for a in &args {
            let (c, m) = self.as_coeff_mul(a);
            let (c, m) = match c.as_fraction() {
                Some(pq) if c.is_rational() => (pq, m),
                _ => ((Integer::ONE, Integer::ONE), a.clone()),
            };
            inf = inf || matches!(m.node(), Node::Special(Special::ComplexInfinity));
            terms.push((c.0, c.1, m));
        }
        let mut ngcd = Integer::ZERO;
        let mut dlcm = Integer::ONE;
        for (p, q, _) in &terms {
            if inf && q.is_zero() {
                continue;
            }
            ngcd = ngcd.gcd(p);
            let g = dlcm.gcd(q);
            dlcm = dlcm.mul(q).div_mod_floor(&g).0;
        }
        // A zero ngcd means every rational coefficient is zero (a held sum
        // like `0 + 0`): there is no content to divide out, and SymPy's
        // `p // ngcd` would raise ZeroDivisionError.
        if ngcd.is_zero() || (ngcd.is_one() && dlcm.is_one()) {
            return (Number::one(), e.clone());
        }
        let mut out: Vec<Expr> = terms
            .into_iter()
            .map(|(p, q, term)| {
                let k = p.div_mod_floor(&ngcd).0.mul(&dlcm.div_mod_floor(&q).0);
                self.keep_coeff(&self.number(Number::Integer(k)), &term)
            })
            .collect();
        let c = if Coeff::of(&out[0]).is_some() {
            Some(out.remove(0))
        } else {
            None
        };
        out.extend(c);
        // `self._new_rawargs(*terms)`: the sum keeps the instance's
        // commutativity (Add.flatten's, which ignores Order terms), so
        // `prim/d` still distributes over a sum with an Order term.
        let prim = self.raw_add(out);
        let prim = if crate::assume::commutes(e) {
            self.evaluated_assoc(prim)
        } else {
            prim
        };
        (Number::rational(ngcd, dlcm).unwrap(), prim)
    }

    /// `Add.as_numer_denom`.
    fn add_numer_denom(&self, e: &Expr) -> (Expr, Expr) {
        let (content, expr) = self.primitive(e);
        if !matches!(expr.node(), Node::Add(_)) {
            let m = self.raw_mul(vec![self.number(content), expr]);
            return self.as_numer_denom(&m);
        }
        let (p, q) = content.as_fraction().unwrap();
        let (ncon, dcon) = (
            self.number(Number::Integer(p)),
            self.number(Number::Integer(q)),
        );
        // denominator -> numerators, in first-seen order
        let mut nd: Vec<(Expr, Vec<Expr>)> = Vec::new();
        for f in sympy_args(&expr) {
            let (ni, di) = self.as_numer_denom(&f);
            match nd.iter_mut().find(|(d, _)| *d == di) {
                Some((_, ns)) => ns.push(ni),
                None => nd.push((di, vec![ni])),
            }
        }
        if nd.len() == 1 {
            let (d, ns) = nd.pop().unwrap();
            let n = self.add_(ns.iter().map(|ni| self.keep_coeff(&ncon, ni)).collect());
            return (n, self.keep_coeff(&dcon, &d));
        }
        let nd2: Vec<(Expr, Expr)> = nd
            .into_iter()
            .map(|(d, ns)| {
                let n = if ns.len() > 1 {
                    self.add_(ns)
                } else {
                    ns.into_iter().next().unwrap()
                };
                (d, n)
            })
            .collect();
        let denoms: Vec<Expr> = nd2.iter().map(|(d, _)| d.clone()).collect();
        let numers: Vec<Expr> = nd2.iter().map(|(_, n)| n.clone()).collect();
        let n = self.add_(
            (0..numers.len())
                .map(|i| {
                    let mut f: Vec<Expr> = denoms[..i].to_vec();
                    f.push(numers[i].clone());
                    f.extend_from_slice(&denoms[i + 1..]);
                    self.mul_(f)
                })
                .collect(),
        );
        let d = self.mul_(denoms);
        (self.keep_coeff(&ncon, &n), self.keep_coeff(&dcon, &d))
    }

    /// `signsimp(e, evaluate)`.
    /// `signsimp(expr, evaluate)`.
    pub fn signsimp_pub(&self, e: &Expr, evaluate: bool) -> crate::Result<Expr> {
        if !self.owns(e) {
            return Err(crate::Error::ContextMismatch);
        }
        Ok(self.signsimp(e, evaluate))
    }

    pub fn signsimp(&self, e: &Expr, evaluate: bool) -> Expr {
        if is_atom(e) {
            return e.clone();
        }
        // `expr.replace(lambda x: x.is_Mul and -(-x) != x, lambda x: -(-x))`
        let renorm = |e: &Expr| -> Expr {
            self.replace_bottom_up_pure(e, &mut |x| {
                if matches!(x.node(), Node::Mul(_)) {
                    if self.neg_neg_is_self(x) {
                        return Ok(None);
                    }
                    let nn = self.neg_(&self.neg_(x));
                    if nn != *x {
                        return Ok(Some(nn));
                    }
                }
                Ok(None)
            })
            // Only the recursion limit fails (the error is deferred).
            .unwrap_or_else(|_| e.clone())
        };
        let e = renorm(e);
        let e = self.sub_post(&self.sub_pre(&e));
        if is_atom(&e) {
            return e;
        }
        if let Node::Add(_) = e.node() {
            let rv = self.add_(
                sympy_args(&e)
                    .iter()
                    .map(|a| self.signsimp(a, true))
                    .collect(),
            );
            if !evaluate && matches!(rv.node(), Node::Add(_)) && self.could_extract_minus_sign(&rv)
            {
                return self.raw_mul(vec![self.int(-1), self.neg_(&rv)]);
            }
            return rv;
        }
        if evaluate { renorm(&e) } else { e }
    }

    /// `cse_opts.sub_pre`: write sums that could extract a minus sign as
    /// `-1 * (-sum)`.
    pub(crate) fn sub_pre(&self, e: &Expr) -> Expr {
        let mut reps: ExprMap<Expr> = ExprMap::default();
        let mut ignore = ExprSet::default();
        // SymPy's first pass iterates the set of sums, unsorted.
        for a in adds(e) {
            if !self.could_extract_minus_sign(&a) {
                continue;
            }
            let na = self.neg_(&a);
            if matches!(na.node(), Node::Mul(_)) {
                ignore.insert(a);
                continue;
            }
            reps.insert(a, self.raw_mul(vec![self.int(-1), na]));
        }
        let e = self.xreplace_one(e, &reps);
        let mut negs: ExprMap<Expr> = ExprMap::default();
        for a in keyed_adds(&e) {
            if ignore.contains(&a) {
                continue;
            }
            if let Some(r) = reps.get(&a) {
                negs.insert(a, r.clone());
            } else if self.could_extract_minus_sign(&a) {
                let na = self.neg_(&a);
                // Mul._from_args([1, -1, -a]); kept as a marker for sub_post.
                negs.insert(
                    a,
                    self.intern(Node::Mul(Box::new([self.one(), self.int(-1), na]))),
                );
            }
        }
        self.xreplace_one(&e, &negs)
    }

    /// `cse_opts.sub_post`: turn the `1 * -1 * x` markers into `-x`.
    pub(crate) fn sub_post(&self, e: &Expr) -> Expr {
        let mut e = e.clone();
        let markers: Vec<Expr> = post_order(std::slice::from_ref(&e))
            .into_iter()
            .filter(|n| {
                matches!(n.node(), Node::Mul(xs) if xs.iter().any(Expr::is_one)
                    && xs.iter().any(|x| x.as_number().is_some_and(Number::is_minus_one)))
            })
            .collect();
        for node in markers.into_iter().rev() {
            let mut rest = node.args().to_vec();
            let one = rest.iter().position(Expr::is_one).unwrap();
            rest.remove(one);
            let m1 = rest
                .iter()
                .position(|x| x.as_number().is_some_and(Number::is_minus_one))
                .unwrap();
            rest.remove(m1);
            let replacement = self.neg_(&self.raw_mul(rest));
            let map: ExprMap<Expr> = [(node, replacement)].into_iter().collect();
            e = self.xreplace_one(&e, &map);
        }
        e
    }

    /// `e.xreplace(map)`, rebuilding (and evaluating) the nodes above.
    pub fn xreplace_one(&self, e: &Expr, map: &ExprMap<Expr>) -> Expr {
        if map.is_empty() {
            return e.clone();
        }
        match crate::subs::xreplace(std::slice::from_ref(e), map) {
            Ok(mut v) => v.pop().unwrap(),
            Err(err) => {
                // An invalid comparison, say: raised when the result
                // reaches the caller.
                super::defer_error(err);
                e.clone()
            }
        }
    }
}

impl Context {
    /// `e.as_coeff_Add()`: a numeric term and the rest of a sum.
    pub fn as_coeff_add(&self, e: &Expr) -> (Coeff, Expr) {
        if let Some(c) = Coeff::of(e).filter(Coeff::is_number_class) {
            return (c, self.zero());
        }
        if let Node::Add(xs) = e.node() {
            if let Some(i) = xs
                .iter()
                .position(|x| Coeff::of(x).is_some_and(|c| c.is_number_class()))
            {
                let mut rest = xs.to_vec();
                let c = Coeff::of(&rest.remove(i)).unwrap();
                return (c, self.raw_add(rest));
            }
        }
        (Coeff::int(0), e.clone())
    }

    /// `pure_complex(v)`: `(re, im)` when `v` is `a + b*I` for numbers `a`, `b`.
    pub fn pure_complex(&self, v: &Expr) -> Option<(Coeff, Coeff)> {
        let (h, t) = self.as_coeff_add(v);
        if t.is_zero() {
            return None;
        }
        let (c, i) = self.as_coeff_mul(&t);
        is_imaginary_unit(&i).then_some((h, c))
    }

    /// Public `pure_complex(v, or_real)` helper used by shared adapters.
    pub fn evalf_pure_complex(
        &self,
        v: &Expr,
        or_real: bool,
    ) -> crate::Result<Option<(Expr, Expr)>> {
        self.check(v)?;
        if !super::logic::is_expr(v) {
            return Err(crate::Error::Attribute(format!(
                "'{}' object has no attribute 'as_coeff_Add'",
                crate::order::class_name(v)
            )));
        }
        let (h, t) = self.as_coeff_add(v);
        if t.is_zero() {
            return Ok(or_real.then(|| (h.expr(self), self.zero())));
        }
        Ok(self
            .pure_complex(v)
            .map(|(re, im)| (re.expr(self), im.expr(self))))
    }

    /// `_unevaluated_Add(*args)`.
    pub fn unevaluated_add(&self, args: Vec<Expr>) -> Expr {
        let mut stack = args;
        let mut out = Vec::new();
        let mut co = Coeff::int(0);
        while let Some(a) = stack.pop() {
            match a.node() {
                Node::Add(xs) => stack.extend(xs.iter().cloned()),
                _ => match Coeff::of(&a).filter(Coeff::is_number_class) {
                    Some(c) => co = co.add(&c),
                    None => out.push(a),
                },
            }
        }
        if !co.is_zero() {
            out.push(co.expr(self));
        }
        self.raw_add(out)
    }

    /// `_unevaluated_Mul(*args)`.
    pub fn unevaluated_mul(&self, args: Vec<Expr>) -> Expr {
        let mut args = args;
        let (mut cargs, mut ncargs) = (vec![], vec![]);
        let mut co = Coeff::int(1);
        let mut i = 0;
        while i < args.len() {
            let a = args[i].clone();
            i += 1;
            if let Node::Mul(_) = a.node() {
                let (c, nc) = self.args_cnc_split(&a);
                args.extend(c);
                ncargs.extend(nc);
            } else if let Some(c) = Coeff::of(&a).filter(Coeff::is_number_class) {
                co = co.mul(&c);
            } else if crate::assume::commutes(&a) {
                cargs.push(a);
            } else {
                ncargs.push(a);
            }
        }
        // _mulsort uses Basic.compare, not evaluated Mul's coefficient-first
        // order. In particular zoo is not a Number and sorts after Symbols.
        cargs.sort_by(crate::order::compare);
        if !co.is_one() {
            cargs.insert(0, co.expr(self));
        }
        cargs.extend(ncargs);
        self.ordered_assoc(cargs, Node::Mul, 1)
    }

    /// `e.extract_multiplicatively(c)`.
    pub fn extract_multiplicatively(&self, e: &Expr, c: &Expr) -> Option<Expr> {
        if !super::logic::is_expr(e) {
            super::defer_error(crate::Error::Attribute(format!(
                "'{}' object has no attribute 'extract_multiplicatively'",
                crate::order::class_name(e)
            )));
            return None;
        }
        if matches!(e.node(), Node::Special(Special::NaN)) {
            return None;
        }
        if c.is_one() {
            return Some(e.clone());
        }
        if c == e {
            return Some(self.one());
        }
        let mut c = c.clone();
        if let Node::Add(_) = c.node() {
            let (cc, pc) = self.primitive(&c);
            if !cc.is_one() {
                c = self.raw_mul(vec![self.number(cc), pc]);
            }
        }
        if let Node::Mul(_) = c.node() {
            let args = sympy_args(&c);
            let (a, b) = if args.len() == 2 {
                (args[0].clone(), args[1].clone())
            } else {
                (args[0].clone(), self.raw_mul(args[1..].to_vec()))
            };
            let x = self.extract_multiplicatively(e, &a)?;
            return self.extract_multiplicatively(&x, &b);
        }
        // SymPy computes `self / c` up front. Ordinary expression quotients
        // are only needed below for numbers/atoms, but AccumBounds overloads
        // division and can reject a non-real quotient even when extraction
        // would eventually return None. Do not skip that validation.
        if crate::calculus::accumbounds::is_accum(e) || crate::calculus::accumbounds::is_accum(&c) {
            if let Err(error) = self.py_div(e, &c) {
                super::defer_error(error);
                return None;
            }
        }
        match e.node() {
            // A nonzero number over `I` is `-I` times it, not a number.
            Node::Number(n)
                if !n.is_zero() && matches!(c.node(), Node::Special(Special::ImaginaryUnit)) =>
            {
                None
            }
            Node::Number(n) => {
                let quotient = self.div_(e, &c);
                let qf = facts(&quotient);
                let ok_kind = match n {
                    Number::Integer(_) => matches!(quotient.as_number(), Some(Number::Integer(_))),
                    Number::Rational(_) => quotient.as_number().is_some_and(Number::is_exact),
                    Number::Float(_) => matches!(quotient.as_number(), Some(Number::Float(_))),
                };
                if !ok_kind || (n.is_positive() && qf.negative() == Some(true)) {
                    return None;
                }
                Some(quotient)
            }
            Node::Special(Special::Infinity) => {
                (facts(&c).positive() == Some(true)).then(|| e.clone())
            }
            Node::Special(Special::NegativeInfinity) => match facts(&c).negative() {
                Some(true) => Some(self.special(Special::Infinity)),
                _ if facts(&c).positive() == Some(true) => Some(e.clone()),
                _ => None,
            },
            Node::Special(Special::Pi | Special::E | Special::ImaginaryUnit) | Node::Symbol(_) => {
                let quotient = self.div_(e, &c);
                let qargs = sympy_args(&quotient);
                if matches!(quotient.node(), Node::Mul(_)) && qargs.len() == 2 {
                    let first_pos_int = matches!(qargs[0].as_number(), Some(Number::Integer(i)) if !i.is_negative() && !i.is_zero());
                    if first_pos_int && qargs[1] == *e {
                        return Some(quotient);
                    }
                    return None;
                }
                if matches!(quotient.as_number(), Some(Number::Integer(_))) && c.is_number() {
                    return Some(quotient);
                }
                None
            }
            Node::Add(_) => {
                let (cs, ps) = self.primitive(e);
                if c.is_number() && !c.as_number().unwrap().is_minus_one() {
                    if !cs.is_one() {
                        let csx = self.number(cs.clone());
                        let xc = if c.as_number().unwrap().is_negative() {
                            self.extract_multiplicatively(&csx, &self.neg_(&c))
                                .map(|x| self.neg_(&x))
                        } else {
                            self.extract_multiplicatively(&csx, &c)
                        };
                        if let Some(xc) = xc {
                            return Some(self.mul_(vec![xc, ps]));
                        }
                    }
                    return None;
                }
                if c == ps {
                    return Some(self.number(cs));
                }
                let mut newargs = Vec::new();
                for arg in sympy_args(&ps) {
                    newargs.push(self.extract_multiplicatively(&arg, &c)?);
                }
                if !cs.is_one() {
                    let cse = Coeff::Num(cs);
                    let args = newargs.iter().map(|t| self.coeff_times(&cse, t)).collect();
                    return Some(self.unevaluated_add(args));
                }
                Some(self.raw_add(newargs))
            }
            Node::Mul(_) => {
                let mut args = sympy_args(e);
                for i in 0..args.len() {
                    if let Some(n) = self.extract_multiplicatively(&args[i], &c) {
                        args[i] = n;
                        return Some(self.mul_(args));
                    }
                }
                None
            }
            Node::Pow(_) | Node::Func(crate::expr::Func::Exp, _) => {
                let (sb, se) = self.as_base_exp(e);
                let (cb, ce) = self.as_base_exp(&c);
                if cb == sb {
                    let new_exp = self.extract_additively(&se, &ce)?;
                    return Some(self.pow_(&sb, &new_exp));
                } else if c == sb {
                    let new_exp = self.extract_additively(&se, &self.one())?;
                    return Some(self.pow_(&sb, &new_exp));
                }
                None
            }
            _ => None,
        }
    }

    /// SymPy's errors from `e.extract_additively(c)` for a `nan` or `zoo`
    /// term, which [`Context::extract_additively`] answers with None: a
    /// nonzero Number minus `nan` is compared with 0 (TypeError), and
    /// `zoo` (not a Number) goes to `_corem`, whose `coeff` recursion
    /// never ends for a non-Number `e` (RecursionError).
    pub fn extract_additively_check(&self, e: &Expr, c: &Expr) -> crate::Result<()> {
        let special = |x: &Expr, s: Special| matches!(x.node(), Node::Special(t) if *t == s);
        if special(e, Special::NaN) || c.is_zero() || e == c || e.is_zero() {
            return Ok(());
        }
        let number = |x: &Expr| Coeff::of(x).is_some_and(|k| k.is_number_class());
        if special(c, Special::NaN) {
            let co = if number(e) {
                e.clone()
            } else {
                self.as_coeff_add(e).0.expr(self)
            };
            if !co.is_zero() {
                return Err(crate::Error::Type("Invalid NaN comparison".into()));
            }
        } else if special(c, Special::ComplexInfinity) && !number(e) {
            return Err(crate::Error::Recursion(
                "maximum recursion depth exceeded".into(),
            ));
        }
        Ok(())
    }

    /// `e.extract_additively(c)`.
    pub fn extract_additively(&self, e: &Expr, c: &Expr) -> Option<Expr> {
        if matches!(e.node(), Node::Special(Special::NaN)) {
            return None;
        }
        if c.is_zero() {
            return Some(e.clone());
        }
        if c == e {
            return Some(self.zero());
        }
        if e.is_zero() {
            return None;
        }
        // SymPy raises for these (see the `Expr.extract_additively` op):
        // `zoo` recurses without end, `nan` can't be compared.
        if matches!(
            c.node(),
            Node::Special(Special::ComplexInfinity | Special::NaN)
        ) {
            return None;
        }
        if let Some(co) = e.as_number() {
            let cn = c.as_number()?;
            let diff = co.add(&cn.neg())?;
            let ge0 = !diff.is_negative();
            let le0 = !diff.is_positive();
            let ok = (co.is_positive() && ge0 && diff.cmp_value(co).is_lt())
                || (co.is_negative() && le0 && diff.cmp_value(co).is_gt());
            return ok.then(|| self.number(diff));
        }
        if Coeff::of(e).is_some_and(|k| k.is_number_class()) {
            // `oo`, `-oo`, `zoo` are Numbers in SymPy: `oo - c` is never
            // strictly between 0 and `oo`.
            return None;
        }
        // `c.is_Number`, which includes `nan`, `oo` and `-oo` (a `nan` went
        // to the term-wise extraction and recursed without end).
        if Coeff::of(c).is_some_and(|k| k.is_number_class()) {
            let (co, t) = self.as_coeff_add(e);
            let xa = self.extract_additively(&co.expr(self), c)?;
            return Some(self.add_(vec![xa, t]));
        }
        if e.as_number().is_some() || c.as_number().is_some() {
            return None;
        }
        // A symbolic `c`: the term-wise extraction ported in fu.rs.
        self.extract_add(e, c)
    }
}

fn is_imaginary_unit(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::ImaginaryUnit))
}

fn is_atom(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_) | Node::Symbol(_) | Node::Special(_)
    )
}

/// `e.atoms(Add)`, including `e` itself, in no particular order.
fn adds(e: &Expr) -> Vec<Expr> {
    post_order(std::slice::from_ref(e))
        .into_iter()
        .filter(|n| matches!(n.node(), Node::Add(_)))
        .collect()
}

/// `sorted(e.atoms(Add), key=default_sort_key)` for a caller whose answer
/// doesn't depend on the order: [`adds`], with every sort key computed
/// first, as Python's sort does (even for a singleton), since a key can
/// raise from numerical evaluation. The sort itself is skipped.
fn keyed_adds(e: &Expr) -> Vec<Expr> {
    let mut keys = SortKeys;
    let adds = adds(e);
    for a in &adds {
        keys.key(a);
    }
    adds
}
