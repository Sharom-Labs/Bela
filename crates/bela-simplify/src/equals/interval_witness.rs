//! QR-local nonidentity proofs from outward-rounded exact rational rectangles.
//! An enclosure excluding zero proves nonidentity; overlap never proves zero.
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Node, Special};
use crate::hash::{ExprMap, ExprSet};
use crate::number::{Integer, Number};
#[allow(unused_imports)]
use crate::prelude::*;
use std::cmp::Ordering;

const MAX_BITS: usize = 512;

fn bits(n: &Integer) -> usize {
    match n {
        Integer::Small(n) => (64 - n.unsigned_abs().leading_zeros() as usize).max(1),
        Integer::Big(n) => usize::try_from(n.bits()).unwrap_or(usize::MAX),
    }
}
fn exact_fraction(n: &Number) -> Option<(Integer, Integer)> {
    if let Number::Float(f) = n {
        // Preflight the binary exponent BEFORE materializing the dyadic ratio.
        // A tiny/huge Float can carry an arbitrarily large exponent cheaply.
        let m = f.mpf();
        let exponent = m.exp.to_i64()?;
        if exponent.unsigned_abs() > MAX_BITS as u64 || m.bc > MAX_BITS as i64 {
            return None;
        }
        let exact = Number::from_big_rational(n.exact_value()?);
        exact.as_fraction()
    } else {
        n.as_fraction()
    }
}
fn bounded(n: &Number) -> bool {
    exact_fraction(n).is_some_and(|(a, b)| bits(&a).max(bits(&b)) <= MAX_BITS)
}
fn scale<const PREC: u32>() -> Integer {
    Integer::Small(2).pow(PREC)
}
fn rounded<const PREC: u32>(n: Number, up: bool) -> Option<Number> {
    if !bounded(&n) {
        return None;
    }
    let (a, b) = n.as_fraction()?;
    let (mut q, rem) = a.mul(&scale::<PREC>()).div_mod_floor(&b);
    if up && !rem.is_zero() {
        q = q.add(&Integer::ONE);
    }
    Number::rational(q, scale::<PREC>()).filter(bounded)
}

#[derive(Clone, Debug)]
struct Range<const PREC: u32> {
    lo: Number,
    hi: Number,
}
impl<const PREC: u32> Range<PREC> {
    fn exact(n: Number) -> Option<Self> {
        let (a, b) = exact_fraction(&n)?;
        let n = Number::rational(a, b)?;
        bounded(&n).then(|| Self {
            lo: n.clone(),
            hi: n,
        })
    }
    fn new(lo: Number, hi: Number) -> Option<Self> {
        Some(Self {
            lo: rounded::<PREC>(lo, false)?,
            hi: rounded::<PREC>(hi, true)?,
        })
    }
    fn zero() -> Self {
        Self::exact(Number::zero()).unwrap()
    }
    fn contains_zero(&self) -> bool {
        !self.lo.is_positive() && !self.hi.is_negative()
    }
    fn point(&self) -> Option<&Number> {
        (self.lo == self.hi).then_some(&self.lo)
    }
    fn neg(&self) -> Self {
        Self {
            lo: self.hi.neg(),
            hi: self.lo.neg(),
        }
    }
    fn add(&self, b: &Self) -> Option<Self> {
        Self::new(self.lo.add(&b.lo)?, self.hi.add(&b.hi)?)
    }
    fn sub(&self, b: &Self) -> Option<Self> {
        self.add(&b.neg())
    }
    fn mul(&self, b: &Self) -> Option<Self> {
        // Each endpoint is <=512 bits, so products allocate <=1024-bit
        // numerator/denominator intermediates before the next bound check.
        let mut products = [
            self.lo.mul(&b.lo)?,
            self.lo.mul(&b.hi)?,
            self.hi.mul(&b.lo)?,
            self.hi.mul(&b.hi)?,
        ];
        products.sort_by(Number::cmp_value);
        Self::new(products[0].clone(), products[3].clone())
    }
    fn square(&self) -> Option<Self> {
        let a = self.lo.mul(&self.lo)?;
        let b = self.hi.mul(&self.hi)?;
        let (lo, hi) = if a.cmp_value(&b) == Ordering::Greater {
            (b, a)
        } else {
            (a, b)
        };
        Self::new(
            if self.contains_zero() {
                Number::zero()
            } else {
                lo
            },
            hi,
        )
    }
    fn inverse(&self) -> Option<Self> {
        if self.contains_zero() {
            return None;
        }
        let minus_one = Integer::Small(-1);
        Self::new(
            self.hi.pow_integer(&minus_one)?,
            self.lo.pow_integer(&minus_one)?,
        )
    }
    fn sqrt(&self) -> Option<Self> {
        if self.lo.is_negative() {
            return None;
        }
        fn endpoint<const PREC: u32>(n: &Number, up: bool) -> Option<Number> {
            let (a, b) = n.as_fraction()?;
            let s = scale::<PREC>();
            // floor(sqrt(n)*s) = floor(sqrt(floor(n*s*s))).
            let (q, _) = a.mul(&s).mul(&s).div_mod_floor(&b);
            let (mut root, _) = q.nth_root(2);
            let lower = Number::rational(root.clone(), s.clone())?;
            if up && lower.mul(&lower)?.cmp_value(n) != Ordering::Equal {
                root = root.add(&Integer::ONE);
            }
            Number::rational(root, s).filter(bounded)
        }
        Some(Self {
            lo: endpoint::<PREC>(&self.lo, false)?,
            hi: endpoint::<PREC>(&self.hi, true)?,
        })
    }
}

#[derive(Clone, Debug)]
struct Rectangle<const PREC: u32> {
    re: Range<PREC>,
    im: Range<PREC>,
}
impl<const PREC: u32> Rectangle<PREC> {
    fn real(n: Number) -> Option<Self> {
        Some(Self {
            re: Range::exact(n)?,
            im: Range::zero(),
        })
    }
    fn zero() -> Self {
        Self::real(Number::zero()).unwrap()
    }
    fn one() -> Self {
        Self::real(Number::one()).unwrap()
    }
    fn contains_zero(&self) -> bool {
        self.re.contains_zero() && self.im.contains_zero()
    }
    fn point(&self) -> Option<&Number> {
        if !self.im.point().is_some_and(Number::is_zero) {
            return None;
        }
        self.re.point()
    }
    fn conjugate(&self) -> Self {
        Self {
            re: self.re.clone(),
            im: self.im.neg(),
        }
    }
    fn add(&self, b: &Self) -> Option<Self> {
        Some(Self {
            re: self.re.add(&b.re)?,
            im: self.im.add(&b.im)?,
        })
    }
    fn mul(&self, b: &Self) -> Option<Self> {
        Some(Self {
            re: self.re.mul(&b.re)?.sub(&self.im.mul(&b.im)?)?,
            im: self.re.mul(&b.im)?.add(&self.im.mul(&b.re)?)?,
        })
    }
    fn inverse(&self) -> Option<Self> {
        // A rectangle containing complex zero cannot certify definedness.
        if self.contains_zero() {
            return None;
        }
        let norm = self.re.square()?.add(&self.im.square()?)?.inverse()?;
        Some(Self {
            re: self.re.mul(&norm)?,
            im: self.im.neg().mul(&norm)?,
        })
    }
    fn pow(&self, n: i64) -> Option<Self> {
        if !(-16..=16).contains(&n) || (n <= 0 && self.contains_zero()) {
            return None;
        }
        let base = if n < 0 { self.inverse()? } else { self.clone() };
        (0..n.unsigned_abs()).try_fold(Self::one(), |v, _| v.mul(&base))
    }
    fn sqrt(&self) -> Option<Self> {
        if !self.im.point().is_some_and(Number::is_zero) {
            return None;
        }
        if !self.re.lo.is_negative() {
            Some(Self {
                re: self.re.sqrt()?,
                im: Range::zero(),
            })
        } else if !self.re.hi.is_positive() {
            // The principal square root of a negative real has positive
            // imaginary part; never use a real odd root on this branch.
            Some(Self {
                re: Range::zero(),
                im: self.re.neg().sqrt()?,
            })
        } else {
            None
        }
    }
    fn abs(&self) -> Option<Self> {
        Some(Self {
            re: self.re.square()?.add(&self.im.square()?)?.sqrt()?,
            im: Range::zero(),
        })
    }
}

#[cfg(test)]
#[path = "interval_witness/tests.rs"]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait EqualsIntervalWitnessContext {
    /// Bounded, one-sided certificate, used only before QR norm expansion.
    /// Every operation encloses the exact point value with rational endpoints;
    /// no floating arithmetic, guessed zero or inferred symbol ordering occurs.
    fn exact_interval_nonzero_witness(&self, root: &Expr) -> bool;
}

impl EqualsIntervalWitnessContext for crate::Context {
    fn exact_interval_nonzero_witness(&self, root: &Expr) -> bool {
        let mut seen = ExprSet::default();
        let mut stack = vec![(root.clone(), false)];
        let mut nodes = Vec::new();
        let mut symbols = Vec::new();
        let mut new_grammar = false;
        while let Some((e, ready)) = stack.pop() {
            if !ready {
                if !seen.insert(e.clone()) {
                    continue;
                }
                if seen.len() > 1024 || e.args().len() > 256 {
                    return false;
                }
                match e.node() {
                    Node::Number(n) if bounded(n) => {
                        new_grammar |= matches!(n, Number::Float(_));
                    }
                    Node::Special(Special::ImaginaryUnit) => {
                        new_grammar = true;
                    }
                    Node::Symbol(s)
                        if !s.is_wild()
                            && !s.is_wild_function()
                            && s.subclass().is_none()
                            && s.custom_assumptions().is_empty()
                            && ask(&e, Fact::Commutative) == Some(true) => {}
                    Node::Add(_) | Node::Mul(_) => (),
                    Node::Pow([_, n]) => {
                        new_grammar |= n.as_number().is_none()
                            || n.as_number()
                                .and_then(Number::as_fraction)
                                .is_some_and(|(_, d)| d == Integer::Small(2));
                    }
                    Node::Func(f, args)
                        if args.len() == 1
                            && (matches!(
                                f,
                                Func::Conjugate | Func::Abs | Func::Floor | Func::Ceiling
                            ) || super::rational_witness::exact_elementary(f)) =>
                    {
                        new_grammar |= super::rational_witness::exact_elementary(f);
                    }
                    _ => return false,
                }
                stack.push((e.clone(), true));
                for arg in e.args() {
                    stack.push((arg.clone(), false));
                }
            } else {
                if matches!(e.node(), Node::Symbol(_)) {
                    symbols.push(e.clone());
                }
                nodes.push(e);
            }
        }
        if symbols.is_empty() || !new_grammar {
            return false;
        }
        // Preserve every original coarse certificate and its fast path: finer
        // endpoints can exceed the bit cap even when coarse endpoints fit.
        // Retry uncertain/pole-straddling enclosures with tighter endpoints.
        // Both passes retain the same DAG, arity and endpoint-size bounds.
        self.interval_nonzero_at_precision::<32>(root, &nodes, &symbols)
            || self.interval_nonzero_at_precision::<64>(root, &nodes, &symbols)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait EqualsIntervalWitnessContextInternal {
    fn interval_nonzero_at_precision<const PREC: u32>(
        &self,
        root: &Expr,
        nodes: &[Expr],
        symbols: &[Expr],
    ) -> bool;
}

impl EqualsIntervalWitnessContextInternal for crate::Context {
    fn interval_nonzero_at_precision<const PREC: u32>(
        &self,
        root: &Expr,
        nodes: &[Expr],
        symbols: &[Expr],
    ) -> bool {
        for trial in [1i64, 2, 3, 5, -1, -2, -3, 0, 4] {
            let mut values: ExprMap<Rectangle<PREC>> = ExprMap::default();
            let mut valid = true;
            for (index, e) in symbols.iter().enumerate() {
                let Node::Symbol(symbol) = e.node() else {
                    unreachable!()
                };
                let value = trial + (index % 4) as i64;
                let choice = [value, -value].into_iter().find(|&n| {
                    let point = self.number(Number::int(n));
                    symbol
                        .assumptions()
                        .iter()
                        .all(|&(fact, expected)| ask(&point, fact) == Some(expected))
                });
                if let Some(n) = choice {
                    values.insert(e.clone(), Rectangle::real(Number::int(n)).unwrap());
                } else {
                    valid = false;
                    break;
                }
            }
            if !valid {
                continue;
            }
            for e in nodes {
                let result = match e.node() {
                    Node::Number(n) => Rectangle::real(n.clone()),
                    Node::Special(Special::ImaginaryUnit) => Some(Rectangle {
                        re: Range::zero(),
                        im: Range::exact(Number::one()).unwrap(),
                    }),
                    Node::Symbol(_) => values.get(e).cloned(),
                    Node::Add(args) => args
                        .iter()
                        .try_fold(Rectangle::zero(), |v, a| v.add(&values[a])),
                    Node::Mul(args) => args
                        .iter()
                        .try_fold(Rectangle::one(), |v, a| v.mul(&values[a])),
                    Node::Pow([b, n]) => values[n].point().and_then(|n| {
                        if let Some(power) = n.as_integer().and_then(Integer::to_i64) {
                            values[b].pow(power)
                        } else {
                            let (num, den) = n.as_fraction()?;
                            if den != Integer::Small(2) {
                                return None;
                            }
                            values[b].sqrt()?.pow(num.to_i64()?)
                        }
                    }),
                    Node::Func(Func::Conjugate, args) => Some(values[&args[0]].conjugate()),
                    Node::Func(Func::Abs, args) => values[&args[0]].abs(),
                    Node::Func(f, args) if super::rational_witness::exact_elementary(f) => values
                        [&args[0]]
                        .point()
                        .and_then(|n| super::rational_witness::exact_elementary_value(f, n))
                        .and_then(Rectangle::real),
                    Node::Func(f @ (Func::Floor | Func::Ceiling), args) => {
                        values[&args[0]].point().and_then(|n| {
                            self.func_(*f, vec![self.number(n.clone())])
                                .as_number()
                                .cloned()
                                .and_then(Rectangle::real)
                        })
                    }
                    _ => None,
                };
                if let Some(v) = result {
                    values.insert(e.clone(), v);
                } else {
                    valid = false;
                    break;
                }
            }
            if valid && values.get(root).is_some_and(|v| !v.contains_zero()) {
                return true;
            }
        }
        false
    }
}
