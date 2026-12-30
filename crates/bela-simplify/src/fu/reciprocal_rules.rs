use super::rule_memo::{Rule, RuleMemoContext};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuReciprocalRulesContextInternal {
    /// `TR0`: `rv.normal().factor().expand()`.
    fn tr0(&self, rv: &Expr) -> Result<Expr>;
    /// `TR1`: sec and csc to 1/cos and 1/sin.
    fn tr1(&self, rv: &Expr) -> Result<Expr>;
    /// `TR2`: tan and cot to sin/cos and cos/sin.
    fn tr2(&self, rv: &Expr) -> Result<Expr>;
    /// `TR2i`: sin/cos ratios to tan.
    fn tr2i(&self, rv: &Expr, half: bool) -> Result<Expr>;
    fn tr2i_ok(&self, k: &Expr, e: &Expr, half: bool) -> bool;
    fn tr2i_f(&self, rv: &Expr, half: bool) -> Result<Expr>;
}

impl FuReciprocalRulesContextInternal for crate::Context {
    fn tr0(&self, rv: &Expr) -> Result<Expr> {
        let n = self.fu_normal(rv);
        let f = self.fu_factor(&n)?;
        Ok(self.expand_(&f))
    }
    fn tr1(&self, rv: &Expr) -> Result<Expr> {
        self.bu_rule(Rule("TR1", 0, false), rv, &mut |rv| {
            Ok(match func_of(rv) {
                Some(Func::Sec) => self.div_(&self.one(), &self.ff(Func::Cos, &arg0(rv))),
                Some(Func::Csc) => self.div_(&self.one(), &self.ff(Func::Sin, &arg0(rv))),
                _ => rv.clone(),
            })
        })
    }
    fn tr2(&self, rv: &Expr) -> Result<Expr> {
        self.bu_rule(Rule("TR2", 0, false), rv, &mut |rv| {
            Ok(match func_of(rv) {
                Some(Func::Tan) => {
                    let a = arg0(rv);
                    self.div_(&self.ff(Func::Sin, &a), &self.ff(Func::Cos, &a))
                }
                Some(Func::Cot) => {
                    let a = arg0(rv);
                    self.div_(&self.ff(Func::Cos, &a), &self.ff(Func::Sin, &a))
                }
                _ => rv.clone(),
            })
        })
    }
    fn tr2i(&self, rv: &Expr, half: bool) -> Result<Expr> {
        self.bu_rule(Rule("TR2i", 0, half), rv, &mut |rv| self.tr2i_f(rv, half))
    }
    fn tr2i_ok(&self, k: &Expr, e: &Expr, half: bool) -> bool {
        (facts(e).integer() == Some(true) || facts(k).positive() == Some(true))
            && (is_sc(k)
                || half
                    && is_add(k)
                    && sympy_args(k).len() >= 2
                    && sympy_args(k)
                        .iter()
                        .any(|a| self.make_mul_args(a).iter().any(|ai| is_f(ai, Func::Cos))))
    }
    fn tr2i_f(&self, rv: &Expr, half: bool) -> Result<Expr> {
        if !is_mul(rv) {
            return Ok(rv.clone());
        }
        let (n, d) = self.as_numer_denom(rv);
        if is_atom(&n) || is_atom(&d) {
            return Ok(rv.clone());
        }
        // values are `None` once matched
        let to_opt =
            |f: Fac| Dict::<Option<Expr>>(f.0.into_iter().map(|(k, v)| (k, Some(v))).collect());
        let mut n = to_opt(self.powers_dict(&n));
        let mut ndone: Vec<(Expr, Expr)> = vec![];
        for k in n.keys() {
            let v = n.get(&k).unwrap().clone().unwrap();
            if !self.tr2i_ok(&k, &v, half) {
                n.pop(&k);
                ndone.push((k, v));
            }
        }
        if n.is_empty() {
            return Ok(rv.clone());
        }
        let mut d = to_opt(self.powers_dict(&d));
        let mut ddone: Vec<(Expr, Expr)> = vec![];
        for k in d.keys() {
            let v = d.get(&k).unwrap().clone().unwrap();
            if !self.tr2i_ok(&k, &v, half) {
                d.pop(&k);
                ddone.push((k, v));
            }
        }
        if d.is_empty() {
            return Ok(rv.clone());
        }
        let factorize = |d: &mut Dict<Option<Expr>>, ddone: &mut Vec<(Expr, Expr)>| -> Result<()> {
            let mut newk = vec![];
            for k in d.keys() {
                if is_add(&k) && sympy_args(&k).len() > 1 {
                    let knew = if half {
                        self.fu_factor(&k)?
                    } else {
                        self.factor_terms(&k, false, false, true)
                    };
                    if knew != k {
                        newk.push((k, knew));
                    }
                }
            }
            if !newk.is_empty() {
                let mut knews = vec![];
                for (k, knew) in newk {
                    d.pop(&k);
                    knews.push(knew);
                }
                let nk = self.powers_dict(&self.mul_(knews));
                for (k, e) in nk.0 {
                    // `d[k]` of a defaultdict(int)
                    let cur = match d.get(&k) {
                        Some(Some(c)) => c.clone(),
                        Some(None) => return Err(unsupported("TR2i: None exponent")),
                        None => {
                            d.set(k.clone(), Some(self.zero()));
                            self.zero()
                        }
                    };
                    let v = self.fa(&cur, &e);
                    if self.tr2i_ok(&k, &v, half) {
                        d.set(k, Some(v));
                    } else {
                        ddone.push((k, v));
                    }
                }
            }
            Ok(())
        };
        factorize(&mut n, &mut ndone)?;
        factorize(&mut d, &mut ddone)?;
        let eqv = |a: &Option<Expr>, b: &Option<Expr>| match (a, b) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        };
        let mut t = vec![];
        for k in n.keys() {
            let nk = n.get(&k).unwrap().clone();
            match func_of(&k) {
                Some(Func::Sin) => {
                    let a = self.ff_raw(Func::Cos, &arg0(&k));
                    if d.get(&a).is_some_and(|da| eqv(da, &nk)) {
                        t.push(self.pow_(&self.ff(Func::Tan, &arg0(&k)), nk.as_ref().unwrap()));
                        n.set(k.clone(), None);
                        d.set(a, None);
                    } else if half {
                        let a1 = self.fa(&self.one(), &a);
                        if d.get(&a1).is_some_and(|da| eqv(da, &nk)) {
                            let h = self.div_(&arg0(&k), &self.fi(2));
                            t.push(self.pow_(&self.ff(Func::Tan, &h), nk.as_ref().unwrap()));
                            n.set(k.clone(), None);
                            d.set(a1, None);
                        }
                    }
                }
                Some(Func::Cos) => {
                    let a = self.ff_raw(Func::Sin, &arg0(&k));
                    if d.get(&a).is_some_and(|da| eqv(da, &nk)) {
                        let e = self.neg_(nk.as_ref().unwrap());
                        t.push(self.pow_(&self.ff(Func::Tan, &arg0(&k)), &e));
                        n.set(k.clone(), None);
                        d.set(a, None);
                    }
                }
                _ => {
                    if half && is_add(&k) {
                        let ka = sympy_args(&k);
                        if ka[0].is_one() && is_integer_number(&ka[0]) && is_f(&ka[1], Func::Cos) {
                            let a = self.ff_raw(Func::Sin, &arg0(&ka[1]));
                            if let Some(Some(da)) = d.get(&a).cloned() {
                                if nk.as_ref() == Some(&da)
                                    && (facts(&da).integer() == Some(true)
                                        || facts(&a).positive() == Some(true))
                                {
                                    let h = self.div_(&arg0(&a), &self.fi(2));
                                    let e = self.neg_(nk.as_ref().unwrap());
                                    t.push(self.pow_(&self.ff(Func::Tan, &h), &e));
                                    n.set(k.clone(), None);
                                    d.set(a, None);
                                }
                            }
                        }
                    }
                }
            }
        }
        if t.is_empty() {
            return Ok(rv.clone());
        }
        let live = |d: &Dict<Option<Expr>>| -> Vec<Expr> {
            d.0.iter()
                .filter_map(|(b, e)| match e {
                    Some(e) if !e.is_zero() => Some(self.pow_(b, e)),
                    _ => None,
                })
                .collect()
        };
        let mut top = t;
        top.extend(live(&n));
        let mut rv = self.div_(&self.mul_(top), &self.mul_(live(&d)));
        let nd = self.mul_(ndone.iter().map(|(b, e)| self.pow_(b, e)).collect());
        let dd = self.mul_(ddone.iter().map(|(b, e)| self.pow_(b, e)).collect());
        rv = self.fm(&rv, &self.div_(&nd, &dd));
        Ok(rv)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_5.rs"));
