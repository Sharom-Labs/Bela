use super::rule_memo::{Rule, RuleMemoContext};
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FuAngleRulesContextInternal {
    /// `TR3`: induced formulas, `sin(-a) = -sin(a)` and the like.
    fn tr3(&self, rv: &Expr) -> Result<Expr>;
    /// `TR4`: values at special angles (re-evaluated).
    fn tr4(&self, rv: &Expr) -> Result<Expr>;
    /// `TR10`: sin and cos of sums expanded.
    fn tr10(&self, rv: &Expr, first: bool) -> Result<Expr>;
    /// `TR10i`: sums of products to sin or cos of sums.
    fn tr10i(&self, rv: &Expr) -> Result<Expr>;
    fn tr10i_f(&self, rv: &Expr) -> Result<Expr>;
    /// `TR11(rv, base)`: double angles to single angles.
    fn tr11(&self, rv: &Expr, base: Option<&Expr>) -> Result<Expr>;
    /// `_TR11`: TR11 only where a matching half-angle function is in the
    /// other side of the fraction.
    fn tr11_(&self, rv: &Expr) -> Result<Expr>;
}

impl FuAngleRulesContextInternal for crate::Context {
    fn tr3(&self, rv: &Expr) -> Result<Expr> {
        let rv = self.fu_replace(rv, &is_trig, &|x| {
            self.fu_replace(x, &|n| is_mul(n) && crate::assume::is_number(n), &|n| {
                Ok(self.mul_(sympy_args(n)))
            })
        })?;
        let pi = self.special(Special::Pi);
        self.bu_rule(Rule("TR3", 0, false), &rv, &mut |rv| {
            if !is_trig(rv) {
                return Ok(rv.clone());
            }
            let f = func_of(rv).unwrap();
            let rv = self.ff(f, &self.signsimp(&arg0(rv), true));
            if !is_trig(&rv) {
                return Ok(rv);
            }
            let a = arg0(&rv);
            let p4 = self.div_(&pi, &self.fi(4));
            let p2 = self.div_(&pi, &self.fi(2));
            if facts(&self.sub_(&a, &p4)).positive() == Some(true)
                && facts(&self.sub_(&p2, &a)).positive() == Some(true)
            {
                let g = match func_of(&rv).unwrap() {
                    Func::Cos => Func::Sin,
                    Func::Sin => Func::Cos,
                    Func::Tan => Func::Cot,
                    Func::Cot => Func::Tan,
                    Func::Sec => Func::Csc,
                    _ => Func::Sec,
                };
                return Ok(self.ff(g, &self.sub_(&p2, &a)));
            }
            Ok(rv)
        })
    }
    fn tr4(&self, rv: &Expr) -> Result<Expr> {
        let pi = self.special(Special::Pi);
        self.fu_replace(
            rv,
            &|x| {
                is_trig(x) && {
                    let r = self.div_(&arg0(x), &pi);
                    match r.as_number() {
                        Some(Number::Integer(_)) => true,
                        Some(Number::Rational(q)) => {
                            matches!(q.denom().to_i64(), Some(2 | 3 | 4 | 6))
                        }
                        _ => false,
                    }
                }
            },
            &|x| {
                let a = arg0(x);
                let a = if a.args().is_empty() {
                    a
                } else {
                    self.rebuild(a.node(), sympy_args(&a))?
                };
                Ok(self.ff(func_of(x).unwrap(), &a))
            },
        )
    }
    fn tr10(&self, rv: &Expr, first: bool) -> Result<Expr> {
        self.bu_rule(Rule("TR10", 0, first), rv, &mut |rv| {
            let Some(f @ (Func::Cos | Func::Sin)) = func_of(rv) else {
                return Ok(rv.clone());
            };
            let arg = arg0(rv);
            if !is_add(&arg) {
                return Ok(rv.clone());
            }
            let mut args = sympy_args(&arg);
            if first {
                ordered(&mut args);
            }
            let a = args.pop().unwrap();
            let b = self.add_unevaluated(args)?;
            // The addition formulas use arithmetic operators, not Mul/
            // Add constructors. Preserve their evaluation order too: a
            // product can dispatch to AccumBounds before the next recursion.
            let left_a = self.ff(f, &a);
            let mut left_b = self.ff(Func::Cos, &b);
            if is_add(&b) {
                left_b = self.tr10(&left_b, false)?;
            }
            let left = self.py_mul(&left_a, &left_b)?;
            let other = if f == Func::Sin { Func::Cos } else { Func::Sin };
            let right_a = self.ff(other, &a);
            let mut right_b = self.ff(Func::Sin, &b);
            if is_add(&b) {
                right_b = self.tr10(&right_b, false)?;
            }
            let right = self.py_mul(&right_a, &right_b)?;
            if f == Func::Sin {
                self.py_add(&left, &right)
            } else {
                self.py_sub(&left, &right)
            }
        })
    }
    fn tr10i(&self, rv: &Expr) -> Result<Expr> {
        self.bu_rule(Rule("TR10i", 0, false), rv, &mut |rv| self.tr10i_f(rv))
    }
    fn tr10i_f(&self, rv: &Expr) -> Result<Expr> {
        if !is_add(rv) {
            return Ok(rv.clone());
        }
        let do_ = |x: &Expr| self.pair_do(x, true);
        let key2 = |x: &Expr| {
            let mut v: Vec<Expr> = self.free_symbols(x).into_iter().collect();
            ordered(&mut v);
            v
        };
        let mut rv = self.process_common_addends(rv, &do_, Some(&key2))?;
        let half = self.rat(Integer::ONE, Integer::Small(2));
        let root3 = self.pow_(&self.fi(3), &half);
        let inv_root3 = self.div_(&self.one(), &root3);
        while is_add(&rv) {
            let mut byrad: Vec<(Expr, Vec<Option<Expr>>)> = vec![];
            for a in sympy_args(&rv) {
                let mut key = self.one();
                if is_mul(&a) {
                    for ai in sympy_args(&a) {
                        if let Node::Pow([b, x]) = ai.node() {
                            if *x == half && is_integer_number(b) {
                                key = ai.clone();
                                break;
                            }
                        }
                    }
                }
                match byrad.iter_mut().find(|(k, _)| *k == key) {
                    Some(slot) => slot.1.push(Some(a)),
                    None => byrad.push((key, vec![Some(a)])),
                }
            }
            let mut args = vec![];
            for ai in 0..byrad.len() {
                let a = byrad[ai].0.clone();
                for b in [self.fm(&root3, &a), inv_root3.clone()] {
                    let Some(bi) = byrad.iter().position(|(k, _)| *k == b) else {
                        continue;
                    };
                    for i in 0..byrad[ai].1.len() {
                        let Some(x) = byrad[ai].1[i].clone() else {
                            continue;
                        };
                        for j in 0..byrad[bi].1.len() {
                            let Some(y) = byrad[bi].1[j].clone() else {
                                continue;
                            };
                            bela_core::interrupt::check_work()?;
                            let was = self.fa(&x, &y);
                            let new = do_(&was)?;
                            if new != was {
                                args.push(new);
                                byrad[ai].1[i] = None;
                                byrad[bi].1[j] = None;
                                break;
                            }
                        }
                    }
                }
            }
            if !args.is_empty() {
                for (_, v) in byrad {
                    args.push(
                        self.add_(v.into_iter().flatten().filter(|x| !x.is_zero()).collect()),
                    );
                }
                rv = self.add_(args);
            } else {
                rv = do_(&rv)?;
                break;
            }
        }
        Ok(rv)
    }
    fn tr11(&self, rv: &Expr, base: Option<&Expr>) -> Result<Expr> {
        self.bu(rv, &mut |rv| {
            let Some(f @ (Func::Cos | Func::Sin)) = func_of(rv) else {
                return Ok(rv.clone());
            };
            if let Some(base) = base {
                let mut t = self.ff(f, &self.fm(base, &self.fi(2)));
                let mut co = self.one();
                if is_mul(&t) {
                    let (c, r) = self.as_coeff_mul(&t);
                    co = c.expr(self);
                    t = r;
                }
                if !is_sc(&t) {
                    return Ok(rv.clone());
                }
                if arg0(rv) == arg0(&t) {
                    let c = self.ff(Func::Cos, base);
                    let s = self.ff(Func::Sin, base);
                    return Ok(if f == Func::Cos {
                        let num =
                            self.sub_(&self.pow_(&c, &self.fi(2)), &self.pow_(&s, &self.fi(2)));
                        self.div_(&num, &co)
                    } else {
                        let num = self.fm(&self.fm(&self.fi(2), &c), &s);
                        self.div_(&num, &co)
                    });
                }
                return Ok(rv.clone());
            }
            let a = arg0(rv);
            if a.as_number().is_some()
                || matches!(a.node(), Node::Special(s) if s.is_number_class())
            {
                return Ok(rv.clone());
            }
            let (c, m) = self.as_coeff_mul_rational(&a);
            let Some((p, q)) = c.as_fraction() else {
                return Ok(rv.clone());
            };
            // Recursing on both sine and cosine can double the printed
            // expression at every halving. Keep extreme coefficients in
            // their compact (and exact) original form.
            if p.is_even() && p.to_big().trailing_zeros().is_some_and(|k| k <= 8) {
                let (h, _) = p.div_mod_floor(&Integer::Small(2));
                let arg = self.div_(
                    &self.fm(&self.number(Number::Integer(h)), &m),
                    &self.number(Number::Integer(q)),
                );
                let c = self.tr11(&self.ff(Func::Cos, &arg), None)?;
                let s = self.tr11(&self.ff(Func::Sin, &arg), None)?;
                return Ok(if f == Func::Sin {
                    self.fm(&self.fm(&self.fi(2), &s), &c)
                } else {
                    self.sub_(&self.pow_(&c, &self.fi(2)), &self.pow_(&s, &self.fi(2)))
                });
            }
            Ok(rv.clone())
        })
    }
    fn tr11_(&self, rv: &Expr) -> Result<Expr> {
        self.bu_rule(Rule("_TR11", 0, false), rv, &mut |rv| {
            if !Self::is_expr_node(rv) {
                return Ok(rv.clone());
            }
            let sincos_args = |flat: &Expr| {
                let mut sin_a: Vec<Expr> = vec![];
                let mut cos_a: Vec<Expr> = vec![];
                for fi in self.make_mul_args(flat) {
                    let (b, e) = self.as_base_exp(&fi);
                    if let Some(Number::Integer(k)) = e.as_number() {
                        if !k.is_negative() && !k.is_zero() {
                            let dst = match func_of(&b) {
                                Some(Func::Cos) => &mut cos_a,
                                Some(Func::Sin) => &mut sin_a,
                                _ => continue,
                            };
                            let x = arg0(&b);
                            if !dst.contains(&x) {
                                dst.push(x);
                            }
                        }
                    }
                }
                (sin_a, cos_a)
            };
            let (n, d) = self.as_numer_denom(rv);
            let mut num = sincos_args(&n);
            let mut den = sincos_args(&d);
            let handle = |rv: Expr,
                          num: &(Vec<Expr>, Vec<Expr>),
                          den: &mut (Vec<Expr>, Vec<Expr>)|
             -> Result<Expr> {
                let mut rv = rv;
                for narg in &num.0 {
                    let half = self.div_(narg, &self.fi(2));
                    let list = if den.1.contains(&half) {
                        &mut den.1
                    } else if den.0.contains(&half) {
                        &mut den.0
                    } else {
                        continue;
                    };
                    rv = self.tr11(&rv, Some(&half))?;
                    list.retain(|x| *x != half);
                }
                Ok(rv)
            };
            let rv = handle(rv.clone(), &num, &mut den)?;
            handle(rv, &den, &mut num)
        })
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_1.rs"));
