//! Operator overloads and convenience methods on [`Expr`].
//!
//! Operators build in the operands' context and panic if the operands belong
//! to different contexts; use the fallible [`Context`] methods to handle that
//! case as an error.

use std::ops::{Add, Div, Mul, Neg, Sub};

use crate::error::Result;
use crate::expr::{Expr, Func};

fn ok(r: Result<Expr>) -> Expr {
    r.unwrap_or_else(|e| panic!("{e}"))
}

macro_rules! binop {
    ($trait:ident, $method:ident, |$c:ident, $a:ident, $b:ident| $body:expr) => {
        impl $trait<&Expr> for &Expr {
            type Output = Expr;
            fn $method(self, rhs: &Expr) -> Expr {
                let ($c, $a, $b) = (self.context(), self, rhs);
                ok($body)
            }
        }
        impl $trait<Expr> for Expr {
            type Output = Expr;
            fn $method(self, rhs: Expr) -> Expr {
                (&self).$method(&rhs)
            }
        }
        impl $trait<&Expr> for Expr {
            type Output = Expr;
            fn $method(self, rhs: &Expr) -> Expr {
                (&self).$method(rhs)
            }
        }
        impl $trait<Expr> for &Expr {
            type Output = Expr;
            fn $method(self, rhs: Expr) -> Expr {
                self.$method(&rhs)
            }
        }
        impl $trait<i64> for &Expr {
            type Output = Expr;
            fn $method(self, rhs: i64) -> Expr {
                self.$method(&self.context().integer(rhs))
            }
        }
        impl $trait<i64> for Expr {
            type Output = Expr;
            fn $method(self, rhs: i64) -> Expr {
                (&self).$method(rhs)
            }
        }
        impl $trait<&Expr> for i64 {
            type Output = Expr;
            fn $method(self, rhs: &Expr) -> Expr {
                rhs.context().integer(self).$method(rhs)
            }
        }
        impl $trait<Expr> for i64 {
            type Output = Expr;
            fn $method(self, rhs: Expr) -> Expr {
                self.$method(&rhs)
            }
        }
        impl $trait<f64> for &Expr {
            type Output = Expr;
            fn $method(self, rhs: f64) -> Expr {
                self.$method(&self.context().float(rhs))
            }
        }
        impl $trait<&Expr> for f64 {
            type Output = Expr;
            fn $method(self, rhs: &Expr) -> Expr {
                rhs.context().float(self).$method(rhs)
            }
        }
    };
}

binop!(Add, add, |c, a, b| c.add([a.clone(), b.clone()]));
binop!(Sub, sub, |c, a, b| c.sub(a, b));
binop!(Mul, mul, |c, a, b| c.mul([a.clone(), b.clone()]));
binop!(Div, div, |c, a, b| c.div(a, b));

impl Neg for &Expr {
    type Output = Expr;
    fn neg(self) -> Expr {
        ok(self.context().neg(self))
    }
}

impl Neg for Expr {
    type Output = Expr;
    fn neg(self) -> Expr {
        -&self
    }
}

macro_rules! unary_funcs {
    ($($name:ident => $f:ident),* $(,)?) => {
        impl Expr {
            $(
                #[doc = concat!("`", stringify!($name), "(self)`")]
                pub fn $name(&self) -> Expr {
                    ok(self.context().func(Func::$f, std::slice::from_ref(self)))
                }
            )*
        }
    };
}

unary_funcs!(
    sin => Sin, cos => Cos, tan => Tan, asin => Asin, acos => Acos, atan => Atan,
    sinh => Sinh, cosh => Cosh, tanh => Tanh, exp => Exp, log => Log, abs => Abs,
);

impl Expr {
    /// `self ** e`. Panics on a context mismatch.
    pub fn pow(&self, e: &Expr) -> Expr {
        ok(self.context().pow(self, e))
    }

    /// `self ** n`.
    pub fn powi(&self, n: i64) -> Expr {
        self.pow(&self.context().integer(n))
    }

    pub fn sqrt(&self) -> Expr {
        ok(self.context().sqrt(self))
    }

    /// `atan2(self, x)`.
    pub fn atan2(&self, x: &Expr) -> Expr {
        ok(self.context().func(Func::Atan2, &[self.clone(), x.clone()]))
    }
}

#[cfg(test)]
#[path = "ops/tests.rs"]
mod tests;
