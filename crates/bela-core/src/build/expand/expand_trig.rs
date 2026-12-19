//! The `trig` hint of `expand`: each trigonometric and hyperbolic
//! function's `_eval_expand_trig` (sympy/functions/elementary/
//! trigonometric.py and hyperbolic.py), with the Chebyshev polynomials of
//! sympy/functions/special/polynomials.py.

use super::expand::Hints;
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;
use crate::order::sympy_args;
use num_bigint::BigInt;

/// `itertools.combinations(range(n), k)`, in its order.
fn combinations(n: usize, k: usize) -> Vec<Vec<usize>> {
    fn go(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if cur.len() == k {
            out.push(cur.clone());
            return;
        }
        for i in start..n {
            cur.push(i);
            go(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    let mut out = vec![];
    go(0, n, k, &mut vec![], &mut out);
    out
}

impl Context {
    /// `chebyshevt(n, x)` (`second` false) or `chebyshevu(n, x)`, the
    /// functions of `sympy/functions/special/polynomials.py`.
    pub fn chebyshev_func(&self, n: i64, x: &Expr, second: bool) -> Expr {
        let f = if second {
            Func::ChebyshevU
        } else {
            Func::ChebyshevT
        };
        self.func_(f, vec![self.int(n), x.clone()])
    }

    fn symmetric_poly(&self, i: usize, gens: &[Expr]) -> Expr {
        if i == 0 {
            return self.one();
        }
        let terms = combinations(gens.len(), i)
            .into_iter()
            .map(|s| self.mul_(s.into_iter().map(|j| gens[j].clone()).collect()))
            .collect();
        self.add_(terms)
    }

    /// `f(arg, evaluate=False)._eval_expand_trig(**hints)`.
    pub fn expand_trig_func(&self, f: Func, arg: &Expr, hints: &Hints) -> Expr {
        let fe = |g: Func, x: &Expr| self.func_(g, vec![x.clone()]);
        let rec = |g: Func, x: &Expr| self.expand_trig_func(g, x, hints);
        let is_add = matches!(arg.node(), Node::Add(_));
        let is_mul = matches!(arg.node(), Node::Mul(_));
        match f {
            Func::Sin | Func::Cos => {
                if is_add {
                    let (x, y) = self.as_two_terms(arg);
                    let (sx, sy) = (rec(Func::Sin, &x), rec(Func::Sin, &y));
                    let (cx, cy) = (rec(Func::Cos, &x), rec(Func::Cos, &y));
                    return if f == Func::Sin {
                        self.add_(vec![self.mul_(vec![sx, cy]), self.mul_(vec![sy, cx])])
                    } else {
                        self.sub_(&self.mul_(vec![cx, cy]), &self.mul_(vec![sx, sy]))
                    };
                }
                if is_mul {
                    let (n, x) = self.as_coeff_mul_rational(arg);
                    if let Some(Number::Integer(ni)) = n.as_number() {
                        let Some(nn) = ni.to_i64() else {
                            return fe(f, arg);
                        };
                        if f == Func::Cos {
                            return self.chebyshev_func(nn, &fe(Func::Cos, &x), false);
                        }
                        let s = fe(Func::Sin, &x);
                        let neg1 = |k: i64| self.int(if k.rem_euclid(2) == 0 { 1 } else { -1 });
                        if nn.rem_euclid(2) == 1 {
                            // S.NegativeOne**((n - 1)/2)*chebyshevt(n, sin(x))
                            return self.mul_(vec![
                                neg1((nn - 1) / 2),
                                self.chebyshev_func(nn, &s, false),
                            ]);
                        }
                        let m = self.mul_(vec![
                            neg1(nn / 2 - 1),
                            fe(Func::Cos, &x),
                            self.chebyshev_func(nn - 1, &s, true),
                        ]);
                        return self.expand_mul_method(&m);
                    }
                }
                fe(f, arg)
            }
            Func::Tan | Func::Cot => {
                if is_add {
                    let args = sympy_args(arg);
                    let n = args.len();
                    let tx: Vec<Expr> = args.iter().map(|x| rec(f, x)).collect();
                    let ys: Vec<Expr> = (0..n).map(|i| self.symbol(&format!("Y{i}"))).collect();
                    let mut p = [self.zero(), self.zero()];
                    if f == Func::Tan {
                        for i in 0..=n {
                            let sign = if (i % 4) / 2 == 0 { 1 } else { -1 };
                            let t = self.mul_(vec![self.symmetric_poly(i, &ys), self.int(sign)]);
                            let slot = 1 - i % 2;
                            p[slot] = self.add_(vec![p[slot].clone(), t]);
                        }
                    } else {
                        for i in (0..=n).rev() {
                            let sign = if ((n - i) % 4) / 2 == 0 { 1 } else { -1 };
                            let t = self.mul_(vec![self.symmetric_poly(i, &ys), self.int(sign)]);
                            let slot = (n - i) % 2;
                            p[slot] = self.add_(vec![p[slot].clone(), t]);
                        }
                    }
                    let q = self.div_(&p[0], &p[1]);
                    let pairs: Vec<(Expr, Expr)> = ys.into_iter().zip(tx).collect();
                    return self.subs_dict(&q, &pairs).unwrap_or(q);
                }
                if is_mul {
                    let (coeff, terms) = self.as_coeff_mul_rational(arg);
                    if let Some(Number::Integer(ci)) = coeff.as_number() {
                        if ci > &crate::number::Integer::from(1) {
                            let z = self
                                .symbol_with("dummy", &[(crate::assume::Fact::Real, true)])
                                .expect("consistent");
                            let i = self.imaginary_unit();
                            let base = if f == Func::Tan {
                                self.add_(vec![self.one(), self.mul_(vec![i, z.clone()])])
                            } else {
                                self.add_(vec![z.clone(), i])
                            };
                            let pp = self.expand_(&self.pow_(&base, &coeff.expr(self)));
                            let re = self.func_(Func::Re, vec![pp.clone()]);
                            let im = self.func_(Func::Im, vec![pp]);
                            let q = if f == Func::Tan {
                                self.div_(&im, &re)
                            } else {
                                self.div_(&re, &im)
                            };
                            let fx = fe(f, &terms);
                            return self.subs(&q, &z, &fx).unwrap_or(q);
                        }
                    }
                }
                fe(f, arg)
            }
            Func::Sec | Func::Csc | Func::Sech | Func::Csch => {
                // `_calculate_reciprocal`: 1/(reciprocal)._eval_expand_trig()
                let g = match f {
                    Func::Sec => Func::Cos,
                    Func::Csc => Func::Sin,
                    Func::Sech => Func::Cosh,
                    _ => Func::Sinh,
                };
                self.div_(&self.one(), &rec(g, arg))
            }
            Func::Sinh | Func::Cosh => {
                let arg = if hints.deep {
                    self.expand_with(arg, hints)
                } else {
                    arg.clone()
                };
                let xy = if matches!(arg.node(), Node::Add(_)) {
                    Some(self.as_two_terms(&arg))
                } else {
                    let (coeff, terms) = self.as_coeff_mul_rational(&arg);
                    match coeff.as_number() {
                        Some(Number::Integer(ci)) if !ci.is_one() && !terms.is_one() => {
                            let y = self.mul_(vec![
                                self.sub_(&coeff.expr(self), &self.one()),
                                terms.clone(),
                            ]);
                            Some((terms, y))
                        }
                        _ => None,
                    }
                };
                let Some((x, y)) = xy else {
                    return fe(f, &arg);
                };
                let (shx, chx) = (fe(Func::Sinh, &x), fe(Func::Cosh, &x));
                let (shy, chy) = (fe(Func::Sinh, &y), fe(Func::Cosh, &y));
                let s = if f == Func::Sinh {
                    self.add_(vec![self.mul_(vec![shx, chy]), self.mul_(vec![shy, chx])])
                } else {
                    self.add_(vec![self.mul_(vec![chx, chy]), self.mul_(vec![shx, shy])])
                };
                // `.expand(trig=True)` with the default hints
                self.expand_with(
                    &s,
                    &Hints {
                        trig: true,
                        ..Hints::default()
                    },
                )
            }
            Func::Tanh | Func::Coth => {
                if is_add {
                    let args = sympy_args(arg);
                    let n = args.len();
                    let cx: Vec<Expr> = args.iter().map(|x| rec(f, x)).collect();
                    if f == Func::Tanh {
                        let mut p = [self.zero(), self.zero()];
                        for i in 0..=n {
                            p[i % 2] =
                                self.add_(vec![p[i % 2].clone(), self.symmetric_poly(i, &cx)]);
                        }
                        return self.div_(&p[1], &p[0]);
                    }
                    let mut p: [Vec<Expr>; 2] = [vec![], vec![]];
                    for i in (0..=n).rev() {
                        p[(n - i) % 2].push(self.symmetric_poly(i, &cx));
                    }
                    return self.div_(&self.add_(p[0].clone()), &self.add_(p[1].clone()));
                }
                if is_mul {
                    // tanh uses as_coeff_Mul(), coth as_coeff_Mul(rational=True)
                    let (coeff, x) = if f == Func::Tanh {
                        let (c, x) = self.as_coeff_mul(arg);
                        (c.expr(self), x)
                    } else {
                        let (c, x) = self.as_coeff_mul_rational(arg);
                        (c.expr(self), x)
                    };
                    if let Some(Number::Integer(ci)) = coeff.as_number() {
                        if let Some(c) = ci.to_u32().filter(|&c| c > 1) {
                            let c = c as u64;
                            let t = fe(f, &x);
                            let binom = |k: u64| -> Expr {
                                let mut b = BigInt::from(1);
                                for j in 0..k {
                                    b = b * BigInt::from(c - j) / BigInt::from(j + 1);
                                }
                                self.number(Number::Integer(crate::number::Integer::from_big(b)))
                            };
                            let term = |k: u64| {
                                self.mul_(vec![binom(k), self.pow_(&t, &self.int(k as i64))])
                            };
                            if f == Func::Tanh {
                                let n = (1..=c).step_by(2).map(term).collect();
                                let d = (0..=c).step_by(2).map(term).collect();
                                return self.div_(&self.add_(n), &self.add_(d));
                            }
                            let mut p: [Vec<Expr>; 2] = [vec![], vec![]];
                            for i in (0..=c).rev() {
                                p[((c - i) % 2) as usize].push(term(i));
                            }
                            return self.div_(&self.add_(p[0].clone()), &self.add_(p[1].clone()));
                        }
                    }
                }
                fe(f, arg)
            }
            _ => fe(f, arg),
        }
    }
}
