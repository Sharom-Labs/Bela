use super::*;

impl Context {
    pub(super) fn eval_sin(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            if c == Coeff::NaN {
                return Some(self.nan());
            }
            if c.is_zero() {
                return Some(self.zero());
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Sin, arg, true));
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let s = self.func_(Func::Sinh, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), s]));
        }
        if let Some(pc) = self.pi_coeff(arg) {
            let fp = facts(&pc);
            if fp.integer() == Some(true) {
                return Some(self.zero());
            }
            if self.twice_integer(&pc) && fp.even() == Some(false) {
                // (-1)**(pi_coeff - 1/2)
                let e = self.sub_(&pc, &self.half());
                return Some(self.pow_(&self.int(-1), &e));
            }
            if let Some((p, q)) = pc.as_number().and_then(Number::as_fraction) {
                return self.sin_pi_rational(arg, &Number::rational(p, q).unwrap());
            }
            return self.rebuild_pi_arg(Func::Sin, arg, &pc);
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_pi(arg) {
                let m = self.pi_times(&m);
                let a = self.mul_(vec![
                    self.func_(Func::Sin, vec![m.clone()]),
                    self.func_(Func::Cos, vec![x.clone()]),
                ]);
                let b = self.mul_(vec![
                    self.func_(Func::Cos, vec![m]),
                    self.func_(Func::Sin, vec![x]),
                ]);
                return Some(self.add_(vec![a, b]));
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        match arg.node() {
            Node::Func(Func::Asin, a) => Some(a[0].clone()),
            Node::Func(Func::Atan, a) => {
                let x = &a[0];
                Some(self.div_(x, &self.sqrt1p(x)))
            }
            Node::Func(Func::Atan2, a) => {
                let (y, x) = (&a[0], &a[1]);
                Some(self.div_(y, &self.hypot(x, y)))
            }
            Node::Func(Func::Acos, a) => Some(self.sqrt1m(&a[0])),
            Node::Func(Func::Acot, a) => {
                // 1/(sqrt(1 + 1/x**2)*x)
                let x = &a[0];
                let r = self.sqrt_1_plus_inv_sq(x);
                Some(self.div_(&self.one(), &self.mul_(vec![r, x.clone()])))
            }
            Node::Func(Func::Acsc, a) => Some(self.div_(&self.one(), &a[0])),
            Node::Func(Func::Asec, a) => Some(self.sqrt_1_minus_inv_sq(&a[0])),
            _ => None,
        }
    }

    pub(super) fn eval_cos(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            if c == Coeff::NaN {
                return Some(self.nan());
            }
            if c.is_zero() {
                return Some(self.one());
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Cos, arg, false));
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            return Some(self.func_(Func::Cosh, vec![i]));
        }
        if let Some(pc) = self.pi_coeff(arg) {
            let fp = facts(&pc);
            if fp.integer() == Some(true) {
                return Some(self.pow_(&self.int(-1), &pc));
            }
            if self.twice_integer(&pc) && fp.even() == Some(false) {
                return Some(self.zero());
            }
            if let Some((p, q)) = pc.as_number().and_then(Number::as_fraction) {
                return self.cos_pi_rational(&Number::rational(p, q).unwrap());
            }
            return self.rebuild_pi_arg(Func::Cos, arg, &pc);
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_pi(arg) {
                let m = self.pi_times(&m);
                let a = self.mul_(vec![
                    self.func_(Func::Cos, vec![m.clone()]),
                    self.func_(Func::Cos, vec![x.clone()]),
                ]);
                let b = self.mul_(vec![
                    self.func_(Func::Sin, vec![m]),
                    self.func_(Func::Sin, vec![x]),
                ]);
                return Some(self.sub_(&a, &b));
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.one());
        }
        match arg.node() {
            Node::Func(Func::Acos, a) => Some(a[0].clone()),
            Node::Func(Func::Atan, a) => Some(self.div_(&self.one(), &self.sqrt1p(&a[0]))),
            Node::Func(Func::Atan2, a) => {
                let (y, x) = (&a[0], &a[1]);
                Some(self.div_(x, &self.hypot(x, y)))
            }
            Node::Func(Func::Asin, a) => Some(self.sqrt1m(&a[0])),
            Node::Func(Func::Acot, a) => {
                Some(self.div_(&self.one(), &self.sqrt_1_plus_inv_sq(&a[0])))
            }
            Node::Func(Func::Acsc, a) => Some(self.sqrt_1_minus_inv_sq(&a[0])),
            Node::Func(Func::Asec, a) => Some(self.div_(&self.one(), &a[0])),
            _ => None,
        }
    }

    pub(super) fn eval_tan(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            if c == Coeff::NaN {
                return Some(self.nan());
            }
            if c.is_zero() {
                return Some(self.zero());
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Tan, arg, true));
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let t = self.func_(Func::Tanh, vec![i]);
            return Some(self.mul_(vec![self.imaginary_unit(), t]));
        }
        if let Some(pc) = self.pi_coeff(arg) {
            if facts(&pc).integer() == Some(true) {
                return Some(self.zero());
            }
            if let Some(r) = pc.as_number().filter(|n| n.is_exact()) {
                return self.tan_pi_rational(arg, r);
            }
            return self.rebuild_pi_arg(Func::Tan, arg, &pc);
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_pi(arg) {
                let tanm = self.func_(Func::Tan, vec![self.pi_times(&m)]);
                if is_special(&tanm, Special::ComplexInfinity) {
                    return Some(self.neg_(&self.func_(Func::Cot, vec![x])));
                }
                return Some(self.func_(Func::Tan, vec![x]));
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zero());
        }
        match arg.node() {
            Node::Func(Func::Atan, a) => Some(a[0].clone()),
            Node::Func(Func::Atan2, a) => Some(self.div_(&a[0], &a[1])),
            Node::Func(Func::Asin, a) => Some(self.div_(&a[0], &self.sqrt1m(&a[0]))),
            Node::Func(Func::Acos, a) => Some(self.div_(&self.sqrt1m(&a[0]), &a[0])),
            Node::Func(Func::Acot, a) => Some(self.div_(&self.one(), &a[0])),
            Node::Func(Func::Acsc, a) => {
                // 1/(sqrt(1 - 1/x**2)*x)
                let r = self.sqrt_1_minus_inv_sq(&a[0]);
                Some(self.div_(&self.one(), &self.mul_(vec![r, a[0].clone()])))
            }
            Node::Func(Func::Asec, a) => {
                Some(self.mul_(vec![self.sqrt_1_minus_inv_sq(&a[0]), a[0].clone()]))
            }
            _ => None,
        }
    }

    pub(super) fn eval_cot(&self, arg: &Expr) -> Option<Expr> {
        if let Some(c) = Coeff::of(arg).filter(Coeff::is_number_class) {
            if c == Coeff::NaN {
                return Some(self.nan());
            }
            if c.is_zero() {
                return Some(self.zoo());
            }
        }
        if is_special(arg, Special::ComplexInfinity) {
            return Some(self.nan());
        }
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(Func::Cot, arg, true));
        }
        if let Some(i) = self.imaginary_coefficient(arg) {
            let c = self.func_(Func::Coth, vec![i]);
            return Some(self.mul_(vec![self.neg_(&self.imaginary_unit()), c]));
        }
        let cos = |r: Number| self.func_(Func::Cos, vec![self.pi_times(&self.number(r))]);
        let is_cos = |e: &Expr| matches!(e.node(), Node::Func(Func::Cos, _));
        if let Some(pc) = self.pi_coeff(arg) {
            if facts(&pc).integer() == Some(true) {
                return Some(self.zoo());
            }
            let Some(r) = pc.as_number().filter(|n| n.is_exact()).cloned() else {
                return self.rebuild_pi_arg(Func::Cot, arg, &pc);
            };
            let (pn, q) = r.as_fraction().unwrap();
            let qi = q.to_i64()?;
            if qi == 5 || qi == 10 {
                let narg = self.sub_(&self.pi_frac(1, 2), arg);
                return Some(self.func_(Func::Tan, vec![narg]));
            }
            if qi > 2 && qi % 2 == 0 {
                let narg = r.mul(&Number::int(2)).unwrap();
                let c = cos(narg.clone());
                let s = cos(narg.add(&Self::rnum(-1, 2)).unwrap());
                if !is_cos(&c) && !is_cos(&s) {
                    let a = self.div_(&self.one(), &s);
                    return Some(self.add_(vec![a, self.div_(&c, &s)]));
                }
            }
            let p = pn.div_mod_floor(&q).1.to_i64()?;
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
                let cot = |r: Number| self.func_(Func::Cot, vec![self.pi_times(&self.number(r))]);
                let na = cot(Self::rnum(p, *a));
                let nb = cot(Self::rnum(p, *b));
                let num = self.add_(vec![self.one(), self.mul_(vec![na.clone(), nb.clone()])]);
                return Some(self.div_(&num, &self.sub_(&nb, &na)));
            }
            let half = Self::rnum(1, 2);
            let narg = Self::rat_mod(&r.add(&half).unwrap(), &Number::one())
                .add(&half.neg())
                .unwrap();
            let c = cos(narg.clone());
            let s = cos(narg.add(&half.neg()).unwrap());
            if !is_cos(&c) && !is_cos(&s) {
                if s.is_zero() {
                    return Some(self.zoo());
                }
                return Some(self.div_(&c, &s));
            }
            let narg = self.pi_times(&self.number(narg));
            if narg != *arg {
                return Some(self.func_(Func::Cot, vec![narg]));
            }
            return None;
        }
        if let Node::Add(_) = arg.node() {
            if let Some((x, m)) = self.peeloff_pi(arg) {
                let cotm = self.func_(Func::Cot, vec![self.pi_times(&m)]);
                if is_special(&cotm, Special::ComplexInfinity) {
                    return Some(self.func_(Func::Cot, vec![x]));
                }
                return Some(self.neg_(&self.func_(Func::Tan, vec![x])));
            }
        }
        if facts(arg).zero() == Some(true) {
            return Some(self.zoo());
        }
        match arg.node() {
            Node::Func(Func::Acot, a) => Some(a[0].clone()),
            Node::Func(Func::Atan, a) => Some(self.div_(&self.one(), &a[0])),
            Node::Func(Func::Atan2, a) => Some(self.div_(&a[1], &a[0])),
            Node::Func(Func::Asin, a) => Some(self.div_(&self.sqrt1m(&a[0]), &a[0])),
            Node::Func(Func::Acos, a) => Some(self.div_(&a[0], &self.sqrt1m(&a[0]))),
            Node::Func(Func::Acsc, a) => {
                Some(self.mul_(vec![self.sqrt_1_minus_inv_sq(&a[0]), a[0].clone()]))
            }
            Node::Func(Func::Asec, a) => {
                let r = self.sqrt_1_minus_inv_sq(&a[0]);
                Some(self.div_(&self.one(), &self.mul_(vec![r, a[0].clone()])))
            }
            _ => None,
        }
    }

    /// `ReciprocalTrigonometricFunction.eval` for `sec` and `csc`.
    pub(super) fn eval_recip_trig(&self, f: Func, arg: &Expr) -> Option<Expr> {
        let odd = f == Func::Csc;
        if self.could_extract_minus_sign(arg) {
            return Some(self.reflect(f, arg, odd));
        }
        if let Some(pc) = self.pi_coeff(arg) {
            if !self.twice_integer(&pc) {
                if let Some((pn, q)) = pc.as_number().and_then(Number::as_fraction) {
                    let two_q = q.mul(&Integer::Small(2));
                    let p = pn.div_mod_floor(&two_q).1;
                    let pi = self.pi();
                    if p > q {
                        let narg = self.mul_(vec![self.sub_(&pc, &self.one()), pi]);
                        return Some(self.neg_(&self.func_(f, vec![narg])));
                    }
                    if p.mul(&Integer::Small(2)) > q {
                        let narg = self.mul_(vec![self.sub_(&self.one(), &pc), pi]);
                        let r = self.func_(f, vec![narg]);
                        return Some(if odd { r } else { self.neg_(&r) });
                    }
                }
            }
        }
        let inverse = if odd { Func::Acsc } else { Func::Asec };
        if let Node::Func(g, a) = arg.node() {
            if *g == inverse {
                return Some(a[0].clone());
            }
        }
        let t = if odd {
            self.eval_sin(arg)
        } else {
            self.eval_cos(arg)
        }?;
        let nt = self.neg_(&t);
        let is_f = |e: &Expr, g: Func| matches!(e.node(), Node::Func(h, _) if *h == g);
        let inv = self.div_(&self.one(), &t);
        if is_f(&t, Func::Cos) || is_f(&nt, Func::Cos) {
            Some(self.rewrite_sec_csc(&inv, true))
        } else if is_f(&t, Func::Sin) || is_f(&nt, Func::Sin) {
            Some(self.rewrite_sec_csc(&inv, false))
        } else {
            Some(inv)
        }
    }

    /// `e.rewrite(sec)` (`to_sec`) or `e.rewrite(csc)`, for the
    /// trigonometric functions bela has.
    fn rewrite_sec_csc(&self, e: &Expr, to_sec: bool) -> Expr {
        let args: Vec<Expr> = e
            .args()
            .iter()
            .map(|a| self.rewrite_sec_csc(a, to_sec))
            .collect();
        if args.is_empty() {
            return e.clone();
        }
        let one = self.one();
        let half_pi = self.pi_frac(1, 2);
        if let Node::Func(f, _) = e.node() {
            let a = &args[0];
            let rw = |g: Func| self.rewrite_sec_csc(&self.func_(g, vec![a.clone()]), to_sec);
            return match (f, to_sec) {
                (Func::Sin, true) => {
                    let s = self.func_raw(Func::Sec, self.sub_(a, &half_pi));
                    self.div_(&one, &s)
                }
                (Func::Sin, false) => self.div_(&one, &self.func_(Func::Csc, vec![a.clone()])),
                (Func::Cos, true) => self.div_(&one, &self.func_(Func::Sec, vec![a.clone()])),
                (Func::Cos, false) => {
                    let s = self.func_(Func::Sec, vec![a.clone()]);
                    self.div_(&one, &self.rewrite_sec_csc(&s, false))
                }
                (Func::Tan, _) => self.div_(&rw(Func::Sin), &rw(Func::Cos)),
                (Func::Cot, _) => self.div_(&rw(Func::Cos), &rw(Func::Sin)),
                (Func::Sec, false) => self.func_raw(Func::Csc, self.sub_(&half_pi, a)),
                (Func::Csc, true) => self.func_raw(Func::Sec, self.sub_(&half_pi, a)),
                // The hyperbolic functions' rewrites (hyperbolic.py).
                (Func::Sinh, false) => {
                    let i = self.imaginary_unit();
                    let s = self.func_(Func::Csc, vec![self.mul_(vec![i.clone(), a.clone()])]);
                    self.div_(&self.neg_(&i), &s)
                }
                (Func::Cosh, true) => {
                    let ia = self.mul_(vec![self.imaginary_unit(), a.clone()]);
                    self.div_(&one, &self.func_raw(Func::Sec, ia))
                }
                (Func::Csch, false) => {
                    let i = self.imaginary_unit();
                    let ia = self.mul_(vec![i.clone(), a.clone()]);
                    self.mul_(vec![i, self.func_raw(Func::Csc, ia)])
                }
                (Func::Sech, true) => {
                    let ia = self.mul_(vec![self.imaginary_unit(), a.clone()]);
                    self.func_raw(Func::Sec, ia)
                }
                _ => self.func_(*f, args),
            };
        }
        self.rebuild(e.node(), args).unwrap_or_else(|_| e.clone())
    }
}
