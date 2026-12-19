//! `all_close(expr1, expr2, rtol, atol)` (`sympy.core.numbers`): the
//! expressions have the same structure and their numbers are close.

use num_rational::BigRational;
use num_traits::{FromPrimitive, Signed, Zero};

use crate::expr::{Compound, Context, Expr, Node};
use crate::number::Number;

/// The exact value of a `Rational` or `Float`.
fn value(e: &Expr) -> Option<BigRational> {
    match e.as_number()? {
        Number::Float(f) => {
            let (p, q) = bela_mp::mpf::to_rational(f.mpf()).ok()?;
            Some(BigRational::new(p, q))
        }
        n => n.to_big_rational(),
    }
}

fn is_num(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(_))
}

fn has_float(e: &Expr) -> bool {
    matches!(e.node(), Node::Number(Number::Float(_))) || e.args().iter().any(has_float)
}

struct Close<'a> {
    c: &'a Context,
    rtol: BigRational,
    atol: BigRational,
}

impl Close<'_> {
    /// `_close_num(n1, n2)`: `|n1 - n2| <= atol + rtol*|n2|`.
    fn num(&self, a: &Expr, b: &Expr) -> bool {
        let (Some(x), Some(y)) = (value(a), value(b)) else {
            return false;
        };
        // With a Float, the difference is a Float's (the rational rounded
        // to its precision first), as SymPy's arithmetic makes it.
        let prec = |e: &Expr| match e.as_number() {
            Some(Number::Float(f)) => Some(f.prec()),
            _ => None,
        };
        let d = match (prec(a), prec(b)) {
            (None, None) => &x - &y,
            (pa, pb) => {
                let p = pa.max(pb).expect("a float");
                let rnd = bela_mp::mpf::Rnd::Nearest;
                let mpf = |q: &BigRational| {
                    bela_mp::mpf::from_rational(q.numer(), q.denom(), p, rnd).ok()
                };
                match (mpf(&x), mpf(&y)) {
                    (Some(fx), Some(fy)) => {
                        let d = bela_mp::mpf::mpf_sub(&fx, &fy, p, rnd);
                        match bela_mp::mpf::to_rational(&d) {
                            Ok((n, q)) => BigRational::new(n, q),
                            Err(_) => return false,
                        }
                    }
                    _ => return false,
                }
            }
        };
        d.abs() <= &self.atol + &self.rtol * y.abs()
    }

    fn expr(&self, a: &Expr, b: &Expr) -> bool {
        let (na, nb) = (is_num(a), is_num(b));
        if na != nb {
            return false;
        }
        if na {
            return self.num(a, b);
        }
        let ac = |e: &Expr| matches!(e.node(), Node::Add(_) | Node::Mul(_));
        if ac(a) || ac(b) {
            return self.ac(a, b);
        }
        if std::mem::discriminant(a.node()) != std::mem::discriminant(b.node())
            || a.args().len() != b.args().len()
            || !same_head(a, b)
        {
            return false;
        }
        if a.args().is_empty() {
            return a == b;
        }
        if matches!(a.node(), Node::Compound(Compound::FiniteSet, _)) {
            return perfect_match(a.args(), b.args(), |x, y| self.expr(x, y));
        }
        a.args().iter().zip(b.args()).all(|(x, y)| self.expr(x, y))
    }

    /// `(coefficient, factors)` of `e.as_coeff_mul(rational=False)`.
    fn coeff_mul(&self, e: &Expr) -> (Expr, Vec<Expr>) {
        let (k, rest) = self.c.as_coeff_mul(e);
        let rest = if rest == self.c.one() {
            vec![]
        } else {
            self.c.make_mul_args(&rest)
        };
        (k.expr(self.c), rest)
    }

    /// `e.as_coefficients_dict()`: the terms' coefficients by the rest of
    /// the term, in order of appearance.
    fn coeff_dict(&self, e: &Expr) -> Vec<(Expr, Expr)> {
        let mut d: Vec<(Expr, Vec<Expr>)> = vec![];
        for t in self.c.make_add_args(e) {
            let (k, rest) = self.c.as_coeff_mul(&t);
            let k = k.expr(self.c);
            match d.iter_mut().find(|(m, _)| *m == rest) {
                Some((_, v)) => v.push(k),
                None => d.push((rest, vec![k])),
            }
        }
        d.into_iter()
            .map(|(m, v)| {
                let k = if v.len() == 1 {
                    v[0].clone()
                } else {
                    self.c.add_(v)
                };
                (m, k)
            })
            .collect()
    }

    fn ac(&self, a: &Expr, b: &Expr) -> bool {
        let is_mul = |e: &Expr| matches!(e.node(), Node::Mul(_));
        if is_mul(a) || is_mul(b) {
            let (c1, e1) = self.coeff_mul(a);
            let (c2, e2) = self.coeff_mul(b);
            if !self.num(&c1, &c2) {
                return false;
            }
            let commuting = crate::assume::commutes;
            let (e1, nc1): (Vec<_>, Vec<_>) = e1.into_iter().partition(commuting);
            let (e2, nc2): (Vec<_>, Vec<_>) = e2.into_iter().partition(commuting);
            if nc1.len() != nc2.len()
                || !nc1.iter().zip(&nc2).all(|(x, y)| self.expr(x, y))
                || e1.len() != e2.len()
            {
                return false;
            }
            // Exact multiset comparison is a fast path, not a commitment:
            // approximate matching may need to reassign an exact factor.
            let mut remaining = e2.clone();
            for factor in &e1 {
                if let Some(i) = remaining.iter().position(|other| other == factor) {
                    remaining.remove(i);
                }
            }
            if remaining.is_empty() {
                return true;
            }
            if !e1.iter().chain(&e2).any(has_float) {
                return false;
            }
            let be1: Vec<(Expr, Expr)> = e1.iter().map(|x| self.c.as_base_exp(x)).collect();
            let be2: Vec<(Expr, Expr)> = e2.iter().map(|x| self.c.as_base_exp(x)).collect();
            return perfect_match(&be1, &be2, |(b1, x1), (b2, x2)| {
                self.expr(b1, b2) && self.expr(x1, x2)
            });
        }
        let one = self.c.one();
        let zero = self.c.zero();
        let mut cd1 = self.coeff_dict(a);
        let mut cd2 = self.coeff_dict(b);
        let get =
            |d: &[(Expr, Expr)], k: &Expr| d.iter().find(|(m, _)| m == k).map(|(_, v)| v.clone());
        let k1 = get(&cd1, &one).unwrap_or_else(|| zero.clone());
        let k2 = get(&cd2, &one).unwrap_or_else(|| zero.clone());
        if !self.num(&k1, &k2) {
            return false;
        }
        // `cd1[1]` reads the defaultdict: the constant term is a key now.
        if get(&cd1, &one).is_none() {
            cd1.push((one.clone(), zero.clone()));
        }
        if get(&cd2, &one).is_none() {
            cd2.push((one.clone(), zero.clone()));
        }
        if cd1.len() != cd2.len() {
            return false;
        }
        // Exact keys with close coefficients already certify a bijection;
        // avoid a dense candidate graph for the common canonical-sum case.
        if cd1.iter().all(|(k1, v1)| {
            cd2.iter()
                .find(|(k2, _)| k1 == k2)
                .is_some_and(|(_, v2)| self.num(v1, v2))
        }) {
            return true;
        }
        // Match term and coefficient together. An exact key is not forced
        // when its coefficient disagrees: another approximate key may fit.
        // Each target must be consumed exactly once.
        perfect_match(&cd1, &cd2, |(k1, v1), (k2, v2)| {
            self.expr(k1, k2) && self.num(v1, v2)
        })
    }
}

/// Approximate equality is not transitive, so a greedy match can strand a
/// later operand. Find a perfect bipartite matching using augmenting paths.
fn perfect_match<T>(a: &[T], b: &[T], close: impl Fn(&T, &T) -> bool) -> bool {
    if a.len() != b.len() {
        return false;
    }
    // Preserve the linear common case, including identically ordered sets.
    if a.iter().zip(b).all(|(x, y)| close(x, y)) {
        return true;
    }
    let edges: Vec<Vec<usize>> = a
        .iter()
        .map(|x| {
            b.iter()
                .enumerate()
                .filter_map(|(i, y)| close(x, y).then_some(i))
                .collect()
        })
        .collect();
    let mut left: Vec<Option<usize>> = vec![None; a.len()];
    let mut right: Vec<Option<usize>> = vec![None; b.len()];
    for start in 0..a.len() {
        let mut previous = vec![None; b.len()];
        let mut queue = vec![start];
        let mut cursor = 0;
        let mut end = None;
        'search: while cursor < queue.len() {
            let i = queue[cursor];
            cursor += 1;
            for &j in &edges[i] {
                if previous[j].is_some() {
                    continue;
                }
                previous[j] = Some(i);
                match right[j] {
                    Some(next) => queue.push(next),
                    None => {
                        end = Some(j);
                        break 'search;
                    }
                }
            }
        }
        let Some(mut j) = end else {
            return false;
        };
        loop {
            let i = previous[j].expect("an augmenting-path edge");
            right[j] = Some(i);
            match left[i].replace(j) {
                Some(old) => j = old,
                None => break,
            }
        }
    }
    true
}

/// The same class of node (`expr1.func == expr2.func`).
fn same_head(a: &Expr, b: &Expr) -> bool {
    match (a.node(), b.node()) {
        (Node::Func(f, _), Node::Func(g, _)) => f == g,
        (Node::Apply(f, _), Node::Apply(g, _)) => f == g,
        (Node::Compound(f, _), Node::Compound(g, _)) => f == g,
        (Node::Opaque(f, _), Node::Opaque(g, _)) => f == g,
        // `Symbol == Symbol`: atoms of one class with no arguments match.
        (Node::Symbol(_), Node::Symbol(_)) | (Node::Str(_), Node::Str(_)) => true,
        (Node::Special(_), Node::Special(_)) => a == b,
        (Node::Pow(_), Node::Pow(_)) => true,
        _ => false,
    }
}

impl Context {
    /// `all_close(expr1, expr2, rtol, atol)` of two expressions.
    pub fn all_close(&self, a: &Expr, b: &Expr, rtol: f64, atol: f64) -> bool {
        // Atomic identities need no numeric tolerance conversion.
        if !is_num(a) && !is_num(b) && a.args().is_empty() && b.args().is_empty() {
            return a == b;
        }
        let q = |x: f64| BigRational::from_f64(x).unwrap_or_else(BigRational::zero);
        Close {
            c: self,
            rtol: q(rtol),
            atol: q(atol),
        }
        .expr(a, b)
    }
}

#[cfg(test)]
#[path = "all_close/tests.rs"]
mod tests;
