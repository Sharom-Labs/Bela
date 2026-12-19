//! Small builders and tests shared by the special functions and the polar
//! functions, named after the Python expressions they stand for.

use crate::expr::{Context, Expr, Func, Node, Special};
use crate::number::{Integer, Number};

/// `e is S.<s>`.
pub fn is_sp(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

pub fn is_nan(e: &Expr) -> bool {
    is_sp(e, Special::NaN)
}

pub fn is_oo(e: &Expr) -> bool {
    is_sp(e, Special::Infinity)
}

pub fn is_neg_oo(e: &Expr) -> bool {
    is_sp(e, Special::NegativeInfinity)
}

/// `e is S.Zero` (the exact integer).
pub fn is_int_zero(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if i.is_zero())
}

/// `e is S.One`.
pub fn is_int_one(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if *i == Integer::ONE)
}

/// `e is S.NegativeOne`.
pub fn is_int(e: &Expr, n: i64) -> bool {
    matches!(e.as_number(), Some(Number::Integer(i)) if *i == Integer::Small(n))
}

/// `e is S.Half`.
pub fn is_half(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Rational(r))
        if *r.numer() == Integer::ONE && *r.denom() == Integer::Small(2))
}

/// `e.is_Integer`: the integer, if `e` is one.
pub fn as_int(e: &Expr) -> Option<i64> {
    match e.as_number() {
        Some(Number::Integer(i)) => i.to_i64(),
        _ => None,
    }
}

/// `e.is_Integer`.
pub fn is_integer_lit(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(_)))
}

/// `e.is_Rational` (integers included).
pub fn is_rational_lit(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// `e.is_Number`.
pub fn is_number_class(e: &Expr) -> bool {
    crate::build::numeric_construction::is_number_class(e)
}

/// `isinstance(e, f)`: the arguments of `e` when it is an `f`.
pub fn func_args(e: &Expr, f: Func) -> Option<&[Expr]> {
    match e.node() {
        Node::Func(g, a) if *g == f => Some(a),
        _ => None,
    }
}

impl Context {
    pub fn sf1(&self, f: Func, x: &Expr) -> Expr {
        self.func_(f, vec![x.clone()])
    }

    pub fn sf2(&self, f: Func, x: &Expr, y: &Expr) -> Expr {
        self.func_(f, vec![x.clone(), y.clone()])
    }

    pub fn sfn(&self, f: Func, a: &[Expr]) -> Expr {
        self.func_(f, a.to_vec())
    }

    pub fn pi_(&self) -> Expr {
        self.special(Special::Pi)
    }

    pub fn i_unit(&self) -> Expr {
        self.imaginary_unit()
    }

    /// `sqrt(pi)`.
    pub fn sqrt_pi(&self) -> Expr {
        self.pow_(&self.pi_(), &self.half())
    }

    /// `sqrt(x)`.
    pub fn sqrt1(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.half())
    }

    /// `x**2`.
    pub fn sqr(&self, x: &Expr) -> Expr {
        self.pow_(x, &self.int(2))
    }

    /// `a*b`.
    pub fn m2(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }

    /// `a + b`.
    pub fn a2(&self, a: &Expr, b: &Expr) -> Expr {
        self.add2_(a, b)
    }

    /// `p/q` as a Rational.
    pub fn ratq(&self, p: i64, q: i64) -> Expr {
        self.rat(Integer::Small(p), Integer::Small(q))
    }

    /// `I*pi`.
    pub fn i_pi(&self) -> Expr {
        self.m2(&self.i_unit(), &self.pi_())
    }

    /// `exp(x)`.
    pub fn exp1(&self, x: &Expr) -> Expr {
        self.sf1(Func::Exp, x)
    }

    /// `log(x)`.
    pub fn log1(&self, x: &Expr) -> Expr {
        self.sf1(Func::Log, x)
    }

    /// `factorial(n)` of a small integer.
    pub fn fact_int(&self, n: i64) -> Expr {
        self.big(bela_ntheory::combinatorial::gamma::int_factorial(n as u64))
    }

    /// `Tuple(*args)`.
    pub fn tup(&self, args: Vec<Expr>) -> Expr {
        self.tuple_(args)
    }

    /// `TupleArg(*args)`.
    pub(crate) fn tuple_arg(&self, args: Vec<Expr>) -> Expr {
        self.intern(Node::Compound(crate::expr::Compound::TupleArg, args.into()))
    }

    /// `x.is_extended_real and x.is_infinite`, as Python's `and`.
    pub fn is_real_infinite(&self, x: &Expr) -> bool {
        let f = crate::assume::facts(x);
        f.extended_real() == Some(true) && f.infinite() == Some(true)
    }
}

impl Context {
    /// `Heaviside(arg)` (with `H0 = 1/2`) when it evaluates.
    /// `Heaviside(arg)` (with `H0 = 1/2`).
    pub(crate) fn heaviside(&self, arg: &Expr) -> Option<Expr> {
        Some(self.func_(Func::Heaviside, vec![arg.clone(), self.half()]))
    }
}
