use super::*;

impl Context {
    // -- Mod --------------------------------------------------------------------

    /// `int(r)` for a number `r` (`Expr.__int__`), or `None` where SymPy
    /// raises `TypeError`.
    pub fn expr_int(&self, r: &Expr) -> Option<Integer> {
        if let Some(n) = r.as_number() {
            // Rational.__int__ and Float.__int__ truncate the exact value.
            return n.truncated().ok();
        }

        // Match Expr.__int__ before entering Expr.round: in particular,
        // non-real infinities are not valid real rounding components.
        if !is_number(r) {
            return None;
        }
        if !super::super::compare::is_comparable(r) {
            return (crate::ext::certified_sign::algebraic_zero(r) == Ok(Some(true)))
                .then(|| Integer::from(0));
        }
        let mut rounded = self.expr_int_round(r)?.exact_value()?;
        let mut i = rounded.trunc().to_integer();
        if num_traits::Zero::is_zero(&i) {
            return Some(Integer::from_big(i));
        }
        if rounded.is_integer() {
            // Master rechecks at 15 places before relational comparisons.
            // A two-place approximation alone can invent an integer tie.
            rounded = self.expr_int_round_at(r, 15)?.exact_value()?;
            i = rounded.trunc().to_integer();
        }
        if rounded.is_integer() {
            let ie = self.number(Number::Integer(Integer::from_big(i.clone())));
            let tr = self.boolean(true);
            // (self > i) is S.true; a TypeError for a non-real self
            let truncated = |i, order| {
                Some(Integer::from_big(crate::integer_conversion::truncated(
                    i, order,
                )))
            };
            if self.relational(Compound::StrictGreaterThan, r, &ie).ok()? == tr {
                return truncated(i, std::cmp::Ordering::Greater);
            }
            if self.relational(Compound::StrictLessThan, r, &ie).ok()? == tr {
                return truncated(i, std::cmp::Ordering::Less);
            }
            let d = self.sub_(r, &ie);
            let proved = crate::ext::certified_sign::algebraic_zero(&d);
            let zero = match proved {
                Ok(Some(zero)) => Some(zero),
                _ => facts(&self.expand_(&d)).zero(),
            };
            return match zero {
                Some(true) => Some(Integer::from_big(i)),
                _ => self.rounded_toward_zero(r, i > num_bigint::BigInt::from(0)),
            };
        }
        Some(Integer::from_big(i))
    }

    /// The floor of a positive number, or the ceiling of a negative one, if it
    /// can be found.
    pub fn rounded_toward_zero(&self, e: &Expr, positive: bool) -> Option<Integer> {
        let round = if positive { Func::Floor } else { Func::Ceiling };
        let e = match e.node() {
            Node::Func(f @ (Func::Floor | Func::Ceiling), a) => self.func_(*f, a.to_vec()),
            _ => e.clone(),
        };
        match self.func_(round, vec![e]).as_number()? {
            Number::Integer(n) => Some(n.clone()),
            _ => None,
        }
    }

    /// `number_eval(p, q)` of `Mod.eval`: `p % q` when both are numbers or
    /// `p` is known to be within two multiples of `q`.
    pub(crate) fn mod_number_eval(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        let (fp, fq) = (facts(p), facts(q));
        if fq.zero() == Some(true) {
            super::super::defer_error(Error::ZeroDivision("Modulo by zero".into()));
            return None;
        }
        if is_special(p, Special::NaN)
            || is_special(q, Special::NaN)
            || fp.finite() == Some(false)
            || fq.finite() == Some(false)
        {
            return Some(self.nan());
        }
        if p.is_zero() || p == q || *p == self.neg_(q) || (fp.integer() == Some(true) && q.is_one())
        {
            return Some(self.zero());
        }
        if let Some(b) = q.as_number() {
            if let Some(a) = p.as_number() {
                return super::super::compare::number_mod(self, a, b);
            }
            if *b == Number::int(2) {
                if fp.even() == Some(true) {
                    return Some(self.zero());
                }
                if fp.odd() == Some(true) {
                    return Some(self.one());
                }
            }
        }
        if let Some(rv) = self.pow_eval_mod(p, q) {
            return Some(rv);
        }
        if let Some(rv) =
            crate::ext::special_functions::get().and_then(|rules| rules.modulo(self, p, q))
        {
            return Some(rv);
        }
        // `MatrixBase._eval_Mod(q)`: the entries' residues.
        if let Some(Ok(value)) =
            crate::ext::operations::elementwise(self, p, &mut |entry| Ok(self.mod_(entry, q)))
        {
            return Some(value);
        }
        if super::super::func::eval_error_pending() {
            return None; // `_eval_Mod` raised
        }
        // By ratio: `p/q` raises for a matrix `q` (`MatrixExpr.__rtruediv__`).
        if let Some(result) = crate::ext::operations::of(q).and_then(|f| f.modulo(self, p, q)) {
            return match result {
                Ok(value) => Some(value),
                Err(error) => {
                    super::super::defer_error(error);
                    None
                }
            };
        }
        let r = self.div_(p, q);
        if facts(&r).integer() == Some(true) {
            return Some(self.zero());
        }
        if let Some(d) = self.expr_int(&r) {
            if d.is_zero()
                && !super::super::compare::is_comparable(&r)
                && crate::ext::certified_sign::algebraic_zero(&r) == Ok(Some(true))
            {
                return Some(self.zero());
            }
            let d = self.number(Number::Integer(d));
            let mut rv = self.sub_(p, &self.mul_(vec![d, q.clone()]));
            let rq = self.mul_(vec![rv.clone(), q.clone()]);
            match self.relational(Compound::StrictLessThan, &rq, &self.zero()) {
                Ok(t) if t == self.boolean(true) => rv = self.add_(vec![rv, q.clone()]),
                Ok(t) if t == self.boolean(false) => {}
                Ok(_) => {
                    // The sign stayed open, but the floor may be proved.
                    let floor = self.func_(Func::Floor, vec![r]);
                    floor.as_number()?;
                    return Some(self.sub_(p, &self.mul_(vec![floor, q.clone()])));
                }
                Err(e) => {
                    // SymPy raises the TypeError of a non-real comparison.
                    super::super::defer_error(e);
                    return None;
                }
            }
            return Some(rv);
        }
        // By difference: -2|q| < p < 2|q|.
        let positive = if fq.positive() == Some(true) {
            true
        } else if fq.negative() == Some(true) {
            false
        } else {
            return None;
        };
        let comp1 = |a: &Expr, b: &Expr| {
            if positive {
                self.is_le(a, b)
            } else {
                self.is_ge(a, b)
            }
        };
        let comp2 = |a: &Expr, b: &Expr| {
            if positive {
                self.is_lt(a, b)
            } else {
                self.is_gt(a, b)
            }
        };
        let mut ls = self.mul_(vec![self.int(-2), q.clone()]);
        let r = self.sub_(p, q);
        for _ in 0..4 {
            if comp1(&ls, p) != Some(true) {
                return None;
            }
            if comp2(&r, &ls) == Some(true) {
                return Some(self.sub_(p, &ls));
            }
            ls = self.add_(vec![ls, q.clone()]);
        }
        None
    }

    /// `Pow._eval_Mod(q)`: `b**e % q` by modular exponentiation.
    fn pow_eval_mod(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        let Node::Pow([base, exp]) = p.node() else {
            return None;
        };
        let fe = facts(exp);
        if !(fe.integer() == Some(true) && fe.positive() == Some(true)) {
            return None;
        }
        if facts(q).integer() == Some(true) && is_zero_number(&self.mod_(base, q)) {
            return Some(self.zero());
        }
        if let (Some(Number::Integer(b)), Some(Number::Integer(e)), Some(Number::Integer(m))) =
            (base.as_number(), exp.as_number(), q.as_number())
        {
            let (b, e, m) = (b.to_big(), e.to_big(), m.to_big());
            let mb = m.bits() as i64;
            let e_bits = e.bits() as u32;
            let big_e = mb <= 80
                && e >= num_bigint::BigInt::from(mb)
                && num_bigint::BigInt::from(e_bits).pow(4) >= m;
            if big_e && m <= num_bigint::BigInt::from(0) {
                // totient(m) raises for a negative modulus.
                super::super::defer_error(Error::InvalidArgument(
                    "n should be a positive integer".into(),
                ));
                return None;
            }
            let r = if big_e {
                let phi = bela_ntheory::totient(&m);
                py_pow_mod(&b, &(&phi + num_integer::Integer::mod_floor(&e, &phi)), &m)
            } else {
                py_pow_mod(&b, &e, &m)
            };
            return Some(self.number(Number::Integer(Integer::from_big(r))));
        }
        if matches!(base.node(), Node::Pow(_))
            && facts(base).integer() == Some(true)
            && is_number(base)
        {
            let b = self.mod_(base, q);
            return Some(self.mod_(&self.raw_pow(&b, exp), q));
        }
        if matches!(exp.node(), Node::Pow(_)) && fe.integer() == Some(true) && is_number(exp) {
            let Some(Number::Integer(m)) = q.as_number() else {
                return None;
            };
            let m = m.to_big();
            if m.bits() <= 80 && m > num_bigint::BigInt::from(0) {
                let phi = self.number(Number::Integer(Integer::from_big(bela_ntheory::totient(
                    &m,
                ))));
                let e = self.add_(vec![phi.clone(), self.mod_(exp, &phi)]);
                return Some(self.mod_(&self.raw_pow(base, &e), q));
            }
        }
        None
    }

    /// `Mod.eval(p, q)`.
    pub(crate) fn eval_mod(&self, p: &Expr, q: &Expr) -> Option<Expr> {
        if let Some(rv) = self.mod_number_eval(p, q) {
            return Some(rv);
        }
        if super::super::func::eval_error_pending() {
            return None;
        }
        if facts(q).zero() == Some(true) {
            // The ZeroDivisionError is pending; leave Mod(p, 0) as it is.
            return None;
        }
        if p.as_number().is_some() && q.as_number().is_some() {
            // The remainder needs a number too large to store.
            return None;
        }
        let mut p = p.clone();
        let mut q = q.clone();
        // Denest.
        let neg_p = self.neg_(&p);
        if let Node::Func(Func::Mod, a) = p.node() {
            let qinner = &a[1];
            if is_zero_number(&self.mod_(qinner, &q)) {
                return Some(self.mod_(&a[0], &q));
            }
            let t = self.mul_(vec![qinner.clone(), self.sub_(&q, qinner)]);
            if facts(&t).nonnegative() == Some(true) {
                // |qinner| < |q| and have same sign
                return Some(p);
            }
        } else if let Node::Func(Func::Mod, a) = neg_p.node() {
            let qinner = &a[1];
            if is_zero_number(&self.mod_(qinner, &q)) {
                return Some(self.mod_(&self.neg_(&a[0]), &q));
            }
            let t = self.mul_(vec![
                qinner.clone(),
                self.add_(vec![q.clone(), qinner.clone()]),
            ]);
            if facts(&t).nonpositive() == Some(true) {
                // |qinner| < |q| and have different sign
                return Some(p);
            }
        } else if let Node::Add(_) = p.node() {
            // Separate the Mod terms from the others.
            let (mod_l, non_mod_l): (Vec<Expr>, Vec<Expr>) = sympy_args(&p)
                .into_iter()
                .partition(|a| is_func(a, Func::Mod));
            if !mod_l.is_empty() && mod_l.iter().all(|m| m.args()[1] == q) {
                let a = self.add_(non_mod_l);
                let b = self.add_(mod_l.iter().map(|m| m.args()[0].clone()).collect());
                return Some(self.mod_(&self.add_(vec![a, b]), &q));
            }
        } else if let Node::Mul(_) = p.node() {
            let pargs = sympy_args(&p);
            let (mod_l, mut non_mod_l): (Vec<Expr>, Vec<Expr>) =
                pargs.iter().cloned().partition(|a| is_func(a, Func::Mod));
            let all_int = || pargs.iter().all(|t| facts(t).integer() == Some(true));
            if !mod_l.is_empty()
                && mod_l.iter().all(|m| m.args()[1] == q)
                && all_int()
                && facts(&q).integer() == Some(true)
            {
                // Find the distributive term.
                let non_mod_l: Vec<Expr> = non_mod_l.iter().map(|x| self.mod_(x, &q)).collect();
                let mut m = Vec::new();
                let mut non_mod = Vec::new();
                for j in non_mod_l {
                    if let Node::Func(Func::Mod, a) = j.node() {
                        m.push(a[0].clone());
                    } else {
                        non_mod.push(j);
                    }
                }
                let prod_mod = self.mul_(m);
                let prod_non_mod = self.mul_(non_mod);
                let prod_mod1 = self.mul_(mod_l.iter().map(|i| i.args()[0].clone()).collect());
                // Integer factors must remain under the outer modulus:
                // 3*Mod(x, 7) can exceed 7 (SymPy #29769).
                let net = self.mul_(vec![prod_mod1, prod_mod, prod_non_mod]);
                return Some(self.mod_(&net, &q));
            }
            if matches!(q.as_number(), Some(Number::Integer(_))) && !q.is_one() && all_int() {
                // Only reduce non-Mod factors. Reusing all of pargs here
                // duplicates the Mod factors when recombining below (#28744).
                non_mod_l = non_mod_l
                    .iter()
                    .map(|i| {
                        if matches!(i.as_number(), Some(Number::Integer(_))) {
                            self.mod_(i, &q)
                        } else {
                            i.clone()
                        }
                    })
                    .collect();
                if non_mod_l.iter().any(Expr::is_zero) {
                    return Some(self.zero());
                }
            }
            let mut all = non_mod_l;
            all.extend(mod_l);
            p = self.mul_(all);
        }

        // Extract the gcd; any further simplification is up to the user.
        // (`except PolynomialError`: other errors, such as converting a
        // Float too small for an exact rational, are raised.)
        let mut g = match crate::ext::polys::polys().gcd(self, &p, &q, &[]) {
            Ok(g) => g,
            Err(Error::Polynomial(_)) => self.one(),
            Err(e) => {
                super::super::defer_error(e);
                return None;
            }
        };
        if !equal_valued(&g, 1) {
            let pg = self.div_(&p, &g);
            let qg = self.div_(&q, &g);
            p = self.gcd_terms_full(&pg, false, false);
            q = self.gcd_terms_full(&qg, false, false);
        }
        let (pwas, qwas) = (p.clone(), q.clone());

        // Simplify terms: (x + y + 2) % x -> Mod(y + 2, x)
        if let Node::Add(_) = p.node() {
            let pargs = sympy_args(&p);
            let args: Vec<Expr> = pargs
                .iter()
                .map(|i| {
                    let a = self.mod_(i, &q);
                    if count_mod(&a) > count_mod(i) {
                        i.clone()
                    } else {
                        a
                    }
                })
                .collect();
            if args != pargs {
                p = self.add_(args);
            }
        } else {
            // Handle coefficients that aren't Rational, which factor_terms
            // doesn't: Mod(.6*x, .3*y) -> 0.3*Mod(2*x, y)
            let (cp, pp) = self.as_coeff_mul(&p);
            let (cq, qq) = self.as_coeff_mul(&q);
            p = pp;
            q = qq;
            let mut ok = false;
            if let (Coeff::Num(a), Coeff::Num(b)) = (&cp, &cq) {
                if !(a.is_exact() && b.is_exact()) {
                    if let Some(r) = super::super::compare::number_mod(self, a, b) {
                        if equal_valued(&r, 0) {
                            g = self.mul_(vec![g, cq.expr(self)]);
                            let ratio = self.div_(&cp.expr(self), &cq.expr(self));
                            let k = self.expr_int(&ratio)?;
                            p = self.mul_(vec![p, self.number(Number::Integer(k))]);
                            ok = true;
                        }
                    }
                }
            }
            if !ok {
                p = self.mul_(vec![cp.expr(self), p]);
                q = self.mul_(vec![cq.expr(self), q]);
            }
        }

        // Simple -1 extraction.
        if self.could_extract_minus_sign(&p) && self.could_extract_minus_sign(&q) {
            g = self.neg_(&g);
            p = self.neg_(&p);
            q = self.neg_(&q);
        }

        // Check again whether p and q can now be handled as numbers.
        if let Some(rv) = self.mod_number_eval(&p, &q) {
            return Some(self.mul_(vec![rv, g]));
        }

        // Put a 1.0 from G inside.
        let float_one =
            |e: &Expr| matches!(e.as_number(), Some(Number::Float(_))) && equal_valued(e, 1);
        if float_one(&g) {
            p = self.mul_(vec![p, g]);
            return Some(self.mod_raw(&p, &q));
        } else if let Node::Mul(_) = g.node() {
            let gargs = sympy_args(&g);
            if float_one(&gargs[0]) {
                p = self.mul_(vec![gargs[0].clone(), p]);
                g = self.raw_mul(gargs[1..].to_vec());
            }
        }
        let m = if (&p, &q) != (&pwas, &qwas) {
            self.mod_(&p, &q)
        } else {
            self.mod_raw(&p, &q)
        };
        Some(self.mul_(vec![g, m]))
    }
}
