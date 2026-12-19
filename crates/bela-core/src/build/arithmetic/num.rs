//! SymPy's arithmetic on numbers and the extended values `oo`, `-oo`,
//! `nan` and `zoo`, as used for coefficients during construction.

use crate::expr::{Context, Expr, Node, Special};
use crate::number::{Integer, Number};

/// A number, or one of the values SymPy treats like a number during
/// construction. `Zoo` is not a SymPy `Number`, but it takes a coefficient's
/// place in `Add` and `Mul`.
#[derive(Clone, Debug, PartialEq)]
pub enum Coeff {
    Num(Number),
    Inf,
    NegInf,
    NaN,
    Zoo,
    /// An instance of a user subclass of SymPy's `Number` (PyTorch's
    /// `int_oo`): its arithmetic, value and comparisons are its own
    /// methods, called through the host (see `num_foreign.rs`). It holds
    /// whatever that arithmetic returned, which is such a number for any
    /// sensible class.
    Foreign(Expr),
}

impl Coeff {
    pub fn int(v: i64) -> Coeff {
        Coeff::Num(Number::int(v))
    }

    pub fn of(e: &Expr) -> Option<Coeff> {
        Some(match e.node() {
            Node::Number(n) => Coeff::Num(n.clone()),
            Node::Special(Special::Infinity) => Coeff::Inf,
            Node::Special(Special::NegativeInfinity) => Coeff::NegInf,
            Node::Special(Special::NaN) => Coeff::NaN,
            Node::Special(Special::ComplexInfinity) => Coeff::Zoo,
            Node::Opaque(c, _) if c.is_number_class() => Coeff::Foreign(e.clone()),
            _ => return None,
        })
    }

    /// The coefficient a host operation returned: a native value when it is
    /// one.
    pub fn from_host(e: Expr) -> Coeff {
        Coeff::of(&e).unwrap_or(Coeff::Foreign(e))
    }

    /// The result of an `f64` operation, as SymPy's `Float._new` builds it:
    /// a zero result is the exact integer 0.
    pub fn from_f64(v: f64) -> Coeff {
        if v.is_nan() {
            Coeff::NaN
        } else if v == f64::INFINITY {
            Coeff::Inf
        } else if v == f64::NEG_INFINITY {
            Coeff::NegInf
        } else if v == 0.0 {
            Coeff::int(0)
        } else {
            Coeff::Num(Number::float(v).expect("not NaN"))
        }
    }

    /// `Float._new(mpf, prec)`: zero is the integer 0, and NaN and the
    /// infinities are the singletons.
    pub fn from_mpf(m: bela_mp::Mpf, prec: i64) -> Coeff {
        if m.is_nan() {
            Coeff::NaN
        } else if m.is_inf() {
            Coeff::Inf
        } else if m.is_ninf() {
            Coeff::NegInf
        } else {
            Coeff::from_number(crate::number::float_new(m, prec))
        }
    }

    /// `self._as_mpf_op(prec)` for anything with `is_Number`.
    pub fn as_mpf_op(&self, prec: i64) -> (bela_mp::Mpf, i64) {
        match self {
            Coeff::Num(n) => n.as_mpf_op(prec),
            Coeff::Inf => (bela_mp::Mpf::inf(), prec),
            Coeff::NegInf => (bela_mp::Mpf::ninf(), prec),
            Coeff::NaN | Coeff::Zoo => (bela_mp::Mpf::nan(), prec),
            // `Number._as_mpf_op`: `_prec` is -1.
            Coeff::Foreign(e) => (super::num_foreign::as_mpf_val(e, prec), prec),
        }
    }

    /// The result of a Float operation: `None` is NaN.
    pub fn from_number(n: Option<Number>) -> Coeff {
        n.map_or(Coeff::NaN, Coeff::Num)
    }

    /// SymPy's `is_Number` (true for everything but `zoo`).
    pub fn is_number_class(&self) -> bool {
        !matches!(self, Coeff::Zoo)
    }

    pub fn is_rational(&self) -> bool {
        matches!(self, Coeff::Num(n) if n.is_exact())
    }

    pub fn is_integer(&self) -> bool {
        matches!(self, Coeff::Num(Number::Integer(_)))
    }

    pub fn is_float(&self) -> bool {
        matches!(self, Coeff::Num(Number::Float(_)))
    }

    /// Exact or floating-point zero.
    pub fn is_zero(&self) -> bool {
        match self {
            Coeff::Num(n) => n.is_zero(),
            Coeff::Foreign(e) => crate::assume::facts(e).zero() == Some(true),
            _ => false,
        }
    }

    pub fn is_exact_zero(&self) -> bool {
        matches!(self, Coeff::Num(Number::Integer(i)) if i.is_zero())
    }

    /// The exact integer 1 (SymPy's `is S.One`).
    pub fn is_one(&self) -> bool {
        matches!(self, Coeff::Num(n) if n.is_one())
    }

    pub fn is_minus_one(&self) -> bool {
        matches!(self, Coeff::Num(n) if n.is_minus_one())
    }

    pub fn is_finite(&self) -> Option<bool> {
        match self {
            Coeff::Num(_) => Some(true),
            Coeff::Inf | Coeff::NegInf | Coeff::Zoo => Some(false),
            Coeff::NaN => None,
            Coeff::Foreign(e) => crate::assume::facts(e).finite(),
        }
    }

    /// `is_extended_negative`.
    pub fn is_negative(&self) -> bool {
        match self {
            Coeff::Num(n) => n.is_negative(),
            Coeff::NegInf => true,
            Coeff::Foreign(e) => crate::assume::facts(e).extended_negative() == Some(true),
            _ => false,
        }
    }

    /// `is_extended_positive`.
    pub fn is_positive(&self) -> bool {
        match self {
            Coeff::Num(n) => n.is_positive(),
            Coeff::Inf => true,
            Coeff::Foreign(e) => crate::assume::facts(e).extended_positive() == Some(true),
            _ => false,
        }
    }

    pub fn as_number(&self) -> Option<&Number> {
        match self {
            Coeff::Num(n) => Some(n),
            _ => None,
        }
    }

    pub fn as_fraction(&self) -> Option<(Integer, Integer)> {
        self.as_number().and_then(Number::as_fraction)
    }

    pub fn to_f64(&self) -> f64 {
        match self {
            Coeff::Num(n) => n.to_f64(),
            Coeff::Inf => f64::INFINITY,
            Coeff::NegInf => f64::NEG_INFINITY,
            Coeff::NaN | Coeff::Zoo => f64::NAN,
            // `float(self)`: `mlib.to_float(self._as_mpf_val(53))`.
            Coeff::Foreign(e) => {
                bela_mp::mpf::to_float(&super::num_foreign::as_mpf_val(e, 53), bela_mp::Rnd::Down)
            }
        }
    }

    pub fn neg(&self) -> Coeff {
        match self {
            Coeff::Num(n) => Coeff::Num(n.neg()),
            Coeff::Inf => Coeff::NegInf,
            Coeff::NegInf => Coeff::Inf,
            Coeff::Foreign(e) => super::num_foreign::neg(e),
            c => c.clone(),
        }
    }

    pub fn add(&self, o: &Coeff) -> Coeff {
        use Coeff::*;
        if matches!(self, Foreign(_)) || matches!(o, Foreign(_)) {
            return super::num_foreign::op(self, o, crate::opaque::NumOp::Add);
        }
        match (self, o) {
            (NaN, _) | (_, NaN) => NaN,
            (Zoo, Zoo) | (Zoo, Inf | NegInf) | (Inf | NegInf, Zoo) => NaN,
            (Zoo, _) | (_, Zoo) => Zoo,
            (Inf, NegInf) | (NegInf, Inf) => NaN,
            (Inf, _) | (_, Inf) => Inf,
            (NegInf, _) | (_, NegInf) => NegInf,
            (Num(a), Num(b)) => Coeff::from_number(a.add(b)),
            (Foreign(_), _) | (_, Foreign(_)) => unreachable!("handled above"),
        }
    }

    pub fn mul(&self, o: &Coeff) -> Coeff {
        use Coeff::*;
        if matches!(self, Foreign(_)) || matches!(o, Foreign(_)) {
            return super::num_foreign::op(self, o, crate::opaque::NumOp::Mul);
        }
        match (self, o) {
            (NaN, _) | (_, NaN) => NaN,
            (Zoo, x) | (x, Zoo) => {
                if x.is_zero() {
                    NaN
                } else {
                    Zoo
                }
            }
            (inf @ (Inf | NegInf), x) | (x, inf @ (Inf | NegInf)) => {
                if x.is_zero() {
                    NaN
                } else if x.is_positive() == (*inf == Inf) {
                    Inf
                } else {
                    NegInf
                }
            }
            (Num(a), Num(b)) => Coeff::from_number(a.mul(b)),
            (Foreign(_), _) | (_, Foreign(_)) => unreachable!("handled above"),
        }
    }

    pub fn expr(&self, c: &Context) -> Expr {
        match self {
            Coeff::Num(n) => c.number(n.clone()),
            Coeff::Inf => c.special(Special::Infinity),
            Coeff::NegInf => c.special(Special::NegativeInfinity),
            Coeff::NaN => c.special(Special::NaN),
            Coeff::Zoo => c.special(Special::ComplexInfinity),
            Coeff::Foreign(e) => e.clone(),
        }
    }
}
