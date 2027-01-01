//! `fibonacci`, `lucas` and `tribonacci`: `eval` and the closed-form
//! rewrites.
#[allow(unused_imports)]
use crate::prelude::*;

use super::seq;
use super::{func_err, integer, is_special, unless_stopped, value_error};
use crate::error::Error;
use crate::expr::{Expr, Func, Special};
use crate::number::Integer;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait NumbersFibonacciContextInternal {
    /// `fibonacci.eval(n, sym=None)`.
    fn eval_fibonacci(&self, n: &Expr, sym: Option<&Expr>) -> Option<Expr>;
    /// `lucas.eval(n)`: `fibonacci(n + 1) + fibonacci(n - 1)`.
    fn eval_lucas(&self, n: &Expr) -> Option<Expr>;
    /// `tribonacci.eval(n, sym=None)`.
    fn eval_tribonacci(&self, n: &Expr, sym: Option<&Expr>) -> Option<Expr>;
    /// `fibonacci._eval_rewrite_as_sqrt`:
    /// `2**(-n)*sqrt(5)*((1 + sqrt(5))**n - (-sqrt(5) + 1)**n) / 5`.
    fn fibonacci_as_sqrt(&self, n: &Expr) -> Expr;
    /// `fibonacci._eval_rewrite_as_GoldenRatio`:
    /// `(GoldenRatio**n - 1/(-GoldenRatio)**n)/(2*GoldenRatio - 1)`.
    fn fibonacci_as_golden_ratio(&self, n: &Expr) -> Expr;
    /// `fibonacci._eval_rewrite_as_tractable`:
    /// `(GoldenRatio**n - cos(pi*n)/GoldenRatio**n)/sqrt(5)`.
    fn fibonacci_as_tractable(&self, n: &Expr) -> Expr;
    /// `lucas._eval_rewrite_as_sqrt`:
    /// `2**(-n)*((1 + sqrt(5))**n + (-sqrt(5) + 1)**n)`.
    fn lucas_as_sqrt(&self, n: &Expr) -> Expr;
    fn cbrt_(&self, x: &Expr) -> Expr;
    /// `tribonacci._eval_rewrite_as_sqrt`: the sum over the three roots of
    /// `x**3 - x**2 - x - 1`.
    fn tribonacci_as_sqrt(&self, n: &Expr) -> Expr;
    /// `tribonacci._eval_rewrite_as_TribonacciConstant`:
    /// `floor(3*b*TribonacciConstant**n/(b**2 - 2*b + 4) + 1/2)` with
    /// `b = cbrt(586 + 102*sqrt(33))`.
    fn tribonacci_as_constant(&self, n: &Expr) -> Expr;
}

impl NumbersFibonacciContextInternal for crate::Context {
    fn eval_fibonacci(&self, n: &Expr, sym: Option<&Expr>) -> Option<Expr> {
        if is_special(n, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        let ni = integer(n)?.to_i64()?;
        match sym {
            None => {
                // A number of more digits takes above 6 GB.
                if ni.unsigned_abs() > 1 << 36 {
                    return func_err(Error::Memory);
                }
                let v = self.big(unless_stopped(|| {
                    seq::fibonacci_checked(ni.unsigned_abs())
                })?);
                // (-1)**(n + 1) * fibonacci(-n)
                Some(if ni < 0 && ni % 2 == 0 {
                    self.neg_(&v)
                } else {
                    v
                })
            }
            Some(x) => {
                if ni < 1 {
                    return value_error(
                        "Fibonacci polynomials are defined only for positive integer indices.",
                    );
                }
                Some(self.int_poly_expr(&unless_stopped(|| seq::fibonacci_poly(ni as u64))?, x))
            }
        }
    }
    fn eval_lucas(&self, n: &Expr) -> Option<Expr> {
        if is_special(n, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        integer(n)?;
        let f = |k: i64| {
            let m = self.add_(vec![n.clone(), self.int(k)]);
            self.func_(Func::Fibonacci, vec![m])
        };
        Some(self.add_(vec![f(1), f(-1)]))
    }
    fn eval_tribonacci(&self, n: &Expr, sym: Option<&Expr>) -> Option<Expr> {
        if is_special(n, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        let ni = integer(n)?;
        if ni.is_negative() {
            return value_error(
                "Tribonacci polynomials are defined only for non-negative integer indices.",
            );
        }
        let ni = ni.to_i64()? as u64;
        Some(match sym {
            None => self.big(unless_stopped(|| seq::tribonacci(ni))?),
            Some(x) => self.int_poly_expr(&unless_stopped(|| seq::tribonacci_poly(ni))?, x),
        })
    }
    fn fibonacci_as_sqrt(&self, n: &Expr) -> Expr {
        let s5 = self.pow_(&self.int(5), &self.half());
        let a = self.pow_(&self.add_(vec![self.one(), s5.clone()]), n);
        let b = self.pow_(&self.add_(vec![self.neg_(&s5), self.one()]), n);
        let p = self.pow_(&self.int(2), &self.neg_(n));
        let num = self.mul_(vec![self.mul_(vec![p, s5]), self.sub_(&a, &b)]);
        self.div_(&num, &self.int(5))
    }
    fn fibonacci_as_golden_ratio(&self, n: &Expr) -> Expr {
        let phi = self.special(Special::GoldenRatio);
        let a = self.pow_(&phi, n);
        let b = self.div_(&self.one(), &self.pow_(&self.neg_(&phi), n));
        let d = self.sub_(&self.mul_(vec![self.int(2), phi]), &self.one());
        self.div_(&self.sub_(&a, &b), &d)
    }
    fn fibonacci_as_tractable(&self, n: &Expr) -> Expr {
        let phi = self.special(Special::GoldenRatio);
        let pn = self.pow_(&phi, n);
        let c = self.func_(
            Func::Cos,
            vec![self.mul_(vec![self.special(Special::Pi), n.clone()])],
        );
        let num = self.sub_(&pn, &self.div_(&c, &pn));
        self.div_(&num, &self.pow_(&self.int(5), &self.half()))
    }
    fn lucas_as_sqrt(&self, n: &Expr) -> Expr {
        let s5 = self.pow_(&self.int(5), &self.half());
        let a = self.pow_(&self.add_(vec![self.one(), s5.clone()]), n);
        let b = self.pow_(&self.add_(vec![self.neg_(&s5), self.one()]), n);
        let p = self.pow_(&self.int(2), &self.neg_(n));
        self.mul_(vec![p, self.add_(vec![a, b])])
    }
    fn cbrt_(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.rat(Integer::ONE, Integer::Small(3)))
    }
    fn tribonacci_as_sqrt(&self, n: &Expr) -> Expr {
        let i = self.imaginary_unit();
        let s3 = self.pow_(&self.int(3), &self.half());
        let s33 = self.pow_(&self.int(33), &self.half());
        let w = self.div_(
            &self.add_(vec![self.int(-1), self.mul_(vec![i, s3])]),
            &self.int(2),
        );
        let t = self.mul_(vec![self.int(3), s33]);
        let cp = self.cbrt_(&self.add_(vec![self.int(19), t.clone()]));
        let cm = self.cbrt_(&self.sub_(&self.int(19), &t));
        let w2 = self.pow_(&w, &self.int(2));
        let third = |e: Expr| self.div_(&self.add_(vec![self.one(), e]), &self.int(3));
        let a = third(self.add_(vec![cp.clone(), cm.clone()]));
        let b = third(self.add_(vec![
            self.mul_(vec![w.clone(), cp.clone()]),
            self.mul_(vec![w2.clone(), cm.clone()]),
        ]));
        let c = third(self.add_(vec![self.mul_(vec![w2, cp]), self.mul_(vec![w, cm])]));
        let n1 = self.add_(vec![n.clone(), self.one()]);
        let term = |p: &Expr, q: &Expr, r: &Expr| {
            let d = self.mul_(vec![self.sub_(p, q), self.sub_(p, r)]);
            self.div_(&self.pow_(p, &n1), &d)
        };
        self.add_(vec![term(&a, &b, &c), term(&b, &a, &c), term(&c, &a, &b)])
    }
    fn tribonacci_as_constant(&self, n: &Expr) -> Expr {
        let s33 = self.pow_(&self.int(33), &self.half());
        let b = self.cbrt_(&self.add_(vec![self.int(586), self.mul_(vec![self.int(102), s33])]));
        let tn = self.pow_(&self.special(Special::TribonacciConstant), n);
        let num = self.mul_(vec![self.int(3), b.clone(), tn]);
        let den = self.add_(vec![
            self.pow_(&b, &self.int(2)),
            self.mul_(vec![self.int(-2), b]),
            self.int(4),
        ]);
        let v = self.add_(vec![self.div_(&num, &den), self.half()]);
        self.func_(Func::Floor, vec![v])
    }
}
