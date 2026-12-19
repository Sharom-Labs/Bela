//! Bounded exact polynomial arithmetic over QQ and a single quadratic extension.
use crate::{
    CompletenessCertificate as Cert,
    solutions::{bounded, rational},
};
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};
use bela_core::{Expr, Node, Special};

#[derive(Clone, PartialEq, Eq)]
struct F(Q, Q);
impl F {
    fn q(q: Q) -> Self {
        Self(q, Q::zero())
    }
    fn zero() -> Self {
        Self::q(Q::zero())
    }
    fn is_zero(&self) -> bool {
        self.0.is_zero() && self.1.is_zero()
    }
    fn add(&self, b: &Self) -> Option<Self> {
        Some(Self(
            bounded(&self.0 + &b.0).ok()?,
            bounded(&self.1 + &b.1).ok()?,
        ))
    }
    fn neg(&self) -> Self {
        Self(-&self.0, -&self.1)
    }
    fn mul(&self, b: &Self, d: &Q) -> Option<Self> {
        Some(Self(
            bounded(&self.0 * &b.0 + &self.1 * &b.1 * d).ok()?,
            bounded(&self.0 * &b.1 + &self.1 * &b.0).ok()?,
        ))
    }
    fn div(&self, b: &Self, d: &Q) -> Option<Self> {
        let norm = bounded(&b.0 * &b.0 - &b.1 * &b.1 * d).ok()?;
        if norm.is_zero() {
            return None;
        }
        self.mul(
            &Self(bounded(&b.0 / &norm).ok()?, bounded(-&b.1 / &norm).ok()?),
            d,
        )
    }
    fn negative(&self, d: &Q) -> Option<bool> {
        if self.1.is_zero() {
            return Some(self.0.is_negative());
        }
        if !d.is_positive() {
            return None;
        }
        if self.0.is_zero() || self.0.is_negative() == self.1.is_negative() {
            return Some(self.1.is_negative());
        }
        Some(if &self.0 * &self.0 > &self.1 * &self.1 * d {
            self.0.is_negative()
        } else {
            self.1.is_negative()
        })
    }
}

type Poly = Vec<F>;
fn trim(p: &mut Poly) {
    while p.last().is_some_and(F::is_zero) {
        p.pop();
    }
}
fn plus(mut a: Poly, b: Poly) -> Option<Poly> {
    a.resize(a.len().max(b.len()), F::zero());
    for (i, v) in b.iter().enumerate() {
        a[i] = a[i].add(v)?;
    }
    trim(&mut a);
    Some(a)
}
fn times(a: &Poly, b: &Poly, d: &Q, fuel: &mut usize) -> Option<Poly> {
    if a.is_empty() || b.is_empty() {
        return Some(vec![]);
    }
    let n = a.len() + b.len() - 1;
    if n > 17 {
        return None;
    }
    *fuel = fuel.checked_sub(a.len() * b.len())?;
    let mut p = vec![F::zero(); n];
    for (i, c) in a.iter().enumerate() {
        for (j, v) in b.iter().enumerate() {
            p[i + j] = p[i + j].add(&c.mul(v, d)?)?;
        }
    }
    trim(&mut p);
    Some(p)
}
fn sqrt_q(q: &Q) -> Option<Q> {
    if q.is_negative() {
        return None;
    }
    let n = q.numer().sqrt();
    let d = q.denom().sqrt();
    (&n * &n == *q.numer() && &d * &d == *q.denom()).then(|| Q::new(n, d))
}
fn generator(e: &Expr) -> Option<Q> {
    match e.node() {
        Node::Special(Special::ImaginaryUnit) => Some(-Q::one()),
        Node::Pow([b, n]) if rational(n)? == Q::new(1.into(), 2.into()) => {
            bounded(rational(b)?).ok()
        }
        _ => None,
    }
}
fn pick(e: &Expr, fuel: &mut usize, depth: usize) -> Option<Option<Q>> {
    if depth > 40 {
        return None;
    }
    *fuel = fuel.checked_sub(1)?;
    if let Some(q) = generator(e)
        && sqrt_q(&q).is_none()
    {
        return Some(Some(q));
    }
    for child in e.args() {
        if let Some(d) = pick(child, fuel, depth + 1)? {
            return Some(Some(d));
        }
    }
    Some(None)
}
fn parse(e: &Expr, x: Option<&Expr>, d: &Q, fuel: &mut usize, depth: usize) -> Option<Poly> {
    if depth > 40 {
        return None;
    }
    *fuel = fuel.checked_sub(1)?;
    if x == Some(e) {
        return Some(vec![F::zero(), F::q(Q::one())]);
    }
    if let Some(q) = rational(e) {
        return Some(if q.is_zero() {
            vec![]
        } else {
            vec![F::q(bounded(q).ok()?)]
        });
    }
    if let Some(q) = generator(e) {
        if let Some(r) = sqrt_q(&q) {
            return Some(if r.is_zero() { vec![] } else { vec![F::q(r)] });
        }
        return Some(vec![F(Q::zero(), sqrt_q(&bounded(q / d).ok()?)?)]);
    }
    Some(match e.node() {
        Node::Add(a) => {
            let mut p = vec![];
            for v in a.iter() {
                p = plus(p, parse(v, x, d, fuel, depth + 1)?)?;
            }
            p
        }
        Node::Mul(a) => {
            let mut p = vec![F::q(Q::one())];
            for v in a.iter() {
                p = times(&p, &parse(v, x, d, fuel, depth + 1)?, d, fuel)?;
            }
            p
        }
        Node::Pow([b, p]) => {
            let n = rational(p)?;
            if !n.is_integer() {
                return None;
            }
            let n = n.to_integer().to_string().parse::<i32>().ok()?;
            if !(-16..=16).contains(&n) {
                return None;
            }
            let mut b = parse(b, x, d, fuel, depth + 1)?;
            if n == 0 && b.len() != 1 {
                return None;
            }
            if n < 0 {
                if b.len() != 1 {
                    return None;
                }
                b[0] = F::q(Q::one()).div(&b[0], d)?;
            }
            let mut acc = vec![F::q(Q::one())];
            for _ in 0..n.unsigned_abs() {
                acc = times(&acc, &b, d, fuel)?;
            }
            acc
        }
        _ => return None,
    })
}
fn eval(p: &Poly, x: &F, d: &Q) -> Option<F> {
    p.iter()
        .rev()
        .try_fold(F::zero(), |a, c| a.mul(x, d)?.add(c))
}
fn sturm(mut a: Poly, d: &Q) -> Option<Vec<Poly>> {
    let mut b = a
        .iter()
        .enumerate()
        .skip(1)
        .map(|(i, c)| c.mul(&F::q(Q::from_integer(i.into())), d))
        .collect::<Option<Poly>>()?;
    let mut sequence = vec![];
    loop {
        sequence.push(a.clone());
        if b.is_empty() {
            return Some(sequence);
        }
        while a.len() >= b.len() {
            let shift = a.len() - b.len();
            let scale = a.last()?.div(b.last()?, d)?;
            for (i, c) in b.iter().enumerate() {
                a[shift + i] = a[shift + i].add(&scale.mul(c, d)?.neg())?;
            }
            trim(&mut a);
        }
        for c in &mut a {
            *c = c.neg();
        }
        (a, b) = (b, a);
    }
}
fn count(s: &[Poly], at: Option<&Q>, minus: bool, d: &Q) -> Option<usize> {
    let mut prev = None;
    let mut changes = 0;
    for p in s {
        let sign = if let Some(at) = at {
            let v = eval(p, &F::q(at.clone()), d)?;
            if v.is_zero() {
                continue;
            }
            v.negative(d)?
        } else {
            p.last()?.negative(d)? ^ (minus && p.len() % 2 == 0)
        };
        changes += usize::from(prev.is_some_and(|v| v != sign));
        prev = Some(sign);
    }
    Some(changes)
}
fn isolate(p: Poly, roots: &[F], d: &Q) -> Option<Cert> {
    let degree = p.len() - 1;
    let s = sturm(p, d)?;
    let total = count(&s, None, true, d)?.checked_sub(count(&s, None, false, d)?)?;
    if total != roots.len() {
        return None;
    }
    let mut intervals = vec![];
    for root in roots {
        let mut size = Q::one();
        for _ in 0..64 {
            let left = root.add(&F::q(size.clone()))?;
            if left.is_zero() || left.negative(d)? || !root.add(&F::q(-&size))?.negative(d)? {
                size += size.clone();
            } else {
                break;
            }
        }
        let (mut lo, mut hi) = (-&size, size);
        let mut found = false;
        for _ in 0..128 {
            let left = root.add(&F::q(-&lo))?;
            let right = root.add(&F::q(-&hi))?;
            if left.is_zero() || left.negative(d)? || !right.negative(d)? {
                return None;
            }
            if !eval(&s[0], &F::q(lo.clone()), d)?.is_zero()
                && !eval(&s[0], &F::q(hi.clone()), d)?.is_zero()
                && count(&s, Some(&lo), false, d)? == 1 + count(&s, Some(&hi), false, d)?
            {
                intervals.push((lo.to_string(), hi.to_string()));
                found = true;
                break;
            }
            let mid = (&lo + &hi) / Q::from_integer(2.into());
            let diff = root.add(&F::q(-&mid))?;
            if diff.is_zero() {
                lo = (&lo + &mid) / Q::from_integer(2.into());
                hi = (&hi + &mid) / Q::from_integer(2.into());
            } else if diff.negative(d)? {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if !found {
            return None;
        }
    }
    Some(Cert::RealSturm {
        degree,
        distinct_roots: total,
        intervals,
    })
}

/// `None` multiplicities mean a set claim. For complex sets count every
/// factor removed; for real sets prove inclusion and equality of distinct counts.
pub(crate) fn certify(
    e: &Expr,
    x: &Expr,
    roots: &[(&Expr, Option<u32>)],
    real: bool,
) -> Option<Cert> {
    if roots.len() > 16 || !e.same_context(x) || roots.iter().any(|(r, _)| !r.same_context(x)) {
        return None;
    }
    let mut fuel = 8192;
    let mut d = pick(e, &mut fuel, 0)?;
    for (r, _) in roots {
        if d.is_none() {
            d = pick(r, &mut fuel, 0)?;
        }
    }
    let d = d?; // QQ uses the existing rational verifier.
    if real && !d.is_positive() {
        return None;
    }
    let mut p = parse(e, Some(x), &d, &mut fuel, 0)?;
    let degree = p.len().checked_sub(1)?;
    let mut seen = vec![];
    for (r, n) in roots {
        let root = match parse(r, None, &d, &mut fuel, 0)?.as_slice() {
            [] => F::zero(),
            [v] => v.clone(),
            _ => return None,
        };
        if seen.contains(&root) {
            return None;
        }
        if !eval(&p, &root, &d)?.is_zero() || p.len() < 2 {
            return None;
        }
        seen.push(root.clone());
        if real {
            continue;
        }
        let mut removed = 0;
        while p.len() > 1 && n.is_none_or(|m| removed < m) && eval(&p, &root, &d)?.is_zero() {
            let mut q = vec![F::zero(); p.len() - 1];
            let mut acc = F::zero();
            for (coef, out) in p.iter().skip(1).rev().zip(q.iter_mut().rev()) {
                acc = coef.add(&acc.mul(&root, &d)?)?;
                *out = acc.clone();
            }
            p = q;
            removed += 1;
        }
        if n.is_some_and(|m| removed != m) {
            return None;
        }
    }
    if real {
        return isolate(p, &seen, &d);
    }
    (p.len() == 1).then_some(Cert::PolynomialDegree {
        degree,
        multiplicity: degree,
    })
}

#[cfg(test)]
#[path = "algebraic/tests.rs"]
mod tests;
