use super::*;

impl Context {
    /// The rational-multiple-of-pi branch of `sin.eval`.
    pub(super) fn sin_pi_rational(&self, arg: &Expr, pc: &Number) -> Option<Expr> {
        let x = Self::rat_mod(pc, &Number::int(2));
        let one = Number::one();
        if x.cmp_value(&one).is_gt() {
            let r = Self::rat_mod(&x, &one);
            let v = self.func_(Func::Sin, vec![self.pi_times(&self.number(r))]);
            return Some(self.neg_(&v));
        }
        if x.mul(&Number::int(2)).unwrap().cmp_value(&one).is_gt() {
            let r = one.add(&x.neg()).unwrap();
            return Some(self.func_(Func::Sin, vec![self.pi_times(&self.number(r))]));
        }
        let narg = Self::rat_mod(&pc.add(&Self::rnum(3, 2)).unwrap(), &Number::int(2));
        let result = self.func_(Func::Cos, vec![self.pi_times(&self.number(narg))]);
        if !matches!(result.node(), Node::Func(Func::Cos, _)) {
            return Some(result);
        }
        let narg = self.pi_times(&self.number(pc.clone()));
        if narg != *arg {
            return Some(self.func_(Func::Sin, vec![narg]));
        }
        None
    }

    /// The rational-multiple-of-pi branch of `cos.eval`, memoized: for
    /// denominators like 120 the result is a large nested radical built
    /// from several smaller ones, and SymPy caches it (`@cacheit`), so
    /// rebuilding it on every call made `sin(n*pi/120)` 10x slower.
    pub(super) fn cos_pi_rational(&self, pc: &Number) -> Option<Expr> {
        let key = pc
            .as_fraction()
            .and_then(|(p, q)| Some((p.to_i64()?, q.to_i64()?)));
        let Some((p, q)) = key else {
            return self.cos_pi_rational_uncached(pc);
        };
        let ctx = crate::build::memo::ContextKey::of(self);
        if let Some(hit) = COS_PI.with(|m| m.borrow().get(&(ctx, p, q)).cloned()) {
            return hit;
        }
        let r = self.cos_pi_rational_uncached(pc);
        #[cfg(test)]
        let r = crate::build::memo::profile::test_rule("cos_pi", r, || {
            Some(self.symbol("native_cos_pi"))
        });
        COS_PI.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() >= COS_PI_LIMIT {
                m.clear();
            }
            m.insert((ctx, p, q), r.clone());
        });
        r
    }

    fn cos_pi_rational_uncached(&self, pc: &Number) -> Option<Expr> {
        let (pn, q) = pc.as_fraction().unwrap();
        let two_q = q.mul(&Integer::Small(2));
        let p = pn.div_mod_floor(&two_q).1;
        let cos = |r: Number| self.func_(Func::Cos, vec![self.pi_times(&self.number(r))]);
        if p > q {
            return Some(self.neg_(&cos(pc.add(&Number::int(-1)).unwrap())));
        }
        if p.mul(&Integer::Small(2)) > q {
            return Some(self.neg_(&cos(Number::one().add(&pc.neg()).unwrap())));
        }
        let table2: [(i64, (i64, i64)); 8] = [
            (12, (3, 4)),
            (20, (4, 5)),
            (30, (5, 6)),
            (15, (6, 10)),
            (24, (6, 8)),
            (40, (8, 10)),
            (60, (20, 30)),
            (120, (40, 60)),
        ];
        let pi = p.to_i64()?;
        let qi = q.to_i64()?;
        if let Some((_, (a, b))) = table2.iter().find(|(k, _)| *k == qi) {
            let ra = Self::rnum(pi, *a);
            let rb = Self::rnum(pi, *b);
            let half = Self::rnum(1, 2);
            let na = cos(ra.clone());
            let nb = cos(rb.clone());
            let ca = cos(half.add(&ra.neg()).unwrap());
            let cb = cos(half.add(&rb.neg()).unwrap());
            return Some(self.add_(vec![self.mul_(vec![na, nb]), self.mul_(vec![ca, cb])]));
        }
        if qi > 12 {
            return None;
        }
        if qi == 3 || qi == 5 {
            // chebyshevt(pi_coeff.p, cst).expand(), computed in Q(sqrt(5))
            let n = pn.to_i64()?.unsigned_abs();
            let (x0, x1) = if qi == 3 {
                (Self::rnum(1, 2), Number::zero())
            } else {
                (Self::rnum(1, 4), Self::rnum(1, 4))
            };
            // values as a + b*sqrt(5)
            let mul5 = |(a, b): (Number, Number), (c, d): (Number, Number)| {
                let ac = a.mul(&c).unwrap();
                let bd5 = b.mul(&d).unwrap().mul(&Number::int(5)).unwrap();
                let ad = a.mul(&d).unwrap();
                let bc = b.mul(&c).unwrap();
                (ac.add(&bd5).unwrap(), ad.add(&bc).unwrap())
            };
            let x = (x0, x1);
            let mut t_prev = (Number::one(), Number::zero());
            let mut t = x.clone();
            if n == 0 {
                t = t_prev.clone();
            }
            for _ in 1..n {
                let two_x = (
                    x.0.mul(&Number::int(2)).unwrap(),
                    x.1.mul(&Number::int(2)).unwrap(),
                );
                let prod = mul5(two_x, t.clone());
                let next = (
                    prod.0.add(&t_prev.0.neg()).unwrap(),
                    prod.1.add(&t_prev.1.neg()).unwrap(),
                );
                t_prev = t;
                t = next;
            }
            let s5 = self.pow_(&self.int(5), &self.half());
            let b = self.mul_(vec![self.number(t.1), s5]);
            return Some(self.add_(vec![self.number(t.0), b]));
        }
        if qi % 2 == 0 {
            let nval = cos(pc.mul(&Number::int(2)).unwrap());
            // x = (2*pi_coeff + 1)/2; sign = (-1)**(sign(x)*int(abs(x)))
            let x = pc
                .mul(&Number::int(2))
                .unwrap()
                .add(&Number::one())
                .unwrap()
                .mul(&Self::rnum(1, 2))
                .unwrap();
            let (xp, xq) = x.as_fraction().unwrap();
            let k = xp.abs().div_mod_floor(&xq).0;
            let sign = if k.is_even() { 1 } else { -1 };
            let inner = self.div_(&self.add_(vec![self.one(), nval]), &self.int(2));
            let root = self.pow_(&inner, &self.half());
            return Some(self.mul_(vec![self.int(sign), root]));
        }
        None
    }

    /// The rational-multiple-of-pi branch of `tan.eval`.
    pub(super) fn tan_pi_rational(&self, arg: &Expr, pc: &Number) -> Option<Expr> {
        let (pn, q) = pc.as_fraction().unwrap();
        let p = pn.div_mod_floor(&q).1;
        let (pi, qi) = (p.to_i64()?, q.to_i64()?);
        let cos = |r: Number| self.func_(Func::Cos, vec![self.pi_times(&self.number(r))]);
        let is_cos = |e: &Expr| matches!(e.node(), Node::Func(Func::Cos, _));
        if qi == 5 || qi == 10 {
            let sqrt = |e: Expr| self.pow_(&e, &self.half());
            let s5 = sqrt(self.int(5));
            let two_s5 = self.mul_(vec![self.int(2), s5.clone()]);
            let table10 = |n: i64| -> Expr {
                match n {
                    1 => sqrt(self.sub_(&self.one(), &self.div_(&two_s5, &self.int(5)))),
                    2 => sqrt(self.sub_(&self.int(5), &two_s5)),
                    3 => sqrt(self.add_(vec![self.one(), self.div_(&two_s5, &self.int(5))])),
                    _ => sqrt(self.add_(vec![self.int(5), two_s5.clone()])),
                }
            };
            let n = 10 * pi / qi;
            return Some(if n > 5 {
                self.neg_(&table10(10 - n))
            } else {
                table10(n)
            });
        }
        if qi % 2 == 0 {
            let narg = pc.mul(&Number::int(2)).unwrap();
            let c = cos(narg.clone());
            let s = cos(narg.add(&Self::rnum(-1, 2)).unwrap());
            if !is_cos(&c) && !is_cos(&s) {
                if s.is_zero() {
                    return Some(self.zoo());
                }
                let a = self.div_(&self.one(), &s);
                return Some(self.sub_(&a, &self.div_(&c, &s)));
            }
        }
        let table2: [(i64, (i64, i64)); 8] = [
            (12, (3, 4)),
            (20, (4, 5)),
            (30, (5, 6)),
            (15, (6, 10)),
            (24, (6, 8)),
            (40, (8, 10)),
            (60, (20, 30)),
            (120, (40, 60)),
        ];
        if let Some((_, (a, b))) = table2.iter().find(|(k, _)| *k == qi) {
            let tan = |r: Number| self.func_(Func::Tan, vec![self.pi_times(&self.number(r))]);
            let na = tan(Self::rnum(pi, *a));
            let nb = tan(Self::rnum(pi, *b));
            let num = self.sub_(&na, &nb);
            let den = self.add_(vec![self.one(), self.mul_(vec![na, nb])]);
            return Some(self.div_(&num, &den));
        }
        let half = Self::rnum(1, 2);
        let narg = Self::rat_mod(&pc.add(&half).unwrap(), &Number::one())
            .add(&half.neg())
            .unwrap();
        let c = cos(narg.clone());
        let s = cos(narg.add(&half.neg()).unwrap());
        if !is_cos(&c) && !is_cos(&s) {
            if c.is_zero() {
                return Some(self.zoo());
            }
            return Some(self.div_(&s, &c));
        }
        let narg = self.pi_times(&self.number(narg));
        if narg != *arg {
            return Some(self.func_(Func::Tan, vec![narg]));
        }
        None
    }
}
