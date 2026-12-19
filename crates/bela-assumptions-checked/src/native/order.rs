//! Finite-real order calculus. Replay receives only proved affine leaves and
//! rational interval endpoints; it never calls the optimizer.
use super::affine::{self, Comparison, Relation};
use super::exp_order::{Admission, Form, exact};
use super::{
    Certificate, Linear, Q, Trace, bounded, check_linear, linear, rational, validate_linear,
};
use bela_core::{Expr, Func, Node};

type Sum = Vec<(usize, Q)>;
type Interval = (Q, Q);

#[derive(Clone, Debug, PartialEq, Eq)]
enum Term {
    Affine(Form),
    Neg(Box<Term>),
    Add(Vec<Term>),
    Mul(Vec<Term>),
    Pow(Box<Term>, i32),
    RationalPow(Box<Term>, Q),
    Sqrt(Box<Term>),
    Log(Box<Term>),
    Exp(Box<Term>),
    Abs(Box<Term>),
    Min(Vec<Term>),
    Max(Vec<Term>),
}
use Term::*;

fn term<'a>(
    e: &'a Expr,
    admit: &mut Admission<'a>,
    fuel: &mut usize,
    depth: usize,
) -> Option<Term> {
    *fuel = fuel.checked_sub(1)?;
    if depth > 12 {
        return None;
    }
    // Recognize the largest affine subform first to preserve correlations.
    let checkpoint = (admit.remaining, admit.binders.len());
    if let Some(form) = admit.form(e) {
        return Some(Affine(form));
    }
    admit.binders.truncate(checkpoint.1);
    // Failed affine attempts are charged to the separate tree budget rather
    // than repeatedly charging the descendants of long nonlinear sums.
    admit.remaining = checkpoint.0;
    let child = |e, admit: &mut Admission<'a>, fuel: &mut usize| term(e, admit, fuel, depth + 1);
    let args = |xs: &'a [Expr], admit: &mut Admission<'a>, fuel: &mut usize| -> Option<Vec<Term>> {
        if xs.is_empty() || xs.len() > 12 {
            return None;
        }
        xs.iter().map(|x| child(x, admit, fuel)).collect()
    };
    Some(match e.node() {
        Node::Add(xs) => Add(args(xs, admit, fuel)?),
        Node::Mul(xs) => Mul(args(xs, admit, fuel)?),
        Node::Pow([base, expo]) => {
            let power = exact(expo)?;
            let base = Box::new(child(base, admit, fuel)?);
            if power == rational(1) / rational(2) {
                Sqrt(base)
            } else {
                if power.is_integer() {
                    let p = (-12..=12).find(|&i| power == rational(i.into()))?;
                    Pow(base, p)
                } else {
                    RationalPow(base, power)
                }
            }
        }
        Node::Func(Func::Min, xs) => Min(args(xs, admit, fuel)?),
        Node::Func(Func::Max, xs) => Max(args(xs, admit, fuel)?),
        Node::Func(f, xs) => {
            let [x] = xs.as_ref() else {
                return None;
            };
            let v = Box::new(child(x, admit, fuel)?);
            match f {
                Func::Log => Log(v),
                Func::Exp => Exp(v),
                Func::Abs => Abs(v),
                _ => return None,
            }
        }
        _ => return None,
    })
}

impl Term {
    fn truncate(&mut self, n: usize) {
        match self {
            Affine(f) => f.0.truncate(n),
            Neg(a) | Pow(a, _) | RationalPow(a, _) | Sqrt(a) | Log(a) | Exp(a) | Abs(a) => {
                a.truncate(n)
            }
            Add(xs) | Mul(xs) | Min(xs) | Max(xs) => xs.iter_mut().for_each(|a| a.truncate(n)),
        }
    }
    fn valid(&self, n: usize, depth: usize, fuel: &mut usize) -> bool {
        if depth > 12 || *fuel == 0 {
            return false;
        }
        *fuel -= 1;
        let mut child = |x: &Self| x.valid(n, depth + 1, fuel);
        match self {
            Affine(f) => f.0.len() == n && f.0.iter().chain([&f.1]).all(bounded),
            Add(xs) | Mul(xs) | Min(xs) | Max(xs) => {
                !xs.is_empty() && xs.len() <= 12 && xs.iter().all(child)
            }
            Pow(a, p) => (-12..=12).contains(p) && child(a),
            RationalPow(a, p) => bounded(p) && !p.is_integer() && child(a),
            Neg(a) | Sqrt(a) | Log(a) | Exp(a) | Abs(a) => child(a),
        }
    }
    fn affine(&self) -> Option<Form> {
        match self {
            Affine(f) => Some(f.clone()),
            Neg(a) => {
                let Form(cs, c) = a.affine()?;
                Some(Form(cs.into_iter().map(|q| -q).collect(), -c))
            }
            _ => None,
        }
    }
    fn constant(&self) -> Option<Q> {
        let Form(cs, c) = self.affine()?;
        cs.iter().all(|v| *v == rational(0)).then_some(c)
    }
}

#[derive(Clone, Debug)]
struct Bound {
    form: Form,
    interval: Interval,
    lower: Sum,
    upper: Sum,
}

#[derive(Clone, Debug)]
pub(super) struct Proof {
    rows: Vec<Linear>,
    model: Vec<Q>,
    left: Term,
    right: Term,
    relation: Relation,
    truth: bool,
    leaves: Vec<(Linear, Sum)>,
    bounds: Vec<Bound>,
}

trait Leaves {
    fn linear(&mut self, row: Linear) -> bool;
    fn bounds(&mut self, form: &Form) -> Option<Interval>;
}

struct Search<'a> {
    rows: &'a [Linear],
    leaves: Vec<(Linear, Option<Sum>)>,
    bounds: Vec<(Form, Option<Bound>)>,
}

fn constant(n: usize, q: Q) -> Term {
    Affine(Form(vec![rational(0); n], q))
}

impl Leaves for Search<'_> {
    fn linear(&mut self, row: Linear) -> bool {
        if let Some((_, sum)) = self.leaves.iter().find(|(known, _)| *known == row) {
            return sum.is_some();
        }
        if self.leaves.len() >= 128 {
            return false;
        }
        let sum = linear::prove(self.rows, &row).filter(|sum| check_linear(self.rows, &row, sum));
        let found = sum.is_some();
        self.leaves.push((row, sum));
        found
    }
    fn bounds(&mut self, form: &Form) -> Option<Interval> {
        if let Some((_, value)) = self.bounds.iter().find(|(known, _)| known == form) {
            return value.as_ref().map(|b| b.interval.clone());
        }
        if self.bounds.len() >= 32 {
            return None;
        }
        let bound = (|| {
            let interval = linear::endpoints(self.rows, form)?;
            let (low, high) = bound_rows(form, &interval);
            let lower = linear::prove(self.rows, &low)?;
            let upper = linear::prove(self.rows, &high)?;
            if !check_linear(self.rows, &low, &lower) || !check_linear(self.rows, &high, &upper) {
                return None;
            }
            Some(Bound {
                form: form.clone(),
                interval,
                lower,
                upper,
            })
        })();
        let result = bound.as_ref().map(|b| b.interval.clone());
        self.bounds.push((form.clone(), bound));
        result
    }
}

fn bound_rows(f: &Form, (lo, hi): &Interval) -> (Linear, Linear) {
    let c = |q: &Q| Form(vec![rational(0); f.0.len()], q.clone());
    (c(lo).compare(f, false), f.compare(&c(hi), false))
}

impl Leaves for &Proof {
    fn linear(&mut self, row: Linear) -> bool {
        self.leaves.iter().any(|(r, _)| *r == row)
    }
    fn bounds(&mut self, form: &Form) -> Option<Interval> {
        self.bounds
            .iter()
            .find(|b| b.form == *form)
            .map(|b| b.interval.clone())
    }
}

impl Proof {
    pub(super) fn replay(&self) -> Option<bool> {
        let shape = |r: &Linear| {
            r.coefficients.len() == self.model.len()
                && r.coefficients.iter().chain([&r.constant]).all(bounded)
        };
        let dummy = Linear {
            coefficients: vec![rational(0); self.model.len()],
            constant: rational(0),
            strict: false,
        };
        validate_linear(&self.rows, &dummy, &self.model)?;
        let mut nodes = 96;
        if !self.left.valid(self.model.len(), 0, &mut nodes)
            || !self.right.valid(self.model.len(), 0, &mut nodes)
        {
            return None;
        }
        if self.leaves.len() > 128 || self.bounds.len() > 32 {
            return None;
        }
        for (row, sum) in &self.leaves {
            if !shape(row) || !check_linear(&self.rows, row, sum) {
                return None;
            }
        }
        for b in &self.bounds {
            let (lo, hi) = bound_rows(&b.form, &b.interval);
            if b.interval.0 > b.interval.1
                || !shape(&lo)
                || !shape(&hi)
                || !check_linear(&self.rows, &lo, &b.lower)
                || !check_linear(&self.rows, &hi, &b.upper)
            {
                return None;
            }
        }
        let mut engine = Calculus {
            leaves: self,
            n: self.model.len(),
            fuel: 1024,
        };
        engine
            .claim(&self.left, &self.right, self.relation, self.truth)
            .then_some(self.truth)
    }
}

struct Calculus<L> {
    leaves: L,
    n: usize,
    fuel: usize,
}

impl<L: Leaves> Calculus<L> {
    fn c(&self, n: i64) -> Term {
        constant(self.n, rational(n))
    }
    fn claim(&mut self, a: &Term, b: &Term, relation: Relation, truth: bool) -> bool {
        if !self.defined(a) || !self.defined(b) {
            return false;
        }
        match (relation, truth) {
            (Relation::Lt, true) => self.le(a, b, true, 0),
            (Relation::Le, true) => self.le(a, b, false, 0),
            (Relation::Lt, false) => self.le(b, a, false, 0),
            (Relation::Le, false) => self.le(b, a, true, 0),
            (Relation::Eq, true) | (Relation::Ne, false) => {
                self.le(a, b, false, 0) && self.le(b, a, false, 0)
            }
            (Relation::Ne, true) | (Relation::Eq, false) => {
                self.le(a, b, true, 0) || self.le(b, a, true, 0)
            }
        }
    }
    fn defined(&mut self, t: &Term) -> bool {
        let z = self.c(0);
        match t {
            Affine(_) => true,
            Neg(a) | Abs(a) | Exp(a) => self.defined(a),
            Add(xs) | Mul(xs) | Min(xs) | Max(xs) => xs.iter().all(|x| self.defined(x)),
            Sqrt(a) => self.defined(a) && self.le(&z, a, false, 0),
            Log(a) => self.defined(a) && self.le(&z, a, true, 0),
            RationalPow(a, p) => self.defined(a) && self.le(&z, a, *p < rational(0), 0),
            Pow(a, p) => {
                self.defined(a) && (*p > 0 || self.le(&z, a, true, 0) || self.le(a, &z, true, 0))
            }
        }
    }

    fn le(&mut self, a: &Term, b: &Term, strict: bool, depth: usize) -> bool {
        if self.fuel == 0 || depth > 18 {
            return false;
        }
        self.fuel -= 1;
        let d = depth + 1;
        if !strict && a == b {
            return true;
        }
        if let (Some(a), Some(b)) = (a.affine(), b.affine()) {
            if a.0 == b.0 {
                return a.1 < b.1 || (!strict && a.1 == b.1);
            }
            return self.leaves.linear(a.compare(&b, strict));
        }
        let z = self.c(0);
        let one = self.c(1);
        let neg = |x: &Term| Neg(Box::new(x.clone()));
        match (a, b) {
            (Sqrt(x), _) if matches!(x.as_ref(), Pow(_, 2)) => {
                let Pow(base, _) = x.as_ref() else {
                    unreachable!()
                };
                return self.le(&Abs(base.clone()), b, strict, d);
            }
            (_, Sqrt(y)) if matches!(y.as_ref(), Pow(_, 2)) => {
                let Pow(base, _) = y.as_ref() else {
                    unreachable!()
                };
                return self.le(a, &Abs(base.clone()), strict, d);
            }
            (_, Abs(_))
                if a.constant()
                    .is_some_and(|q| q < rational(0) || (!strict && q == rational(0))) =>
            {
                return true;
            }
            (Abs(x), _) => return self.le(&Max(vec![*x.clone(), neg(x)]), b, strict, d),
            (_, Abs(y)) => return self.le(a, &Max(vec![*y.clone(), neg(y)]), strict, d),
            (Max(xs), _) => return xs.iter().all(|x| self.le(x, b, strict, d)),
            (_, Min(ys)) => return ys.iter().all(|y| self.le(a, y, strict, d)),
            (Min(xs), _) if xs.iter().any(|x| self.le(x, b, strict, d)) => return true,
            (_, Max(ys)) if ys.iter().any(|y| self.le(a, y, strict, d)) => return true,
            (Sqrt(x), Sqrt(y)) | (Log(x), Log(y)) | (Exp(x), Exp(y)) => {
                return self.le(x, y, strict, d);
            }
            (Log(x), _) if b.constant() == Some(rational(0)) => return self.le(x, &one, strict, d),
            (_, Log(y)) if a.constant() == Some(rational(0)) => return self.le(&one, y, strict, d),
            (Exp(x), _) if b.constant() == Some(rational(1)) => return self.le(x, &z, strict, d),
            (_, Exp(y)) if a.constant() == Some(rational(1)) => return self.le(&z, y, strict, d),
            (_, Exp(_)) if a.constant().is_some_and(|q| q <= rational(0)) => return true,
            (Sqrt(x), _) => {
                if let Some(q) = b.constant() {
                    return q >= rational(0) && self.le(x, &constant(self.n, &q * &q), strict, d);
                }
            }
            (_, Sqrt(y)) => {
                if let Some(q) = a.constant() {
                    return q < rational(0) || self.le(&constant(self.n, &q * &q), y, strict, d);
                }
            }
            (RationalPow(x, p), RationalPow(y, q)) if p == q => {
                return if *p > rational(0) {
                    self.le(x, y, strict, d)
                } else {
                    self.le(y, x, strict, d)
                };
            }
            (Pow(x, p), Pow(y, q)) if p == q => {
                let side_strict = *p < 0;
                if *p > 0 && p % 2 != 0 {
                    return self.le(x, y, strict, d);
                }
                if *p == 0 {
                    return !strict;
                }
                if self.le(&z, x, side_strict, d) && self.le(&z, y, side_strict, d) {
                    return if *p > 0 {
                        self.le(x, y, strict, d)
                    } else {
                        self.le(y, x, strict, d)
                    };
                }
                if self.le(x, &z, side_strict, d) && self.le(y, &z, side_strict, d) {
                    return if (*p > 0) == (p % 2 != 0) {
                        self.le(x, y, strict, d)
                    } else {
                        self.le(y, x, strict, d)
                    };
                }
            }
            (Neg(x), Neg(y)) => return self.le(y, x, strict, d),
            (Neg(x), _) if b.constant() == Some(rational(0)) => return self.le(&z, x, strict, d),
            (_, Neg(y)) if a.constant() == Some(rational(0)) => return self.le(y, &z, strict, d),
            (Mul(xs), Mul(ys)) if xs.len() == 2 && ys.len() == 2 => {
                for i in 0..2 {
                    for j in 0..2 {
                        if xs[i] != ys[j] {
                            continue;
                        }
                        if self.le(&z, &xs[i], strict, d)
                            && self.le(&xs[1 - i], &ys[1 - j], strict, d)
                        {
                            return true;
                        }
                        if self.le(&xs[i], &z, strict, d)
                            && self.le(&ys[1 - j], &xs[1 - i], strict, d)
                        {
                            return true;
                        }
                    }
                }
            }
            _ => {}
        }
        if (a == &z && self.signed(b, true, strict, d))
            || (b == &z && self.signed(a, false, strict, d))
        {
            return true;
        }
        if let (Some((_, hi)), Some((lo, _))) = (self.interval(a), self.interval(b)) {
            return hi < lo || (!strict && hi == lo);
        }
        false
    }

    fn signed(&mut self, t: &Term, positive: bool, strict: bool, d: usize) -> bool {
        let z = self.c(0);
        let mut sign = |x: &Term, pos, strict| {
            if pos {
                self.le(&z, x, strict, d)
            } else {
                self.le(x, &z, strict, d)
            }
        };
        match t {
            Add(xs) => {
                xs.iter().all(|x| sign(x, positive, false))
                    && (!strict || xs.iter().any(|x| sign(x, positive, true)))
            }
            Mul(xs) => {
                // Track both attainable *proofs*, not possible values. If a
                // factor is identically zero both weak signs are valid.
                let (mut pos, mut neg) = (true, false);
                for x in xs {
                    let p = sign(x, true, strict);
                    let n = sign(x, false, strict);
                    (pos, neg) = ((pos && p) || (neg && n), (pos && n) || (neg && p));
                }
                if positive { pos } else { neg }
            }
            RationalPow(x, p) if positive => *p < rational(0) || !strict || sign(x, true, true),
            RationalPow(x, p) if !strict && *p > rational(0) => sign(x, false, false),
            Pow(_, 0) => positive,
            Pow(x, p) if p % 2 != 0 => sign(x, positive, strict),
            Pow(x, p) if positive => {
                *p < 0 || !strict || sign(x, true, true) || sign(x, false, true)
            }
            Pow(x, p) if *p > 0 && !strict => sign(x, true, false) && sign(x, false, false),
            _ => false,
        }
    }

    fn interval(&mut self, t: &Term) -> Option<Interval> {
        let z = rational(0);
        let val = match t {
            Affine(f) => {
                if let Some(q) = t.constant() {
                    (q.clone(), q)
                } else {
                    self.leaves.bounds(f)?
                }
            }
            Neg(x) => {
                let (a, b) = self.interval(x)?;
                (-b, -a)
            }
            Add(xs) => {
                let mut out = (z.clone(), z.clone());
                for x in xs {
                    let (l, h) = self.interval(x)?;
                    out.0 += l;
                    out.1 += h;
                }
                out
            }
            Mul(xs) => {
                let mut out = (rational(1), rational(1));
                for x in xs {
                    let (l, h) = self.interval(x)?;
                    let points = [&out.0 * &l, &out.0 * &h, &out.1 * &l, &out.1 * &h];
                    out = (points.iter().min()?.clone(), points.into_iter().max()?);
                    if !bounded(&out.0) || !bounded(&out.1) {
                        return None;
                    }
                }
                out
            }
            Pow(x, p) => {
                let (l, h) = self.interval(x)?;
                if *p < 0 && l <= z && z <= h {
                    return None;
                }
                let (a, b) = (l.pow(*p), h.pow(*p));
                let low = if *p > 0 && p % 2 == 0 && l <= z && z <= h {
                    z
                } else {
                    a.clone().min(b.clone())
                };
                (low, a.max(b))
            }
            Abs(x) => {
                let (l, h) = self.interval(x)?;
                if l >= z {
                    (l, h)
                } else if h <= z {
                    (-h, -l)
                } else {
                    (z, (-l).max(h))
                }
            }
            Min(xs) | Max(xs) => {
                let mut xs = xs.iter();
                let mut out = self.interval(xs.next()?)?;
                for x in xs {
                    let (l, h) = self.interval(x)?;
                    out = if matches!(t, Min(_)) {
                        (out.0.min(l), out.1.min(h))
                    } else {
                        (out.0.max(l), out.1.max(h))
                    };
                }
                out
            }
            _ => return None,
        };
        (bounded(&val.0) && bounded(&val.1)).then_some(val)
    }
}

pub(super) fn ask(proposition: &Expr, premises: &[Expr]) -> Option<Certificate> {
    proposition
        .context()
        .check_all(std::iter::once(proposition).chain(premises))
        .ok()?;
    let Comparison {
        left,
        right,
        relation,
    } = affine::compare(proposition)?;
    let mut admit = Admission {
        remaining: 384,
        ..Admission::default()
    };
    let mut fuel = 96;
    let mut parse = |e| match e {
        Some(e) => term(e, &mut admit, &mut fuel, 0),
        None => Some(Affine(affine::zero())),
    };
    let mut left = parse(left)?;
    let mut right = parse(right)?;
    if matches!((&left, &right), (Affine(_), Affine(_))) {
        return None;
    }
    let refs: Vec<_> = premises.iter().collect();
    let mut rows = affine::premises(&refs, &mut admit)?;
    let n = admit.binders.len();
    left.truncate(n);
    right.truncate(n);
    for row in &mut rows {
        row.coefficients.truncate(n);
    }
    let model = linear::model(&rows, n)?;
    let mut engine = Calculus {
        leaves: Search {
            rows: &rows,
            leaves: Vec::new(),
            bounds: Vec::new(),
        },
        n,
        fuel: 1024,
    };
    for truth in [true, false] {
        engine.fuel = 1024;
        if engine.claim(&left, &right, relation, truth) {
            let Search { leaves, bounds, .. } = engine.leaves;
            return Certificate::checked(Trace::Order(Proof {
                rows,
                model,
                left,
                right,
                relation,
                truth,
                leaves: leaves
                    .into_iter()
                    .filter_map(|(r, s)| Some((r, s?)))
                    .collect(),
                bounds: bounds.into_iter().filter_map(|(_, b)| b).collect(),
            }));
        }
    }
    None
}

#[cfg(test)]
#[path = "order/tests.rs"]
mod tests;
