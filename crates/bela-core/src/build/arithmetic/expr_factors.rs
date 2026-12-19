//! General expression products (`sympy.core.exprtools.Factors`).
//! Kept below polynomial tools and the simplification subsystems.

use crate::error::{Error, Result};
use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;

/// SymPy's `Factors`: a product as `base -> exponent`, in insertion order.
#[derive(Clone, Debug, Default)]
pub struct GFactors(pub Vec<(Expr, Expr)>);

impl GFactors {
    pub fn get(&self, b: &Expr) -> Option<&Expr> {
        self.0.iter().find(|(k, _)| k == b).map(|(_, e)| e)
    }

    pub(crate) fn set(&mut self, b: Expr, e: Expr) {
        match self.0.iter_mut().find(|(k, _)| *k == b) {
            Some(slot) => slot.1 = e,
            None => self.0.push((b, e)),
        }
    }

    pub(crate) fn remove(&mut self, b: &Expr) {
        self.0.retain(|(k, _)| k != b);
    }

    pub fn is_one(&self) -> bool {
        self.0.is_empty()
    }
}

pub fn is_number_node(e: &Expr) -> bool {
    e.as_number().is_some()
        || matches!(
            e.node(),
            Node::Special(
                Special::Infinity
                    | Special::NegativeInfinity
                    | Special::NaN
                    | Special::ComplexInfinity
            )
        )
}

impl Context {
    /// `Factors(expr)`.
    pub fn gfactors(&self, e: &Expr) -> GFactors {
        let mut f = GFactors::default();
        if e.is_one() {
            return f;
        }
        if e.is_zero() {
            f.set(self.zero(), self.one());
            return f;
        }
        if let Some(n) = e.as_number() {
            let mut n = n.clone();
            if n.is_negative() {
                f.set(self.int(-1), self.one());
                n = n.neg();
            }
            if !n.is_one() {
                match &n {
                    Number::Rational(r) => {
                        if !r.numer().is_one() {
                            f.set(self.number(Number::Integer(r.numer().clone())), self.one());
                        }
                        f.set(
                            self.number(Number::Integer(r.denom().clone())),
                            self.int(-1),
                        );
                    }
                    _ => f.set(self.number(n), self.one()),
                }
            }
            return f;
        }
        if e.args().is_empty() {
            f.set(e.clone(), self.one());
            return f;
        }
        // An expression: `Mul._from_args(c).as_powers_dict()`, with the
        // `I`s counted apart.
        let mut c = self.make_mul_args(e);
        let i = c
            .iter()
            .filter(|a| matches!(a.node(), Node::Special(Special::ImaginaryUnit)))
            .count();
        c.retain(|a| !matches!(a.node(), Node::Special(Special::ImaginaryUnit)));
        // `args_cnc()` splits a negative leading number into -1 and its
        // absolute value.
        if let Some(pos) = c.iter().position(|a| a.as_number().is_some()) {
            let n = c[pos].as_number().unwrap();
            if n.is_negative() && !n.is_minus_one() {
                let a = self.number(n.neg());
                c[pos] = self.int(-1);
                c.insert(pos + 1, a);
            }
        }
        let terms = if c.len() == 1 && !matches!(c[0].node(), Node::Mul(_)) {
            vec![c[0].clone()]
        } else if c.is_empty() {
            vec![self.one()]
        } else {
            c
        };
        for t in &terms {
            let (b, x) = self.as_base_exp(t);
            let cur = f.get(&b).cloned().unwrap_or_else(|| self.zero());
            f.set(b, self.add_(vec![cur, x]));
        }
        let keys: Vec<Expr> = f.0.iter().map(|(k, _)| k.clone()).collect();
        for k in keys {
            if let Some(Number::Rational(r)) = k.as_number() {
                let ex = f.get(&k).unwrap().clone();
                let p = self.number(Number::Integer(r.numer().clone()));
                let q = self.number(Number::Integer(r.denom().clone()));
                let fp = f.get(&p).cloned().unwrap_or_else(|| self.zero());
                f.set(p, self.add_(vec![fp, ex.clone()]));
                let fq = f.get(&q).cloned().unwrap_or_else(|| self.zero());
                f.set(q, self.sub_(&fq, &ex));
                f.remove(&k);
            }
        }
        if i > 0 {
            let iu = self.special(Special::ImaginaryUnit);
            let cur = f.get(&iu).cloned().unwrap_or_else(|| self.zero());
            f.set(iu, self.add_(vec![cur, self.int(i as i64)]));
        }
        f
    }

    /// `Factors(dict)`: canonical powers of `-1`, `1` and `I`.
    fn gfactors_tidy(&self, mut f: GFactors) -> Result<GFactors> {
        let handle: Vec<Expr> =
            f.0.iter()
                .map(|(k, _)| k.clone())
                .filter(|k| {
                    matches!(k.node(), Node::Special(Special::ImaginaryUnit))
                        || k.as_number()
                            .is_some_and(|n| n.is_one() || n.is_minus_one())
                })
                .collect();
        if handle.is_empty() {
            return Ok(f);
        }
        let mut i1 = self.one();
        for k in handle {
            let ex = f.get(&k).unwrap().clone();
            if !is_number_node(&ex) {
                continue;
            }
            f.remove(&k);
            i1 = self.mul_(vec![i1, self.pow_(&k, &ex)]);
        }
        if i1.is_one() {
            return Ok(f);
        }
        let parts = match i1.node() {
            Node::Mul(_) => sympy_args(&i1),
            _ => vec![i1.clone()],
        };
        for a in parts {
            let exact_m1 = a
                .as_number()
                .is_some_and(|n| n.is_minus_one() && n.is_exact());
            if exact_m1 || matches!(a.node(), Node::Special(Special::ImaginaryUnit)) {
                f.set(a, self.one());
            } else if let Node::Pow([b, x]) = a.node() {
                let cur = f.get(b).cloned().unwrap_or_else(|| self.zero());
                f.set(b.clone(), self.add_(vec![cur, x.clone()]));
            } else if a.as_number().is_some_and(Number::is_one) {
                f.set(a, self.one());
            } else if a.as_number().is_some_and(Number::is_minus_one) {
                f.set(self.neg_(&a), self.one());
                f.set(self.int(-1), self.one());
            } else {
                return Err(Error::Unsupported(format!(
                    "radsimp: unexpected factor in i1: {a}"
                )));
            }
        }
        Ok(f)
    }

    /// `Factors.as_expr()`.
    pub fn gfactors_expr(&self, f: &GFactors) -> Expr {
        let args =
            f.0.iter()
                .map(|(b, x)| {
                    if x.is_one() {
                        b.clone()
                    } else if let Some(Number::Integer(_)) = x.as_number() {
                        let (bb, be) = self.as_base_exp(b);
                        self.pow_(&bb, &self.keep_coeff(x, &be))
                    } else {
                        self.pow_(b, x)
                    }
                })
                .collect();
        self.mul_(args)
    }

    /// `Factors.div(other)`: `self` and `other` with their gcd removed.
    pub fn gfactors_div(&self, s: &GFactors, other: &GFactors) -> Result<(GFactors, GFactors)> {
        let mut quo = s.clone();
        let mut rem = GFactors::default();
        for (factor, ex) in &other.0 {
            let mut ex = ex.clone();
            if let Some(q) = quo.get(factor).cloned() {
                let d = self.sub_(&q, &ex);
                if let Some(dn) = d.as_number() {
                    if !dn.is_positive() {
                        quo.remove(factor);
                    }
                    if !dn.is_negative() {
                        if !dn.is_zero() {
                            quo.set(factor.clone(), d.clone());
                        }
                        continue;
                    }
                    ex = self.neg_(&d);
                } else {
                    match self.extract_additively(&q, &ex) {
                        Some(r) => {
                            if r.is_zero() {
                                quo.remove(factor);
                            } else {
                                quo.set(factor.clone(), r);
                            }
                        }
                        None => {
                            let mut other_exp = ex.clone();
                            let (sc, sa) = self.as_coeff_add(&q);
                            if !sc.is_zero() {
                                let (oc, oa) = self.as_coeff_add(&other_exp);
                                let diff = sc.add(&oc.neg());
                                let (sce, oce) = (sc.expr(self), oc.expr(self));
                                if diff.is_positive() {
                                    quo.set(factor.clone(), self.sub_(&q, &oce));
                                    other_exp = oa;
                                } else if diff.is_negative() {
                                    quo.set(factor.clone(), self.sub_(&q, &sce));
                                    other_exp = self.sub_(&oa, &diff.expr(self));
                                } else {
                                    quo.set(factor.clone(), sa);
                                    other_exp = oa;
                                }
                            }
                            if !other_exp.is_zero() {
                                rem.set(factor.clone(), other_exp);
                            }
                        }
                    }
                    continue;
                }
            }
            rem.set(factor.clone(), ex);
        }
        Ok((self.gfactors_tidy(quo)?, self.gfactors_tidy(rem)?))
    }
}
