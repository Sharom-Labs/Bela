use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolySurdsContext {
    /// `_separate_sq(p)`.
    fn mp_separate_sq(&self, p: &Expr) -> Result<Expr>;
}

impl MinpolySurdsContext for crate::Context {
    fn mp_separate_sq(&self, p: &Expr) -> Result<Expr> {
        let mut a: Vec<(Expr, Expr)> = vec![];
        for y in sympy_args(p) {
            if !matches!(y.node(), Node::Mul(_)) {
                if is_sqrt(&y) {
                    a.push((self.one(), self.mp_powi(&y, 2)));
                } else if is_atom(&y)
                    || matches!(y.node(), Node::Pow([_, e]) if ask(e, Fact::Integer) == Some(true))
                {
                    a.push((y.clone(), self.one()));
                } else {
                    return Err(not_impl("_separate_sq".into()));
                }
            } else {
                let (t, f): (Vec<Expr>, Vec<Expr>) = sympy_args(&y).into_iter().partition(is_sqrt);
                a.push((self.mul_(f), self.mp_powi(&self.mul_(t), 2)));
            }
        }
        // a.sort(key=lambda z: z[1]), a stable sort by value
        let mut keyed = vec![];
        for (y, z) in a {
            let Some(n) = z.as_number().cloned() else {
                return Err(Error::Type(
                    "cannot determine truth value of Relational".into(),
                ));
            };
            keyed.push((n, y, z));
        }
        keyed.sort_by(|a, b| a.0.cmp_value(&b.0));
        let a: Vec<(Expr, Expr)> = keyed.into_iter().map(|(_, y, z)| (y, z)).collect();
        if a.last().is_none_or(|l| l.1.is_one()) {
            return Ok(p.clone());
        }
        let surds: Vec<&Expr> = a.iter().map(|(_, z)| z).collect();
        let i = surds
            .iter()
            .position(|s| !s.is_one())
            .unwrap_or(surds.len());
        let mut ints = vec![];
        for s in &surds[i..] {
            match s.as_number() {
                Some(Number::Integer(n)) => ints.push(n.clone()),
                _ => return Err(not_impl("_separate_sq: a non-integer surd".into())),
            }
        }
        let (_, b1, _) = Self::split_gcd(&ints);
        let mut a1 = vec![];
        let mut a2 = vec![];
        for (y, z) in &a {
            let t = self.mp_m2(y, &self.pow_(z, &self.half()));
            let in_b1 = matches!(z.as_number(), Some(Number::Integer(n)) if b1.contains(n));
            if in_b1 { a1.push(t) } else { a2.push(t) }
        }
        let p1 = self.add_(a1);
        let p2 = self.add_(a2);
        let s1 = self.mp_mexpand(&self.mp_powi(&p1, 2), false);
        let s2 = self.mp_mexpand(&self.mp_powi(&p2, 2), false);
        Ok(self.sub_(&s1, &s2))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MinpolySurdsContextInternal {
    /// `_is_sum_surds(p)`.
    fn mp_is_sum_surds(&self, p: &Expr) -> bool;
    /// `_minimal_polynomial_sq(p, n, x)`.
    fn mp_minimal_polynomial_sq(&self, p: &Expr, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

impl MinpolySurdsContextInternal for crate::Context {
    fn mp_is_sum_surds(&self, p: &Expr) -> bool {
        self.make_add_args(p).iter().all(|t| {
            self.make_mul_args(t).iter().all(|f| {
                if is_rational(f) {
                    return true;
                }
                let Node::Pow([b, x]) = f.node() else {
                    return false;
                };
                is_rational(b)
                    && fraction(x)
                        .is_some_and(|(p, q): (BigInt, BigInt)| (p * 2u32).is_multiple_of(&q))
                    && ask(f, Fact::ExtendedReal) == Some(true)
            })
        })
    }
    fn mp_minimal_polynomial_sq(&self, p: &Expr, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let n_pos =
            matches!(n.as_number(), Some(Number::Integer(i)) if !i.is_negative() && !i.is_zero());
        if !n_pos || !self.mp_is_sum_surds(p) {
            return Ok(None);
        }
        let nn = n.as_number().unwrap().as_integer().unwrap().clone();
        let pn = self.pow_(p, &self.rat(Integer::ONE, nn.clone()));
        let mut p = self.sub_(p, x);
        loop {
            let p1 = self.mp_separate_sq(&p)?;
            if p1 == p {
                p = self.mp_subs(&p1, x, &self.pow_(x, n))?;
                break;
            }
            p = p1;
        }
        if nn.is_one() {
            let deg = self.mp_degree_any(&p, x)?;
            let lc = self.expr_coeff(&p, &self.pow_(x, &self.int(deg)));
            if lc.as_number().is_some_and(Number::is_negative) {
                p = self.neg_(&p);
            }
            return Ok(Some(self.mp_primitive(&p).1));
        }
        let factors = self.mp_factor_list(&p)?;
        Ok(Some(self.mp_choose_factor(
            &factors,
            x,
            &pn,
            &MinpolyDomain::default(),
        )?))
    }
}
