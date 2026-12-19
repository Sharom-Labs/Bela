use super::*;

impl Context {
    /// `pi * r`.
    pub(super) fn pi_times(&self, r: &Expr) -> Expr {
        self.mul_(vec![r.clone(), self.pi()])
    }

    /// `_imaginary_unit_as_coefficient(arg)`: `c` when `arg` is `I*c`.
    pub(super) fn imaginary_coefficient(&self, arg: &Expr) -> Option<Expr> {
        if matches!(arg.node(), Node::Number(Number::Float(_))) {
            return None;
        }
        self.as_coefficient(arg, Special::ImaginaryUnit)
    }

    /// `e.as_coefficient(s)` for a constant `s`: `e / s` when that is
    /// nonzero and has no `s`.
    pub(crate) fn as_coefficient(&self, e: &Expr, s: Special) -> Option<Expr> {
        // This is an Expr protocol, not a Basic protocol. In particular,
        // explicit N-dimensional arrays must not silently pass through
        // elementary-function evaluation as if they were scalars.
        if !super::super::logic::is_expr(e) {
            super::super::defer_error(crate::Error::Attribute(format!(
                "'{}' object has no attribute 'as_coefficient'",
                crate::order::class_name(e)
            )));
            return None;
        }
        // Exact numeric multiples of pi and I need no symbolic division,
        // assumption queries, or traversal to prove the coefficient free
        // of the constant. Floats and all general expressions stay below.
        if matches!(s, Special::Pi | Special::ImaginaryUnit) {
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => return None,
                Node::Special(c @ (Special::Pi | Special::ImaginaryUnit)) => {
                    return (*c == s).then(|| self.one());
                }
                Node::Mul(args) => {
                    if let [a, b] = args.as_ref() {
                        let pair = match (a.node(), b.node()) {
                            (Node::Special(c), Node::Number(n)) => Some((c, n, b)),
                            (Node::Number(n), Node::Special(c)) => Some((c, n, a)),
                            _ => None,
                        };
                        if let Some((constant, number, coefficient)) = pair
                            && matches!(constant, Special::Pi | Special::ImaginaryUnit)
                            && matches!(number, Number::Integer(_) | Number::Rational(_))
                        {
                            // A real rational multiple of pi has no I
                            // coefficient, and a rational multiple of I
                            // has no pi coefficient.
                            return (*constant == s && !number.is_zero())
                                .then(|| coefficient.clone());
                        }
                    }
                }
                _ => {}
            }
        }
        let c = self.special(s);
        let r = self.extract_multiplicatively(e, &c)?;
        let has = crate::traverse::post_order(std::slice::from_ref(&r)).contains(&c);
        // A held zero like `0 + 0` is no coefficient either: sinh would
        // become I*sin of it, and sin I*sinh of it again, forever.
        (!r.is_zero() && !has && facts(&r).zero() != Some(true)).then_some(r)
    }

    /// `_pi_coeff(arg)`, for the cases without symbolic coefficients.
    pub(super) fn pi_coeff(&self, arg: &Expr) -> Option<Expr> {
        if is_special(arg, Special::Pi) {
            return Some(self.one());
        }
        if arg.is_zero() {
            return Some(self.zero());
        }
        if let Node::Mul(_) = arg.node() {
            // _pi_coeff uses Expr.coeff, not extract_multiplicatively:
            // reconstructing the residual product distributes a numeric
            // coefficient over an Add when it becomes a two-factor Mul.
            let mut cx = self.expr_coeff(arg, &self.pi());
            if cx.is_zero() {
                return None;
            }
            if let Some((p, q)) = cx.as_number().and_then(Number::as_fraction) {
                // The residual factor is exactly 1, whose parity is known.
                // Reduce the exact coefficient directly, without building
                // that factor or querying its assumptions twice.
                let two_q = q.mul(&Integer::Small(2));
                return Some(self.rat(p.div_mod_floor(&two_q).1, q));
            }
            let (mut c, x) = self.as_coeff_mul(&cx);
            if let Coeff::Num(n @ Number::Float(fl)) = &c {
                // Recast exact binary fractions to Rationals.
                let absc = if fl.is_negative() { n.neg() } else { n.clone() };
                let f = super::super::compare::number_mod(self, &absc, &Number::one())?;
                let exact = if !f.is_zero() {
                    // p = -int(round(log(f, 2).evalf()))
                    let lg = self.div_(
                        &self.func_(Func::Log, vec![f]),
                        &self.func_(Func::Log, vec![self.int(2)]),
                    );
                    let v = self
                        .evalf(&lg, 15, &super::super::evalf::EvalfOptions::default())
                        .ok()?;
                    let p = round_half_even(v.as_number()?)?.neg();
                    let m = Integer::Small(2).pow(p.to_u32()?);
                    let cm = n.mul(&Number::Integer(m.clone()))?;
                    let i = trunc(&cm)?;
                    (cm.cmp_value(&Number::Integer(i.clone())) == std::cmp::Ordering::Equal)
                        .then(|| Number::rational(i, m).expect("nonzero"))
                } else {
                    trunc(n).map(Number::Integer)
                };
                if let Some(r) = exact {
                    c = Coeff::Num(r.clone());
                    cx = self.mul_(vec![self.number(r), x.clone()]);
                }
            }
            if facts(&x).integer() == Some(true) {
                if let Coeff::Num(n @ Number::Float(_)) = &c {
                    // c % 2 with a Float c: Float.__mod__
                    let c2 = super::super::compare::number_mod(self, n, &Number::int(2))?;
                    if c2.is_zero() {
                        return Some(if facts(&x).even().is_some() {
                            self.zero()
                        } else {
                            self.int(2)
                        });
                    }
                    return Some(self.mul_(vec![c2, x]));
                }
            }
            if facts(&x).integer() == Some(true) {
                if let Some((p, q)) = c.as_fraction() {
                    let two_q = q.mul(&Integer::Small(2));
                    let c2 = self.rat(p.div_mod_floor(&two_q).1, q);
                    if c2.is_one() {
                        return Some(x);
                    }
                    if c2.is_zero() {
                        return Some(if facts(&x).even().is_some() {
                            self.zero()
                        } else {
                            self.int(2)
                        });
                    }
                    return Some(self.mul_(vec![c2, x]));
                }
            }
            return Some(cx);
        }
        None
    }

    /// `_pi_coeff(arg)`, for the assumption handlers.
    pub fn pi_coeff_pub(&self, arg: &Expr) -> Option<Expr> {
        self.pi_coeff(arg)
    }

    /// `_peeloff_pi`'s `K = a.coeff(pi)` (None for `0`): not
    /// `as_coefficient`, which would find `1` in `pi**1.0`.
    fn coeff_of_pi(&self, a: &Expr) -> Option<Expr> {
        let k = self.expr_coeff(a, &self.special(Special::Pi));
        (!k.is_zero()).then_some(k)
    }

    /// `_peeloff_pi(arg)` as SymPy returns it: `(arg, 0)` when there is no
    /// multiple of `pi/2` to split off.
    pub(crate) fn peeloff_pi_pub(&self, arg: &Expr) -> (Expr, Expr) {
        if let Node::Add(_) = arg.node() {
            if let Some(r) = self.peeloff_pi(arg) {
                return r;
            }
        }
        // _peeloff_pi on a non-sum: Add.make_args(arg) is [arg].
        let k = self.coeff_of_pi(arg);
        if let Some(k) = &k {
            if k.as_number().is_none() && facts(k).rational() == Some(true) {
                return self
                    .peeloff_pi_symbolic(std::slice::from_ref(arg))
                    .unwrap_or_else(|| (arg.clone(), self.zero()));
            }
        }
        match k.and_then(|k| k.as_number().cloned()) {
            Some(k) if k.is_exact() => {
                let (p, q) = k.as_fraction().unwrap();
                let (m, _) = p.mul(&Integer::Small(2)).div_mod_floor(&q);
                let m2 = Number::rational(m, Integer::Small(2)).unwrap();
                let m1 = k.add(&m2.neg()).unwrap();
                (self.pi_times(&self.number(m1)), self.number(m2))
            }
            _ => (arg.clone(), self.zero()),
        }
    }

    /// `_peeloff_pi(arg)`: split off a multiple of `pi/2`.
    pub(super) fn peeloff_pi(&self, arg: &Expr) -> Option<(Expr, Expr)> {
        let mut pi_coeff = Number::zero();
        let mut rest = Vec::new();
        let mut symbolic = false;
        for a in sympy_args(arg) {
            match self.coeff_of_pi(&a) {
                Some(k) => match k.as_number() {
                    Some(k) if k.is_exact() => pi_coeff = pi_coeff.add(k).unwrap(),
                    Some(_) => rest.push(a),
                    None => {
                        symbolic |= facts(&k).rational() == Some(true);
                        rest.push(a);
                    }
                },
                None => rest.push(a),
            }
        }
        if symbolic {
            return self.peeloff_pi_symbolic(&sympy_args(arg));
        }
        if pi_coeff.is_zero() {
            return None;
        }
        // m1 = pi_coeff % 1/2, m2 = pi_coeff - m1
        let (p, q) = pi_coeff.as_fraction().unwrap();
        let two_p = p.mul(&Integer::Small(2));
        let (k, _) = two_p.div_mod_floor(&q);
        let m2 = Number::rational(k, Integer::Small(2)).unwrap();
        if m2.is_zero() {
            // SymPy returns m2 = 0, which callers treat as nothing peeled off.
            return None;
        }
        let m1 = pi_coeff.add(&m2.neg()).unwrap();
        rest.push(self.pi_times(&self.number(m1)));
        Some((self.add_(rest), self.number(m2)))
    }

    /// `_peeloff_pi(arg)` when a coefficient of `pi` is a rational
    /// expression, like the `k` of `pi*k` for an integer `k`; `terms` are
    /// `Add.make_args(arg)`.
    fn peeloff_pi_symbolic(&self, terms: &[Expr]) -> Option<(Expr, Expr)> {
        let mut pi_coeff = self.zero();
        let mut rest = Vec::new();
        for a in terms {
            match self.coeff_of_pi(a) {
                Some(k) if !k.is_zero() && facts(&k).rational() == Some(true) => {
                    pi_coeff = self.add_(vec![pi_coeff, k]);
                }
                _ => rest.push(a.clone()),
            }
        }
        if pi_coeff.is_zero() {
            return None;
        }
        let m1 = self.func_(Func::Mod, vec![pi_coeff.clone(), self.half()]);
        let m2 = self.sub_(&pi_coeff, &m1);
        let two_m2 = self.mul_(vec![self.int(2), m2.clone()]);
        if facts(&m2).integer() == Some(true)
            || (facts(&two_m2).integer() == Some(true) && facts(&m2).even() == Some(false))
        {
            if m2.is_zero() {
                return None;
            }
            rest.push(self.mul_(vec![m1, self.special(Special::Pi)]));
            return Some((self.add_(rest), m2));
        }
        None
    }

    /// `r % m` for rationals, with Python's sign convention.
    pub(in super::super) fn rat_mod(r: &Number, m: &Number) -> Number {
        let (p, q) = r.as_fraction().unwrap();
        let (mp, mq) = m.as_fraction().unwrap();
        // r - m*floor(r/m)
        let k = p.mul(&mq).div_mod_floor(&q.mul(&mp)).0;
        r.add(&m.mul(&Number::Integer(k)).unwrap().neg()).unwrap()
    }

    pub(super) fn rnum(p: i64, q: i64) -> Number {
        Number::rational(Integer::Small(p), Integer::Small(q)).unwrap()
    }
}
