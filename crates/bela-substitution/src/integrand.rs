//! An integrand with one root `y = R**(1/n)` as a sum of `f[j]*y**j` with
//! rational functions `f[j]`.
use bela_core::number::Number;
use bela_core::traverse::{has, post_order};
use bela_core::{Expr, Node};
use bela_polys::domain::{Coef, Dom};
use bela_polys::factorization::dup_factor_list;
use bela_polys::rings::PolyRing;
use bela_polytools::poly::{expr_gen, expr_to_coef};
use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::ToPrimitive as _;

use crate::field::{Field, Modular, PRIME, Poly};

/// The indices of the roots that are looked at.
const INDICES: std::ops::RangeInclusive<usize> = 2..=4;
/// The largest exponent of a power, and the largest degree in `x`.
const EXPONENT: u64 = 40;
const DEGREE: usize = 80;
/// More parameters than this need too much arithmetic.
const PARAMETERS: usize = 8;

/// The root in an integrand: `base**(1/index)`.
pub(crate) struct Root {
    pub(crate) base: Expr,
    pub(crate) index: usize,
}

fn exponent(e: &Expr) -> Option<(BigInt, BigInt)> {
    match e.as_number()? {
        Number::Integer(n) => Some((n.to_big(), BigInt::from(1))),
        Number::Rational(q) => Some((q.numer().to_big(), q.denom().to_big())),
        Number::Float(_) => None,
    }
}

/// The root in `f`, if there is just one and `f` is rational in it and `x`.
pub(crate) fn root(f: &Expr, x: &Expr) -> Option<Root> {
    let mut found: Option<Root> = None;
    for n in post_order(std::slice::from_ref(f)) {
        match n.node() {
            Node::Pow([base, power]) if has(&n, x) => {
                let (_, q) = exponent(power)?;
                let q = q.to_usize()?;
                if q == 1 {
                    continue;
                }
                match &mut found {
                    None => {
                        let base = base.clone();
                        found = Some(Root { base, index: q });
                    }
                    Some(root) if root.base == *base => root.index = root.index.lcm(&q),
                    // Several roots, or one inside another.
                    Some(_) => return None,
                }
            }
            Node::Add(_) | Node::Mul(_) | Node::Symbol(_) => (),
            _ if has(&n, x) => return None,
            _ => (),
        }
    }
    found.filter(|root| INDICES.contains(&root.index))
}

/// What the coefficients are made of besides numbers: symbols, and constants
/// that are taken for symbols.
pub(crate) fn parameters(f: &Expr, x: &Expr) -> Option<Vec<Expr>> {
    fn collect(e: &Expr, x: &Expr, found: &mut Vec<Expr>) {
        let inside = match e.node() {
            Node::Number(_) => return,
            Node::Add(_) | Node::Mul(_) => true,
            Node::Pow([_, power]) => {
                has(e, x) || matches!(power.as_number(), Some(Number::Integer(_)))
            }
            _ => false,
        };
        if inside {
            let parts = if matches!(e.node(), Node::Pow(_)) {
                &e.args()[..1]
            } else {
                e.args()
            };
            parts.iter().for_each(|a| collect(a, x, found));
        } else if e != x && !found.contains(e) {
            found.push(e.clone());
        }
    }
    let mut found = vec![];
    collect(f, x, &mut found);
    (found.len() <= PARAMETERS).then_some(found)
}

/// The value given to the parameter with this number, a prime: relations
/// between the values would be found instead of those between the parameters.
fn sample(i: usize) -> i64 {
    const SAMPLES: [i64; PARAMETERS] = [101, -67, 43, 149, -83, 59, 113, -37];
    SAMPLES[i]
}

/// The coefficients of an integrand, and the value of each parameter there.
pub(crate) struct Coefficients {
    pub(crate) field: Dom,
    values: Vec<(Expr, Coef)>,
}

impl Coefficients {
    /// Rational functions of the parameters.
    pub(crate) fn exact(parameters: &[Expr]) -> Option<Self> {
        if parameters.is_empty() {
            return Some(Self::sampled(parameters));
        }
        let ring = PolyRing::new(parameters.iter().map(expr_gen).collect(), Dom::ZZ);
        let field = Dom::Frac(ring.clone());
        let values = parameters.iter().enumerate().map(|(i, s)| {
            let generator = Coef::Poly(bela_polys::rings::SPoly::generator(&ring, i).into());
            let value = field.convert_from(&generator, &Dom::Poly(ring.clone()));
            Some((s.clone(), value.ok()?))
        });
        let values = values.collect::<Option<_>>()?;
        Some(Self { field, values })
    }

    /// Rational numbers, with a [`sample`] for each parameter.
    pub(crate) fn sampled(parameters: &[Expr]) -> Self {
        let field = Dom::QQ;
        let values = parameters
            .iter()
            .enumerate()
            .map(|(i, s)| (s.clone(), field.from_int(sample(i))))
            .collect();
        Self { field, values }
    }
}

/// The value of a coefficient modulo [`PRIME`], with a [`sample`] for each
/// parameter.
pub(crate) fn residue(c: &Coef) -> Option<u64> {
    let quotient = |a: u64, b: u64| Modular.quotient(&a, &b);
    match c {
        Coef::Int(n) => Some(Modular::residue(n)),
        Coef::Rat(q) => quotient(Modular::residue(q.numer()), Modular::residue(q.denom())),
        Coef::Poly(p) => p.terms.iter().try_fold(0, |sum, (powers, c)| {
            let term = powers.iter().enumerate().fold(residue(c)?, |t, (i, n)| {
                t * Modular::power_of(Modular.integer(sample(i)), *n as u64) % PRIME
            });
            Some((sum + term) % PRIME)
        }),
        Coef::Frac(f) => quotient(
            residue(&Coef::Poly(f.numer.clone().into()))?,
            residue(&Coef::Poly(f.denom.clone().into()))?,
        ),
        _ => None,
    }
}

/// The value of a polynomial, if its degree stays the same.
pub(crate) fn residues(p: &[Coef]) -> Option<Vec<u64>> {
    let p: Vec<u64> = p.iter().map(residue).collect::<Option<_>>()?;
    (p.first() != Some(&0)).then_some(p)
}

/// `sum(parts[j]*y**j)/denominator`.
#[derive(Clone)]
pub(crate) struct Element<P> {
    pub(crate) parts: Vec<P>,
    pub(crate) denominator: P,
}

/// The rational functions of `x` and `y`, `y**index = radicand`.
struct Functions<'a> {
    coefficients: &'a Coefficients,
    x: &'a Expr,
    index: usize,
    radicand: Vec<Coef>,
    /// The base of the root, and what it is in terms of `y`.
    root: Option<(&'a Root, Element<Vec<Coef>>)>,
}

impl Functions<'_> {
    fn field(&self) -> &Dom {
        &self.coefficients.field
    }

    fn rational(&self, p: Vec<Coef>, denominator: Vec<Coef>) -> Element<Vec<Coef>> {
        let mut parts = vec![vec![]; self.index];
        parts[0] = p;
        Element { parts, denominator }
    }

    /// The same element in lowest terms.
    fn reduced(&self, e: Element<Vec<Coef>>) -> Option<Element<Vec<Coef>>> {
        let k = self.field();
        let mut common = e.denominator.clone();
        for p in e.parts.iter().filter(|p| !p.is_empty()) {
            if common.len() == 1 {
                break;
            }
            common = k.poly_gcd(&common, p)?;
        }
        let leading = e.denominator.first()?.clone();
        let common = k.scaled(&common, &k.quotient(&leading, common.first()?)?);
        let over = |p: &Vec<Coef>| Some(k.poly_div(p, &common)?.0);
        let e = Element {
            parts: e.parts.iter().map(over).collect::<Option<_>>()?,
            denominator: over(&e.denominator)?,
        };
        let small = |p: &Vec<Coef>| p.len() <= DEGREE;
        (e.parts.iter().all(small) && small(&e.denominator)).then_some(e)
    }

    fn add(&self, a: &Element<Vec<Coef>>, b: &Element<Vec<Coef>>) -> Option<Element<Vec<Coef>>> {
        let k = self.field();
        let parts = a.parts.iter().zip(&b.parts).map(|(p, q)| {
            let p = k.poly_mul(p, &b.denominator);
            k.poly_add(&p, &k.poly_mul(q, &a.denominator))
        });
        self.reduced(Element {
            parts: parts.collect(),
            denominator: k.poly_mul(&a.denominator, &b.denominator),
        })
    }

    /// The product of two sums of powers of `y`.
    fn times(&self, a: &[Vec<Coef>], b: &[Vec<Coef>]) -> Vec<Vec<Coef>> {
        let k = self.field();
        let mut parts = vec![vec![]; self.index];
        for (i, p) in a.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            for (j, q) in b.iter().enumerate().filter(|(_, q)| !q.is_empty()) {
                let mut term = k.poly_mul(p, q);
                if i + j >= self.index {
                    term = k.poly_mul(&term, &self.radicand);
                }
                let part = &mut parts[(i + j) % self.index];
                *part = k.poly_add(part, &term);
            }
        }
        parts
    }

    fn mul(&self, a: &Element<Vec<Coef>>, b: &Element<Vec<Coef>>) -> Option<Element<Vec<Coef>>> {
        self.reduced(Element {
            parts: self.times(&a.parts, &b.parts),
            denominator: self.field().poly_mul(&a.denominator, &b.denominator),
        })
    }

    /// `1/a`: a factor that makes the denominator free of `y` is found from
    /// the values of `a` at the other roots.
    fn inverse(&self, a: &Element<Vec<Coef>>) -> Option<Element<Vec<Coef>>> {
        let k = self.field();
        let p = &a.parts;
        let negative = |p: &Vec<Coef>| k.poly_sub(&vec![], p);
        let factor = match self.index {
            _ if p[1..].iter().all(Vec::is_empty) => {
                let mut one = vec![vec![]; self.index];
                one[0] = k.unit();
                one
            }
            2 => vec![p[0].clone(), negative(&p[1])],
            3 => {
                let mul = |a: &Vec<Coef>, b: &Vec<Coef>| k.poly_mul(a, b);
                let r = &self.radicand;
                vec![
                    k.poly_sub(&mul(&p[0], &p[0]), &mul(&mul(&p[1], &p[2]), r)),
                    k.poly_sub(&mul(&mul(&p[2], &p[2]), r), &mul(&p[0], &p[1])),
                    k.poly_sub(&mul(&p[1], &p[1]), &mul(&p[0], &p[2])),
                ]
            }
            _ => {
                // First without odd powers, then without the square.
                let other = [p[0].clone(), negative(&p[1]), p[2].clone(), negative(&p[3])];
                let even = self.times(p, &other);
                let last = [even[0].clone(), vec![], negative(&even[2]), vec![]];
                self.times(&other, &last)
            }
        };
        let norm = self.times(p, &factor);
        if norm[0].is_empty() || norm[1..].iter().any(|p| !p.is_empty()) {
            return None;
        }
        let parts = factor.iter().map(|p| k.poly_mul(p, &a.denominator));
        self.reduced(Element {
            parts: parts.collect(),
            denominator: norm[0].clone(),
        })
    }

    fn power(&self, a: &Element<Vec<Coef>>, n: &BigInt) -> Option<Element<Vec<Coef>>> {
        let times = n.magnitude().to_u64().filter(|n| *n <= EXPONENT)?;
        let a = if n.sign() == num_bigint::Sign::Minus {
            self.inverse(a)?
        } else {
            a.clone()
        };
        let one = self.rational(self.field().unit(), self.field().unit());
        (0..times).try_fold(one, |p, _| self.mul(&p, &a))
    }

    fn element(&self, e: &Expr) -> Option<Element<Vec<Coef>>> {
        let k = self.field();
        let constant = |c: Coef| self.rational(k.monomial(c, 0), k.unit());
        if e == self.x {
            return Some(self.rational(k.monomial(k.integer(1), 1), k.unit()));
        }
        if let Some((_, value)) = self.coefficients.values.iter().find(|(s, _)| s == e) {
            return Some(constant(value.clone()));
        }
        match e.node() {
            Node::Number(Number::Float(_)) => None,
            Node::Number(_) => Some(constant(expr_to_coef(e, k).ok()?)),
            Node::Add(terms) => {
                let zero = self.rational(vec![], k.unit());
                let mut terms = terms.iter();
                terms.try_fold(zero, |sum, t| self.add(&sum, &self.element(t)?))
            }
            Node::Mul(factors) => {
                let one = self.rational(k.unit(), k.unit());
                let mut factors = factors.iter();
                factors.try_fold(one, |p, t| self.mul(&p, &self.element(t)?))
            }
            Node::Pow([base, power]) => {
                let (p, q) = exponent(power)?;
                let q = q.to_usize()?;
                if q == 1 {
                    return self.power(&self.element(base)?, &p);
                }
                let (root, y) = self.root.as_ref().filter(|(r, _)| r.base == *base)?;
                self.power(y, &(p * BigInt::from(root.index / q)))
            }
            _ => None,
        }
    }
}

/// An integrand taken apart.
#[derive(Clone)]
pub(crate) struct Integrand {
    /// The powers of `y`, whose own power with the exponent `index` is
    /// `radicand`.
    pub(crate) element: Element<Vec<Coef>>,
    pub(crate) index: usize,
    pub(crate) radicand: Vec<Coef>,
    /// `y = scale[0]/scale[1]*root**power`.
    pub(crate) scale: (Vec<Coef>, Vec<Coef>),
    pub(crate) power: usize,
}

/// The irreducible factors of `p` that depend on `x`, with multiplicities.
pub(crate) fn factors(k: &Dom, p: &[Coef]) -> Option<Vec<(Vec<Coef>, usize)>> {
    if p.len() < 2 {
        return Some(vec![]);
    }
    let (_, factors) = dup_factor_list(p, k).ok()?;
    Some(factors.into_iter().filter(|(p, _)| p.len() > 1).collect())
}

/// `f`, which has the `root`, with these coefficients.
pub(crate) fn integrand(
    f: &Expr,
    x: &Expr,
    root: &Root,
    coefficients: &Coefficients,
) -> Option<Integrand> {
    let k = &coefficients.field;
    let mut functions = Functions {
        coefficients,
        x,
        index: root.index,
        radicand: vec![],
        root: None,
    };
    // `(p/q)**(1/n)` is `(p*q**(n - 1))**(1/n)/q`, and whole powers go out of
    // the root.
    let base = functions.element(&root.base)?;
    let (p, q) = (&base.parts[0], &base.denominator);
    let whole = k.poly_mul(p, &k.power(q, root.index - 1));
    let mut outside = k.unit();
    for (factor, times) in factors(k, &whole)? {
        outside = k.poly_mul(&outside, &k.power(&factor, times / root.index));
    }
    functions.radicand = k.poly_div(&whole, &k.power(&outside, root.index))?.0;
    if functions.radicand.len() < 2 {
        return None;
    }
    let (above, below) = k.reduced(&outside, q)?;
    let mut y = functions.rational(vec![], below.clone());
    y.parts[1] = above.clone();
    functions.root = Some((root, y));
    let element = functions.element(f)?;
    let integrand = Integrand {
        element,
        index: root.index,
        radicand: functions.radicand,
        scale: (below, above),
        power: 1,
    };
    Some(integrand.with_a_power(k))
}

impl Integrand {
    /// The terms of the integrand with a power of `y`, one by one, and the one
    /// without.
    pub(crate) fn terms(&self, k: &Dom) -> Vec<Integrand> {
        let present = |j: &usize| !self.element.parts[*j].is_empty();
        let terms = (0..self.index).filter(present).map(|j| {
            let mut term = self.clone();
            for (i, p) in term.element.parts.iter_mut().enumerate() {
                if i != j {
                    p.clear();
                }
            }
            term.with_a_power(k)
        });
        terms.collect()
    }

    /// Whether it is a rational function of `x`.
    pub(crate) fn is_rational(&self) -> bool {
        self.element.parts[1..].iter().all(Vec::is_empty)
    }

    /// With a power of `y` in its place, if there are only such powers.
    fn with_a_power(self, k: &Dom) -> Self {
        let power = (0..self.index)
            .filter(|j| !self.element.parts[*j].is_empty())
            .fold(self.index, |power, j| power.gcd(&j));
        if power == 1 || power == self.index {
            return self;
        }
        let Element { parts, denominator } = self.element;
        Self {
            element: Element {
                parts: parts.into_iter().step_by(power).collect(),
                denominator,
            },
            index: self.index / power,
            radicand: self.radicand,
            scale: (k.power(&self.scale.0, power), k.power(&self.scale.1, power)),
            power: self.power * power,
        }
    }
}

/// The same element modulo [`PRIME`].
pub(crate) fn element_residues(e: &Element<Vec<Coef>>) -> Option<Element<Poly<Modular>>> {
    let parts = e.parts.iter().map(|p| residues(p));
    Some(Element {
        parts: parts.collect::<Option<_>>()?,
        denominator: residues(&e.denominator)?,
    })
}
