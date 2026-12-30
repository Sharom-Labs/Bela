use super::rule_memo::{Rule, RuleMemoContext};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait FuPowerRulesContextInternal {
    /// `_TR56(rv, f, g, h, max, pow)`.
    fn tr56(
        &self,
        rv: &Expr,
        f: Func,
        g: Func,
        h: &dyn Fn(&Expr) -> Expr,
        max: i64,
        pow: bool,
    ) -> Result<Expr>;
    /// The step of [`Self::tr56`] at `rv` itself.
    fn tr56_node(
        &self,
        rv: &Expr,
        f: Func,
        g: Func,
        h: &dyn Fn(&Expr) -> Expr,
        max: i64,
        pow: bool,
    ) -> Result<Expr>;
    /// `TR5`: sin**2 to 1 - cos**2.
    fn tr5(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr>;
    /// `TR6`: cos**2 to 1 - sin**2.
    fn tr6(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr>;
    /// `TR7`: lower the degree of cos(x)**2.
    fn tr7(&self, rv: &Expr) -> Result<Expr>;
    /// `TR15`: negative powers of sin to cot.
    fn tr15(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr>;
    /// `TR16`: negative powers of cos to tan.
    fn tr16(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr>;
    fn tr1516(&self, rv: &Expr, f: Func, g: Func, max: i64, pow: bool) -> Result<Expr>;
    /// `TR111`: negative powers of tan, sin and cos to cot, csc and sec.
    fn tr111(&self, rv: &Expr) -> Result<Expr>;
    /// `TR22`: tan**2 to sec**2 - 1 and cot**2 to csc**2 - 1.
    fn tr22(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr>;
    /// `TRpower`: positive integer powers of sin and cos to sums.
    fn trpower(&self, rv: &Expr) -> Result<Expr>;
}

impl FuPowerRulesContextInternal for crate::Context {
    fn tr56(
        &self,
        rv: &Expr,
        f: Func,
        g: Func,
        h: &dyn Fn(&Expr) -> Expr,
        max: i64,
        pow: bool,
    ) -> Result<Expr> {
        // `g` names the identity: no two of them lead to the same function.
        self.bu_rule(Rule(g.name(), max, pow), rv, &mut |rv| {
            self.tr56_node(rv, f, g, h, max, pow)
        })
    }
    fn tr56_node(
        &self,
        rv: &Expr,
        f: Func,
        g: Func,
        h: &dyn Fn(&Expr) -> Expr,
        max: i64,
        pow: bool,
    ) -> Result<Expr> {
        let Node::Pow([b, x]) = rv.node() else {
            return Ok(rv.clone());
        };
        if func_of(b) != Some(f) {
            return Ok(rv.clone());
        }
        if facts(x).real() != Some(true) {
            return Ok(rv.clone());
        }
        if self.is_lt(x, &self.zero()) == Some(true) {
            return Ok(rv.clone());
        }
        if self.is_gt(x, &self.fi(max)) == Some(true) {
            return Ok(rv.clone());
        }
        let is_int = |v: i64| *x == self.fi(v);
        if is_int(1) {
            return Ok(rv.clone());
        }
        let a = arg0(b);
        let sq = self.pow_(&self.ff(g, &a), &self.fi(2));
        if is_int(2) {
            return Ok(h(&sq));
        }
        let m2 = self.mod_(x, &self.fi(2));
        let floor_half = || self.ff(Func::Floor, &self.div_(x, &self.fi(2)));
        if m2 == self.one() {
            let e = floor_half();
            return Ok(self.fm(&self.ff(f, &a), &self.pow_(&h(&sq), &e)));
        }
        let e = if is_int(4) {
            self.fi(2)
        } else if !pow {
            if !m2.is_zero() {
                return Ok(rv.clone());
            }
            floor_half()
        } else {
            let Some(Number::Integer(n)) = x.as_number() else {
                return Err(unsupported("perfect_power of a non-integer"));
            };
            if crate::build::pow::perfect_power(n).is_none() {
                return Ok(rv.clone());
            }
            floor_half()
        };
        Ok(self.pow_(&h(&sq), &e))
    }
    fn tr5(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.tr56(
            rv,
            Func::Sin,
            Func::Cos,
            &|x| self.sub_(&self.one(), x),
            max,
            pow,
        )
    }
    fn tr6(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.tr56(
            rv,
            Func::Cos,
            Func::Sin,
            &|x| self.sub_(&self.one(), x),
            max,
            pow,
        )
    }
    fn tr7(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |rv| {
            if let Node::Pow([b, x]) = rv.node() {
                if is_f(b, Func::Cos) && *x == self.fi(2) {
                    let c = self.ff(Func::Cos, &self.fm(&self.fi(2), &arg0(b)));
                    return Ok(self.div_(&self.fa(&self.one(), &c), &self.fi(2)));
                }
            }
            Ok(rv.clone())
        })
    }
    fn tr15(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.tr1516(rv, Func::Sin, Func::Cot, max, pow)
    }
    fn tr16(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.tr1516(rv, Func::Cos, Func::Tan, max, pow)
    }
    fn tr1516(&self, rv: &Expr, f: Func, g: Func, max: i64, pow: bool) -> Result<Expr> {
        self.bu_rule(
            Rule(if f == Func::Sin { "TR15" } else { "TR16" }, max, pow),
            rv,
            &mut |rv| {
                let Node::Pow([b, e]) = rv.node() else {
                    return Ok(rv.clone());
                };
                if !is_f(b, f) {
                    return Ok(rv.clone());
                }
                if self.mod_(e, &self.fi(2)) == self.one() {
                    // both TR15 and TR16 call TR15 here
                    let up = self.tr15(&self.pow_(b, &self.fa(e, &self.one())), 4, false)?;
                    return Ok(self.div_(&up, b));
                }
                let ia = self.div_(&self.one(), rv);
                // Not below: there the squares are of `f`, not of `1/f`.
                let a = self.tr56_node(&ia, f, g, &|x| self.fa(&self.one(), x), max, pow)?;
                Ok(if a != ia { a } else { rv.clone() })
            },
        )
    }
    fn tr111(&self, rv: &Expr) -> Result<Expr> {
        self.bu_rule(Rule("TR111", 0, false), rv, &mut |rv| {
            let Node::Pow([b, e]) = rv.node() else {
                return Ok(rv.clone());
            };
            if !(facts(b).positive() == Some(true)
                || facts(e).integer() == Some(true) && facts(e).negative() == Some(true))
            {
                return Ok(rv.clone());
            }
            let g = match func_of(b) {
                Some(Func::Tan) => Func::Cot,
                Some(Func::Sin) => Func::Csc,
                Some(Func::Cos) => Func::Sec,
                _ => return Ok(rv.clone()),
            };
            Ok(self.pow_(&self.ff(g, &arg0(b)), &self.neg_(e)))
        })
    }
    fn tr22(&self, rv: &Expr, max: i64, pow: bool) -> Result<Expr> {
        self.bu_rule(Rule("TR22", max, pow), rv, &mut |rv| {
            let Node::Pow([b, _]) = rv.node() else {
                return Ok(rv.clone());
            };
            if !matches!(func_of(b), Some(Func::Cot | Func::Tan)) {
                return Ok(rv.clone());
            }
            let h = |x: &Expr| self.sub_(x, &self.one());
            let rv = self.tr56(rv, Func::Tan, Func::Sec, &h, max, pow)?;
            self.tr56(&rv, Func::Cot, Func::Csc, &h, max, pow)
        })
    }
    fn trpower(&self, rv: &Expr) -> Result<Expr> {
        self.bu(rv, &mut |rv| {
            let Node::Pow([b, _]) = rv.node() else {
                return Ok(rv.clone());
            };
            if !is_sc(b) {
                return Ok(rv.clone());
            }
            let (b, n) = self.as_base_exp(rv);
            let x = arg0(&b);
            let Some(Number::Integer(ni)) = n.as_number() else {
                return Ok(rv.clone());
            };
            if ni.is_negative() || ni.is_zero() {
                return Ok(rv.clone());
            }
            let nn = ni.to_i64().ok_or_else(|| unsupported("huge power"))?;
            let binom = |k: i64| {
                let mut c = Integer::ONE;
                for i in 0..k {
                    c = c.mul(&Integer::Small(nn - i));
                    c = c.div_mod_floor(&Integer::Small(i + 1)).0;
                }
                self.number(Number::Integer(c))
            };
            let c2 = self.pow_(&self.fi(2), &self.fi(1 - nn));
            let odd = nn % 2 == 1;
            let is_cos = is_f(&b, Func::Cos);
            let m1 = self.fi(-1);
            let mut rv;
            if odd && is_cos {
                let terms = (0..(nn + 1) / 2)
                    .map(|k| {
                        self.fm(
                            &binom(k),
                            &self.ff(Func::Cos, &self.fm(&self.fi(nn - 2 * k), &x)),
                        )
                    })
                    .collect();
                rv = self.fm(&c2, &self.add_(terms));
            } else if odd {
                let sg = self.pow_(&m1, &self.fi((nn - 1) / 2));
                let terms = (0..(nn + 1) / 2)
                    .map(|k| {
                        let t = self.fm(&binom(k), &self.pow_(&m1, &self.fi(k)));
                        self.fm(&t, &self.ff(Func::Sin, &self.fm(&self.fi(nn - 2 * k), &x)))
                    })
                    .collect();
                rv = self.fm(&self.fm(&c2, &sg), &self.add_(terms));
            } else if is_cos {
                let terms = (0..nn / 2)
                    .map(|k| {
                        self.fm(
                            &binom(k),
                            &self.ff(Func::Cos, &self.fm(&self.fi(nn - 2 * k), &x)),
                        )
                    })
                    .collect();
                rv = self.fm(&c2, &self.add_(terms));
            } else {
                let sg = self.pow_(&m1, &self.fi(nn / 2));
                let terms = (0..nn / 2)
                    .map(|k| {
                        let t = self.fm(&binom(k), &self.pow_(&m1, &self.fi(k)));
                        self.fm(&t, &self.ff(Func::Cos, &self.fm(&self.fi(nn - 2 * k), &x)))
                    })
                    .collect();
                rv = self.fm(&self.fm(&c2, &sg), &self.add_(terms));
            }
            if !odd {
                let c = self.fm(&self.pow_(&self.fi(2), &self.fi(-nn)), &binom(nn / 2));
                rv = self.fa(&rv, &c);
            }
            Ok(rv)
        })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_3.rs"));
