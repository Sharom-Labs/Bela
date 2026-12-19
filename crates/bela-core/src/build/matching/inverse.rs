use super::*;

impl Context {
    /// `Add._combine_inverse(lhs, rhs)`: `lhs - rhs`, treating `oo` like a
    /// symbol so that `oo - oo` is 0.
    pub(crate) fn add_combine_inverse(&self, lhs: &Expr, rhs: &Expr) -> Expr {
        let infs = [
            self.special(Special::Infinity),
            self.special(Special::NegativeInfinity),
        ];
        let has_inf = |e: &Expr| infs.iter().any(|i| has_subexpr(e, i));
        let rv = if has_inf(lhs) || has_inf(rhs) {
            let oo = self.dummy(Some("oo"), &[], None).expect("a Dummy");
            let reps: ExprMap<Expr> = [
                (infs[0].clone(), oo.clone()),
                (infs[1].clone(), self.neg_(&oo)),
            ]
            .into_iter()
            .collect();
            let mut eq = self.sub_(
                &self.xreplace_one(lhs, &reps),
                &self.xreplace_one(rhs, &reps),
            );
            if has_subexpr(&eq, &oo) {
                eq = self
                    .replace_walk(&eq, true, &mut |x: &Expr| {
                        Ok(match x.node() {
                            Node::Pow([b, _]) if *b == oo => Some(b.clone()),
                            _ => None,
                        })
                    })
                    .expect("no callback errors");
            }
            let ireps: ExprMap<Expr> = [
                (oo.clone(), infs[0].clone()),
                (self.neg_(&oo), infs[1].clone()),
            ]
            .into_iter()
            .collect();
            self.xreplace_one(&eq, &ireps)
        } else {
            self.sub_(lhs, rhs)
        };
        let srv = self.signsimp(&rv, true);
        if is_number(&srv) { srv } else { rv }
    }

    /// `Mul._combine_inverse(lhs, rhs)`: `lhs/rhs`, treating the arguments
    /// like symbols, so that `oo/oo` is 1 and `I` is not `sqrt(-1)`.
    pub(crate) fn mul_combine_inverse(&self, lhs: &Expr, rhs: &Expr) -> Expr {
        if lhs == rhs {
            return self.one();
        }
        let check = |l: &Expr, r: &Expr| -> bool {
            let Some(Number::Float(lf)) = l.as_number() else {
                return false;
            };
            if !super::super::compare::is_comparable(r) {
                return false;
            }
            match self.evalf(r, 15, &crate::EvalfOptions::default()) {
                Ok(v) => match v.as_number() {
                    Some(Number::Float(rf)) => lf.mpf() == rf.mpf(),
                    Some(n) => n.is_zero() && lf.mpf().man == 0u8.into(),
                    None => false,
                },
                Err(_) => false,
            }
        };
        if check(lhs, rhs) || check(rhs, lhs) {
            return self.one();
        }
        let (mut lhs, mut rhs) = (lhs.clone(), rhs.clone());
        if [&lhs, &rhs]
            .iter()
            .any(|i| matches!(i.node(), Node::Pow(_) | Node::Mul(_)))
        {
            // gruntz and limit wants a literal I to not combine with a
            // power of -1
            let d = self.dummy(Some("I"), &[], None).expect("a Dummy");
            let i = self.imaginary_unit();
            let to_d: ExprMap<Expr> = [(i.clone(), d.clone())].into_iter().collect();
            let from_d: ExprMap<Expr> = [(d, i)].into_iter().collect();
            let mut a = self.as_powers_dict(&self.xreplace_one(&lhs, &to_d));
            let mut b = self.as_powers_dict(&self.xreplace_one(&rhs, &to_d));
            let blen = b.len();
            for (bi, be) in b.clone() {
                if let Some(k) = a.iter().position(|(ai, _)| *ai == bi) {
                    a[k].1 = self.sub_(&a[k].1, &be);
                    b.retain(|(x, _)| *x != bi);
                    if a[k].1.is_zero() {
                        a.remove(k);
                    }
                }
            }
            if b.len() != blen {
                let build = |v: &[(Expr, Expr)]| {
                    self.mul_(v.iter().map(|(k, e)| self.pow_(k, e)).collect())
                };
                lhs = self.xreplace_one(&build(&a), &from_d);
                rhs = self.xreplace_one(&build(&b), &from_d);
            }
        }
        let rv = self.div_(&lhs, &rhs);
        // `signsimp` only flips the signs of sums: it can't cancel a
        // symbolic quotient to a number unless some sum appears negated
        // too.
        if !rv.is_constant() && !self.has_negated_sums(&rv) {
            return rv;
        }
        let srv = self.signsimp(&rv, true);
        if is_number(&srv) { srv } else { rv }
    }

    /// Whether `e` has sums `A` and `-A` (compared only between sums of as
    /// many terms).
    fn has_negated_sums(&self, e: &Expr) -> bool {
        let sums: Vec<Expr> = post_order(std::slice::from_ref(e))
            .into_iter()
            .filter(|n| matches!(n.node(), Node::Add(_)))
            .collect();
        sums.iter().enumerate().any(|(i, a)| {
            let n = a.args().len();
            let mut neg = None;
            sums[i + 1..]
                .iter()
                .any(|b| b.args().len() == n && *neg.get_or_insert_with(|| self.neg_(a)) == *b)
        })
    }
}
