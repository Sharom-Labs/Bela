//! Exact finite-interval integration of arithmetic in affine Heaviside
//! functions. Their roots partition the interval into constant pieces: no
//! quadrature sample or assumption about the value at a jump is needed.

use num_rational::BigRational as Q;
use num_traits::One;

use super::*;

// Recognition is a bounded fast path, including on a DAG whose expanded
// tree is large. These limits are not restrictions on ordinary quadrature.
const NODES: usize = 48;
const SCALAR_BITS: i64 = 1024;

fn scalar(e: &Expr) -> Option<Q> {
    let (n, d) = match e.as_number()? {
        Number::Integer(n) => (n.to_big(), Int::one()),
        Number::Rational(r) => (r.numer().to_big(), r.denom().to_big()),
        Number::Float(f) => {
            let m = f.mpf();
            if is_inf_nan(m) || m.bc > SCALAR_BITS || m.exp.abs() > SCALAR_BITS {
                return None;
            }
            mp::to_rational(m).ok()?
        }
    };
    (n.bits().max(d.bits()) <= SCALAR_BITS as u64).then(|| Q::new(n, d))
}

// a*x + b, with exact arithmetic on the rationals represented by the
// stored numbers. No transformations across a nonlinear factor.
fn affine(e: &Expr, x: &Expr, left: &mut usize) -> Option<(Q, Q)> {
    *left = left.checked_sub(1)?;
    if e == x {
        return Some((Q::one(), Q::zero()));
    }
    match e.node() {
        Node::Add(args) => args.iter().try_fold((Q::zero(), Q::zero()), |(a, b), y| {
            let (c, d) = affine(y, x, left)?;
            Some((a + c, b + d))
        }),
        Node::Mul(args) => args.iter().try_fold((Q::zero(), Q::one()), |(a, b), y| {
            let (c, d) = affine(y, x, left)?;
            if !a.is_zero() && !c.is_zero() {
                return None;
            }
            Some((a * &d + &b * c, b * d))
        }),
        _ => Some((Q::zero(), scalar(e)?)),
    }
}

enum Step {
    Constant(Q),
    Jump { cut: Q, increasing: bool },
    Sum(Vec<Step>),
    Product(Vec<Step>),
}

impl Step {
    fn parse(e: &Expr, x: &Expr, left: &mut usize, cuts: &mut Vec<Q>) -> Option<Self> {
        *left = left.checked_sub(1)?;
        match e.node() {
            Node::Func(Func::Heaviside, args) => {
                let arg = match &**args {
                    [arg] => arg,
                    [arg, at_zero] => {
                        scalar(at_zero)?;
                        arg
                    }
                    _ => return None,
                };
                let (slope, offset) = affine(arg, x, left)?;
                if slope.is_zero() {
                    return None;
                }
                let increasing = slope.is_positive();
                let cut = -offset / slope;
                cuts.push(cut.clone());
                Some(Self::Jump { cut, increasing })
            }
            Node::Add(args) | Node::Mul(args) => {
                let parts = args
                    .iter()
                    .map(|e| Self::parse(e, x, left, cuts))
                    .collect::<Option<_>>()?;
                if matches!(e.node(), Node::Add(_)) {
                    Some(Self::Sum(parts))
                } else {
                    Some(Self::Product(parts))
                }
            }
            _ => Some(Self::Constant(scalar(e)?)),
        }
    }

    // `a` is the left endpoint of an open piece: all jump points are
    // boundaries, so its interior is to the right of precisely the cuts <= a.
    fn right_of(&self, a: &Q) -> Q {
        match self {
            Self::Constant(c) => c.clone(),
            Self::Jump { cut, increasing } => {
                if (cut <= a) == *increasing {
                    Q::one()
                } else {
                    Q::zero()
                }
            }
            Self::Sum(xs) => xs.iter().map(|x| x.right_of(a)).sum(),
            Self::Product(xs) => xs.iter().map(|x| x.right_of(a)).product(),
        }
    }
}

impl Evaluator<'_> {
    pub(super) fn step_integral(self, integral: &Expr) -> Option<Expr> {
        let [func, limit] = integral.args() else {
            return None;
        };
        let [x, lo, hi] = limit.args() else {
            return None;
        };
        // Do not reinterpret a foreign symbol or a numeric class hook.
        let Node::Symbol(s) = x.node() else {
            return None;
        };
        if s.subclass().is_some() || s.is_wild() || s.is_wild_function() {
            return None;
        }
        let mut budget = NODES;
        let mut cuts = Vec::new();
        let step = Step::parse(func, x, &mut budget, &mut cuts)?;
        if cuts.is_empty() {
            return None;
        }
        let (lo, hi) = (scalar(lo)?, scalar(hi)?);
        let (lo, hi, reversed) = if lo <= hi {
            (lo, hi, false)
        } else {
            (hi, lo, true)
        };
        cuts.retain(|c| &lo < c && c < &hi);
        cuts.push(lo);
        cuts.push(hi);
        cuts.sort_unstable();
        cuts.dedup();
        let area: Q = cuts
            .windows(2)
            .map(|w| (&w[1] - &w[0]) * step.right_of(&w[0]))
            .sum();
        let area = if reversed { -area } else { area };
        self.rational(area.numer().clone(), area.denom().clone())
            .ok()
    }
}
