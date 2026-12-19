use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuFactorizationContextInternal {
    /// `e.as_powers_dict()`.
    fn powers_dict(&self, e: &Expr) -> Fac;
    /// `Factors(e).factors`.
    fn fac_new(&self, e: &Expr) -> Fac;
    /// `Factors(dict)`.
    fn fac_dict(&self, d: Fac) -> Result<Fac>;
    /// `Factors.normal`.
    fn fac_normal(&self, a: &Fac, b: &Fac) -> Result<(Fac, Fac)>;
    /// `Factors.gcd`.
    fn fac_gcd(&self, a: &Fac, b: &Fac) -> Result<Fac>;
    /// `Factors.quo(S.NegativeOne)` for factors that hold `-1`.
    fn fac_quo_neg1(&self, a: &Fac) -> Result<Fac>;
    /// `Factors.as_expr`.
    fn fac_expr(&self, a: &Fac) -> Expr;
}

impl FuFactorizationContextInternal for crate::Context {
    fn powers_dict(&self, e: &Expr) -> Fac {
        let mut d = Fac::default();
        match e.node() {
            Node::Mul(_) => {
                for t in sympy_args(e) {
                    for (b, x) in self.powers_dict(&t).0 {
                        let v = match d.get(&b) {
                            Some(o) => self.fa(o, &x),
                            None => x,
                        };
                        d.set(b, v);
                    }
                }
            }
            Node::Special(Special::NegativeInfinity) => {
                d.set(self.fi(-1), self.one());
                d.set(self.special(Special::Infinity), self.one());
            }
            _ => {
                let (b, x) = self.as_base_exp(e);
                d.set(b, x);
            }
        }
        d
    }
    fn fac_new(&self, e: &Expr) -> Fac {
        let mut f = Fac::default();
        if e.is_one() {
            return f;
        }
        if e.is_zero() && is_integer_number(e) {
            f.set(self.zero(), self.one());
            return f;
        }
        if let Some(c) = Coeff::of(e).filter(Coeff::is_number_class) {
            let mut n = c;
            if n.is_negative() {
                f.set(self.fi(-1), self.one());
                n = n.neg();
            }
            if !n.is_one() {
                match &n {
                    Coeff::Num(Number::Rational(r)) => {
                        if !r.numer().is_one() {
                            f.set(self.number(Number::Integer(r.numer().clone())), self.one());
                        }
                        f.set(self.number(Number::Integer(r.denom().clone())), self.fi(-1));
                    }
                    _ => f.set(n.expr(self), self.one()),
                }
            }
            return f;
        }
        if is_atom(e) {
            f.set(e.clone(), self.one());
            return f;
        }
        // args_cnc(split_1=True)
        let mut c = self.make_mul_args(e);
        let nc = match c.iter().position(|a| !crate::assume::commutes(a)) {
            Some(i) => c.split_off(i),
            None => vec![],
        };
        if let Some(c0) = c.first().and_then(Coeff::of).filter(Coeff::is_number_class) {
            if c0.is_negative() && !c0.is_minus_one() {
                c[0] = c0.neg().expr(self);
                c.insert(0, self.fi(-1));
            }
        }
        let i_unit = self.imaginary_unit();
        let ni = c.iter().filter(|x| **x == i_unit).count();
        c.retain(|x| *x != i_unit);
        let mut d = if c.is_empty() {
            self.powers_dict(&self.one())
        } else {
            let mut d = Fac::default();
            for t in &c {
                for (b, x) in self.powers_dict(t).0 {
                    let v = match d.get(&b) {
                        Some(o) => self.fa(o, &x),
                        None => x,
                    };
                    d.set(b, v);
                }
            }
            d
        };
        for k in d.keys() {
            if let Some(Number::Rational(r)) = k.as_number() {
                let v = d.get(&k).unwrap().clone();
                let p = self.number(Number::Integer(r.numer().clone()));
                let q = self.number(Number::Integer(r.denom().clone()));
                let pv = match d.get(&p) {
                    Some(o) => self.fa(o, &v),
                    None => v.clone(),
                };
                d.set(p, pv);
                let qv = match d.get(&q) {
                    Some(o) => self.sub_(o, &v),
                    None => self.neg_(&v),
                };
                d.set(q, qv);
                d.pop(&k);
            }
        }
        if ni > 0 {
            let v = match d.get(&i_unit) {
                Some(o) => self.fa(o, &self.int(ni as i64)),
                None => self.int(ni as i64),
            };
            d.set(i_unit, v);
        }
        if !nc.is_empty() {
            // The noncommutative factors are one factor.
            let m = self.mul_unevaluated(nc).expect("same context");
            d.set(m, self.one());
        }
        d
    }
    fn fac_dict(&self, mut d: Fac) -> Result<Fac> {
        let i_unit = self.imaginary_unit();
        let handle: Vec<Expr> = d
            .keys()
            .into_iter()
            .filter(|k| *k == i_unit || *k == self.fi(-1) || k.is_one() && is_integer_number(k))
            .collect();
        if handle.is_empty() {
            return Ok(d);
        }
        let mut i1 = self.one();
        for k in handle {
            if !is_number_class(d.get(&k).unwrap()) {
                continue;
            }
            let v = d.pop(&k).unwrap();
            i1 = self.fm(&i1, &self.pow_(&k, &v));
        }
        if !i1.is_one() {
            for a in self.make_mul_args(&i1) {
                if a == self.fi(-1) {
                    d.set(a, self.one());
                } else if a == i_unit {
                    d.set(i_unit.clone(), self.one());
                } else if let Node::Pow([b, x]) = a.node() {
                    let v = match d.get(b) {
                        Some(o) => self.fa(o, x),
                        None => x.clone(),
                    };
                    d.set(b.clone(), v);
                } else if a.is_one() {
                    d.set(a, self.one());
                } else if a.as_number().is_some_and(Number::is_minus_one) {
                    d.set(self.neg_(&a), self.one());
                    d.set(self.fi(-1), self.one());
                } else {
                    return Err(unsupported("unexpected factor in i1"));
                }
            }
        }
        Ok(d)
    }
    fn fac_normal(&self, a: &Fac, b: &Fac) -> Result<(Fac, Fac)> {
        let mut sf = a.clone();
        let mut of = b.clone();
        for (factor, self_exp) in &a.0 {
            let Some(other_exp) = b.get(factor) else {
                continue;
            };
            let exp = self.sub_(self_exp, other_exp);
            if exp.is_zero() {
                sf.pop(factor);
                of.pop(factor);
            } else if is_number_class(&exp) {
                // `exp > 0`, which raises for nan and zoo.
                let gt = self.relational(crate::Compound::StrictGreaterThan, &exp, &self.zero())?;
                if gt == self.boolean(true) {
                    sf.set(factor.clone(), exp);
                    of.pop(factor);
                } else {
                    sf.pop(factor);
                    of.set(factor.clone(), self.neg_(&exp));
                }
            } else if let Some(r) = self.extract_add(self_exp, other_exp) {
                if !r.is_zero() {
                    sf.set(factor.clone(), r);
                    of.pop(factor);
                } else {
                    sf.pop(factor);
                    of.pop(factor);
                }
            } else {
                let mut other_exp = other_exp.clone();
                let (sc, sa) = self.as_coeff_add(self_exp);
                if !sc.is_zero() {
                    let (oc, oa) = self.as_coeff_add(&other_exp);
                    let diff = sc.add(&oc.neg());
                    if diff.is_positive() {
                        sf.set(factor.clone(), self.sub_(self_exp, &oc.expr(self)));
                        other_exp = oa;
                    } else if diff.is_negative() {
                        sf.set(factor.clone(), self.sub_(self_exp, &sc.expr(self)));
                        other_exp = self.sub_(&oa, &diff.expr(self));
                    } else {
                        sf.set(factor.clone(), sa);
                        other_exp = oa;
                    }
                }
                if !other_exp.is_zero() {
                    of.set(factor.clone(), other_exp);
                } else {
                    of.pop(factor);
                }
            }
        }
        Ok((self.fac_dict(sf)?, self.fac_dict(of)?))
    }
    fn fac_gcd(&self, a: &Fac, b: &Fac) -> Result<Fac> {
        let mut f = Fac::default();
        for (factor, exp) in &a.0 {
            if let Some(oe) = b.get(factor) {
                match facts(&self.sub_(exp, oe)).negative() {
                    Some(true) => f.set(factor.clone(), exp.clone()),
                    Some(false) => f.set(factor.clone(), oe.clone()),
                    None => {}
                }
            }
        }
        self.fac_dict(f)
    }
    fn fac_quo_neg1(&self, a: &Fac) -> Result<Fac> {
        let mut q = a.clone();
        let m1 = self.fi(-1);
        let d = self.sub_(q.get(&m1).unwrap(), &self.one());
        if is_number_class(&d) {
            let c = Coeff::of(&d).unwrap();
            if !c.is_positive() {
                q.pop(&m1);
            }
            if !c.is_negative() {
                if !c.is_zero() {
                    q.set(m1, d);
                }
                return self.fac_dict(q);
            }
            // a remainder: ignored by `quo`
            return self.fac_dict(q);
        }
        // A symbolic exponent: `div`'s extract_additively, else the
        // numeric coefficients (the remainder is ignored by `quo`).
        let e = q.get(&m1).unwrap().clone();
        let one = self.one();
        if let Some(r) = self.extract_add(&e, &one) {
            if r.is_zero() {
                q.pop(&m1);
            } else {
                q.set(m1, r);
            }
        } else {
            let (sc, sa) = self.as_coeff_add(&e);
            if !sc.is_zero() {
                let diff = sc.add(&Coeff::of(&one).unwrap().neg());
                if diff.is_positive() {
                    q.set(m1, self.sub_(&e, &one));
                } else if diff.is_negative() {
                    q.set(m1, self.sub_(&e, &sc.expr(self)));
                } else {
                    q.set(m1, sa);
                }
            }
        }
        self.fac_dict(q)
    }
    fn fac_expr(&self, a: &Fac) -> Expr {
        let mut args = Vec::with_capacity(a.0.len());
        for (factor, exp) in &a.0 {
            if !exp.is_one() || !is_integer_number(exp) {
                if is_integer_number(exp) {
                    let (b, e) = self.as_base_exp(factor);
                    let e = self.keep_coeff(exp, &e);
                    args.push(self.pow_(&b, &e));
                } else {
                    args.push(self.pow_(factor, exp));
                }
            } else {
                args.push(factor.clone());
            }
        }
        self.mul_(args)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_2.rs"));
