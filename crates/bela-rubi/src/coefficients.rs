//! Sums and products of rational functions of the parameters, with a common
//! denominator that stays a product of its factors: those of a reduction have
//! high powers of few factors, such as `b*c - a*d`, and are long only when
//! multiplied out.
use bela_core::hash::ExprMap;
use bela_core::number::Number;
use bela_core::{Context, Expr, Node};
use bela_polys::domain::{Coef, Dom};
use bela_polys::rings::{PolyRing, SPoly};
use bela_polytools::poly::{Mult, coef_to_expr, expr_gen, expr_to_coef};
use bela_polytools::prelude::*;

/// The largest power that is multiplied out.
const POWER: i64 = 24;
/// The most terms of a numerator.
const TERMS: usize = 4000;
/// The most terms of a numerator that is factored in the end.
const FACTORED: usize = 400;

/// `numerator/product(factors[i]**powers[i])`.
#[derive(Clone)]
struct Fraction {
    numerator: Coef,
    /// The number of a factor and its power, sorted by the number.
    denominator: Vec<(usize, usize)>,
}

/// Rational functions of the symbols, and of whatever else has no variable,
/// that occur in some coefficients.
pub(crate) struct Coefficients<'a> {
    c: &'a Context,
    ring: Dom,
    symbols: ExprMap<Coef>,
    factors: Vec<Coef>,
    values: ExprMap<Fraction>,
}

fn whole(e: &Expr) -> Option<i64> {
    match e.node() {
        Node::Number(Number::Integer(n)) => n.to_i64().filter(|n| n.abs() <= POWER),
        _ => None,
    }
}

impl<'a> Coefficients<'a> {
    /// The field for the coefficients `all`.
    pub(crate) fn new(c: &'a Context, all: &[Expr]) -> Self {
        fn collect(e: &Expr, seen: &mut ExprMap<()>, atoms: &mut Vec<Expr>) {
            if seen.insert(e.clone(), ()).is_some() {
                return;
            }
            match e.node() {
                Node::Number(Number::Integer(_) | Number::Rational(_)) => (),
                Node::Add(args) | Node::Mul(args) => {
                    args.iter().for_each(|a| collect(a, seen, atoms));
                }
                Node::Pow([base, n]) if whole(n).is_some() => collect(base, seen, atoms),
                _ => atoms.push(e.clone()),
            }
        }
        let (mut seen, mut atoms) = (ExprMap::default(), vec![]);
        all.iter().for_each(|e| collect(e, &mut seen, &mut atoms));
        atoms.sort_by_cached_key(bela_core::order::sort_key);
        let ring = PolyRing::new(atoms.iter().map(expr_gen).collect(), Dom::QQ);
        let generator = |i| Coef::Poly(SPoly::generator(&ring, i).into());
        let symbols = atoms
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), generator(i)));
        Self {
            c,
            symbols: symbols.collect(),
            ring: Dom::Poly(ring.clone()),
            factors: vec![],
            values: ExprMap::default(),
        }
    }

    /// The sum of `terms`, factored; `None` if that takes too much.
    pub(crate) fn sum(&mut self, terms: &[Expr]) -> Option<Expr> {
        let total = self.total(terms)?;
        let (c, numerator) = (self.c, coef_to_expr(self.c, &total.numerator));
        let short = size(&total.numerator) <= FACTORED;
        let numerator = short
            .then(|| c.factor(&numerator, &[]).ok())
            .flatten()
            .unwrap_or(numerator);
        let mut product = vec![numerator];
        for (i, n) in total.denominator {
            let factor = coef_to_expr(c, &self.factors[i]);
            product.push(c.pow(&factor, &c.integer(-(n as i64))).ok()?);
        }
        c.mul(product).ok()
    }

    fn total(&mut self, terms: &[Expr]) -> Option<Fraction> {
        let values: Vec<Fraction> = terms.iter().map(|t| self.value(t)).collect::<Option<_>>()?;
        let mut denominator: Vec<(usize, usize)> = vec![];
        for (i, n) in values.iter().flat_map(|v| &v.denominator) {
            match denominator.iter_mut().find(|(j, _)| i == j) {
                Some((_, most)) => *most = (*most).max(*n),
                None => denominator.push((*i, *n)),
            }
        }
        denominator.sort_unstable();
        let mut numerator = self.integer(0);
        for v in values {
            let mut term = v.numerator;
            for (i, n) in &denominator {
                let has = v
                    .denominator
                    .iter()
                    .find(|(j, _)| i == j)
                    .map_or(0, |(_, n)| *n);
                for _ in has..*n {
                    term = self.product(&term, &self.factors[*i])?;
                }
            }
            numerator = self.ring.add(&numerator, &term);
        }
        Some(self.reduced(numerator, denominator))
    }

    fn integer(&self, n: i64) -> Coef {
        self.ring.from_int(n)
    }

    fn number(&self, e: &Expr) -> Option<Coef> {
        let Node::Number(Number::Integer(_) | Number::Rational(_)) = e.node() else {
            return None;
        };
        let number = expr_to_coef(e, &Dom::QQ).ok()?;
        self.ring.convert_from(&number, &Dom::QQ).ok()
    }

    fn product(&self, a: &Coef, b: &Coef) -> Option<Coef> {
        (size(a).saturating_mul(size(b)) <= 100 * TERMS)
            .then(|| self.ring.mul(a, b))
            .filter(|p| size(p) <= TERMS)
    }

    /// The fraction without the factors that divide the numerator.
    fn reduced(&self, mut numerator: Coef, denominator: Vec<(usize, usize)>) -> Fraction {
        if numerator.is_zero() {
            return Fraction {
                numerator,
                denominator: vec![],
            };
        }
        let mut left = vec![];
        for (i, mut n) in denominator {
            while n > 0
                && let Ok(quotient) = self.ring.exquo(&numerator, &self.factors[i])
            {
                (numerator, n) = (quotient, n - 1);
            }
            if n > 0 {
                left.push((i, n));
            }
        }
        Fraction {
            numerator,
            denominator: left,
        }
    }

    /// `1/v`.
    fn inverse(&mut self, v: &Fraction) -> Option<Fraction> {
        if v.numerator.is_zero() {
            return None;
        }
        let mut numerator = self.integer(1);
        for (i, n) in &v.denominator {
            for _ in 0..*n {
                numerator = self.product(&numerator, &self.factors[*i])?;
            }
        }
        let below = coef_to_expr(self.c, &v.numerator);
        let (content, factors) = self.c.factor_list(&below, &[]).ok()?;
        let content = self.c.pow(&content, &self.c.integer(-1)).ok()?;
        let content = self.number(&content)?;
        let mut denominator = vec![];
        for (factor, n) in factors {
            let factor = self.value(&factor)?.numerator;
            let i = self.factors.iter().position(|f| *f == factor);
            let i = i.unwrap_or_else(|| {
                self.factors.push(factor);
                self.factors.len() - 1
            });
            let Mult::Py(n) = n else {
                return None;
            };
            denominator.push((i, usize::try_from(n).ok()?));
        }
        denominator.sort_unstable();
        Some(Fraction {
            numerator: self.ring.mul(&numerator, &content),
            denominator,
        })
    }

    fn times(&self, a: &Fraction, b: &Fraction) -> Option<Fraction> {
        let mut denominator = a.denominator.clone();
        for (i, n) in &b.denominator {
            match denominator.iter_mut().find(|(j, _)| i == j) {
                Some((_, m)) => *m += n,
                None => denominator.push((*i, *n)),
            }
        }
        denominator.sort_unstable();
        Some(self.reduced(self.product(&a.numerator, &b.numerator)?, denominator))
    }

    fn value(&mut self, e: &Expr) -> Option<Fraction> {
        if let Some(known) = self.values.get(e) {
            return Some(known.clone());
        }
        let one = Fraction {
            numerator: self.integer(1),
            denominator: vec![],
        };
        let value = match e.node() {
            Node::Number(Number::Integer(_) | Number::Rational(_)) => Fraction {
                numerator: self.number(e)?,
                denominator: vec![],
            },
            Node::Add(args) => self.total(args)?,
            Node::Mul(args) => {
                let mut product = one;
                for a in args {
                    let v = self.value(a)?;
                    product = self.times(&product, &v)?;
                }
                product
            }
            Node::Pow([base, n]) if let Some(n) = whole(n) => {
                let mut base = self.value(base)?;
                if n < 0 {
                    base = self.inverse(&base)?;
                }
                let mut power = one;
                for _ in 0..n.abs() {
                    power = self.times(&power, &base)?;
                }
                power
            }
            _ => Fraction {
                numerator: self.symbols.get(e)?.clone(),
                denominator: vec![],
            },
        };
        self.values.insert(e.clone(), value.clone());
        Some(value)
    }
}

fn size(p: &Coef) -> usize {
    match p {
        Coef::Poly(p) => p.terms.len(),
        _ => 1,
    }
}
