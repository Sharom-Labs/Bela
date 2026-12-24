//! The power series of a rational function from its partial fractions.
//!
//! The coefficients of `n(x)/q(x)**j` at 0 are the sum over the roots `t` of
//! `q` of a polynomial in `k` times `t**(-k)`. Where the roots are not
//! rational it is written without them if that is simpler:
//!
//! - `c0 + cn*x**n` has a geometric series in `x**n`;
//! - a quadratic with rational coefficients has two real powers, or a cosine
//!   and a sine when the angle of its roots is a rational multiple of pi;
//! - any other quadratic has Gegenbauer polynomials,
//!   `1/(1 - 2*t*x + x**2)**j = Sum(gegenbauer(k, j, t)*x**k)`, which hold
//!   for a double root too;
//! - a rational cubic or higher factor whose roots have closed forms has a
//!   `RootSum`.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polys::densearith::{dup_add, dup_mul, dup_mul_ground, dup_rem};
use bela_polys::domain::{Coef, Dom};
use bela_polys::euclidtools::dup_invert;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{One, Signed, Zero};

use super::{FpsSolution, has, special_illegal};
use crate::build::predicates::ExprKind;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::summation::power::exact_rational;

/// A polynomial in the root, descending, reduced modulo its polynomial.
type Residue = Vec<Coef>;

/// The factors of a larger degree or power have no closed form worth having.
const LARGEST: usize = 64;

fn unsupported(e: impl std::fmt::Debug) -> Error {
    Error::Unsupported(format!("partial fractions: {e:?}"))
}

/// Descending coefficients from ascending ones.
fn descending(a: &[Q]) -> Residue {
    a.iter()
        .rev()
        .skip_while(|c| c.is_zero())
        .map(|c| Coef::Rat(c.clone()))
        .collect()
}

/// `p**(i)/i!` of ascending coefficients.
fn taylor(p: &[Q], i: usize) -> Vec<Q> {
    let mut binomial = Q::one();
    let mut out = vec![];
    for (n, c) in p.iter().enumerate().skip(i) {
        if n > i {
            binomial *= Q::new(BigInt::from(n), BigInt::from(n - i));
        }
        out.push(c * &binomial);
    }
    out
}

/// `binomial(k + e - 1, e - 1)` as ascending coefficients in `k`.
fn rising(e: usize) -> Vec<Q> {
    let mut p = vec![Q::one()];
    for i in 1..e {
        let mut next = vec![Q::zero(); p.len() + 1];
        for (d, c) in p.iter().enumerate() {
            next[d] += c;
            next[d + 1] += c / Q::from_integer(BigInt::from(i));
        }
        p = next;
    }
    p
}

/// The `b[d](t)` with `[x**k] n/q**j = Sum(b[d](t)*k**d*t**(-k))` over `d`
/// and the roots `t` of `q`, an irreducible polynomial.
fn root_coefficients(n: &[Q], q: &[Q], j: usize) -> Result<Vec<Residue>> {
    let dom = &Dom::QQ;
    let modulus = descending(q);
    let reduce = |p: &[Coef]| dup_rem(p, &modulus, dom).map_err(unsupported);
    let times = |a: &[Coef], b: &[Coef]| reduce(&dup_mul(a, b, dom));
    let at = |p: &[Q], i: usize| reduce(&descending(&taylor(p, i)));
    // With x = t + u: n(x)/(q(x)/u)**j as a series in u.
    let product = |a: &[Residue], b: &[Residue]| -> Result<Vec<Residue>> {
        (0..j)
            .map(|i| {
                (0..=i).try_fold(vec![], |sum, l| {
                    Ok(dup_add(&sum, &times(&a[l], &b[i - l])?, dom))
                })
            })
            .collect()
    };
    let h = (1..=j).map(|i| at(q, i)).collect::<Result<Vec<_>>>()?;
    let minus = Coef::Rat(-Q::one());
    let first = dup_invert(&h[0], &modulus, dom).map_err(unsupported)?;
    let mut inverse = vec![first.clone()];
    for i in 1..j {
        let sum = (1..=i).try_fold(vec![], |sum, l| {
            Ok::<_, Error>(dup_add(&sum, &times(&h[l], &inverse[i - l])?, dom))
        })?;
        inverse.push(dup_mul_ground(&times(&sum, &first)?, &minus, dom));
    }
    let mut series = (0..j).map(|i| at(n, i)).collect::<Result<Vec<_>>>()?;
    for _ in 0..j {
        series = product(&series, &inverse)?;
    }
    // u**(-e) = (-t)**(-e)*(1 - x/t)**(-e)
    let t = descending(&[Q::zero(), Q::one()]);
    let step = dup_mul_ground(
        &dup_invert(&reduce(&t)?, &modulus, dom).map_err(unsupported)?,
        &minus,
        dom,
    );
    let mut out: Vec<Residue> = vec![vec![]; j];
    let mut power = step.clone();
    for e in 1..=j {
        let scaled = times(&series[j - e], &power)?;
        for (d, c) in rising(e).into_iter().enumerate() {
            out[d] = dup_add(&out[d], &dup_mul_ground(&scaled, &Coef::Rat(c), dom), dom);
        }
        power = times(&power, &step)?;
    }
    Ok(out)
}

/// `(constant, linear)` of a residue modulo a quadratic.
fn linear(r: &[Coef]) -> (Q, Q) {
    let get = |i: usize| match r.len().checked_sub(i + 1).map(|n| &r[n]) {
        Some(Coef::Rat(c)) => c.clone(),
        Some(Coef::Int(c)) => Q::from_integer(c.clone()),
        _ => Q::zero(),
    };
    (get(0), get(1))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PartialFractionsContextInternal {
    /// The series of `f`, a rational function of `x`; `None` if a factor of
    /// its denominator is not solved.
    fn fps_partial_fractions(&self, f: &Expr, x: &Expr, k: &Expr) -> Result<Option<FpsSolution>>;
    /// `[x**k] num/(constant*base**j)`, proper and without a pole at 0.
    fn power_of_base(
        &self,
        num: &Expr,
        constant: &Expr,
        base: &Expr,
        j: usize,
        x: &Expr,
        k: &Expr,
    ) -> Result<Option<Expr>>;
    /// Ascending coefficients of `p` in `x`, `None` for no polynomial.
    fn ascending_coefficients(&self, p: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `[x**k] n/q**j`, both with ascending coefficients.
    fn power_of_factor(&self, n: &[Expr], q: &[Expr], j: usize, k: &Expr) -> Result<Option<Expr>>;
    /// The same for `q` of degree 2 and its coefficients known as rationals.
    fn rational_quadratic(&self, n: &[Q], q: &[Q], j: usize, k: &Expr) -> Result<Option<Expr>>;
    /// The same with Gegenbauer polynomials.
    fn gegenbauer_coefficients(&self, n: &[Expr], q: &[Expr], j: usize, k: &Expr) -> Result<Expr>;
    /// The same as a `RootSum`.
    fn root_sum_coefficients(&self, n: &[Q], q: &[Q], j: usize, k: &Expr) -> Result<Option<Expr>>;
    fn rational_expr(&self, q: &Q) -> Expr;
}

impl PartialFractionsContextInternal for crate::Context {
    fn fps_partial_fractions(&self, f: &Expr, x: &Expr, k: &Expr) -> Result<Option<FpsSolution>> {
        let xs = std::slice::from_ref(x);
        if self.is_expr_kind(f, xs, ExprKind::RationalFunction) != Some(true) {
            return Ok(None);
        }
        // `1/(1 + x**5)` keeps its geometric series.
        let (num, den) = self.as_numer_denom(f);
        if let Some(base) = self.ascending_coefficients(&den, x)?
            && base.len() > 2
            && base[1..base.len() - 1].iter().all(Expr::is_zero)
            && let Some(c) = self.power_of_base(&num, &self.one(), &den, 1, x, k)?
        {
            return Ok(Some((c, self.zero(), self.zero())));
        }
        let terms = self.apart(f, Some(x), false)?;
        let (mut formula, mut ind) = (vec![], vec![]);
        for t in self.make_add_args(&terms) {
            let (num, den) = self.as_numer_denom(&t);
            if !has(&den, x) {
                ind.push(t);
                continue;
            }
            let (constant, power) = match den.node() {
                Node::Mul(_) => self.as_independent(&den, xs, None),
                _ => (self.one(), den),
            };
            let (base, exponent) = self.as_base_exp(&power);
            let Some(j) = exact_rational(&exponent)
                .filter(|e| e.is_integer() && e.is_positive())
                .and_then(|e| usize::try_from(e.to_integer()).ok())
                .filter(|j| *j <= LARGEST)
            else {
                return Ok(None);
            };
            if base == *x {
                ind.push(t);
                continue;
            }
            let Some(c) = self.power_of_base(&num, &constant, &base, j, x, k)? else {
                return Ok(None);
            };
            formula.push(c);
        }
        let (formula, ind) = (self.add_(formula), self.add_(ind));
        if formula.is_zero() || special_illegal(&formula) || special_illegal(&ind) {
            return Ok(None);
        }
        Ok(Some((formula, ind, self.zero())))
    }
    fn power_of_base(
        &self,
        num: &Expr,
        constant: &Expr,
        base: &Expr,
        j: usize,
        x: &Expr,
        k: &Expr,
    ) -> Result<Option<Expr>> {
        let (Some(n), Some(q)) = (
            self.ascending_coefficients(num, x)?,
            self.ascending_coefficients(base, x)?,
        ) else {
            return Ok(None);
        };
        if q[0].is_zero() || n.len() >= q.len() || q.len() > LARGEST {
            return Ok(None);
        }
        let n: Vec<Expr> = n.iter().map(|c| self.div_(c, constant)).collect();
        self.power_of_factor(&n, &q, j, k)
    }
    fn ascending_coefficients(&self, p: &Expr, x: &Expr) -> Result<Option<Vec<Expr>>> {
        if !has(p, x) {
            return Ok(Some(vec![p.clone()]));
        }
        let Some(poly) = self.as_poly_opt(p, std::slice::from_ref(x))? else {
            return Ok(None);
        };
        let mut c = self.poly_all_coeffs(&poly)?;
        c.reverse();
        Ok(Some(c))
    }
    fn power_of_factor(&self, n: &[Expr], q: &[Expr], j: usize, k: &Expr) -> Result<Option<Expr>> {
        let degree = q.len() - 1;
        // c0**(-j)*binomial(m + j - 1, j - 1)*(-cn/c0)**m, m = (k - s)/degree
        if q[1..degree].iter().all(Expr::is_zero) {
            let ratio = self.neg_(&self.div_(&q[degree], &q[0]));
            let scale = self.pow_(&q[0], &self.int(-(j as i64)));
            let arm = |s: usize, c: &Expr| {
                let m = self.div_(&self.sub_(k, &self.int(s as i64)), &self.int(degree as i64));
                let binomial = self.mul_(
                    (1..j as i64)
                        .map(|i| self.div_(&self.add_(vec![m.clone(), self.int(i)]), &self.int(i)))
                        .collect(),
                );
                let power = self.pow_(&ratio, &m);
                self.mul_(vec![c.clone(), scale.clone(), binomial, power])
            };
            if degree == 1 {
                return Ok(Some(arm(0, &n[0])));
            }
            let modulo = self.mod_(k, &self.int(degree as i64));
            let mut arms = vec![];
            for (s, c) in n.iter().enumerate().filter(|(_, c)| !c.is_zero()) {
                let cond = self.relational(Compound::Equality, &modulo, &self.int(s as i64))?;
                arms.push((arm(s, c), cond));
            }
            arms.push((self.zero(), self.boolean(true)));
            return Ok(Some(self.piecewise(arms, true)));
        }
        let rational = |a: &[Expr]| a.iter().map(exact_rational).collect::<Option<Vec<Q>>>();
        let Some(qs) = rational(q) else {
            return if degree == 2 {
                Ok(Some(self.gegenbauer_coefficients(n, q, j, k)?))
            } else {
                Ok(None)
            };
        };
        // One numerator, or one for each of its coefficients.
        let numerators = match rational(n) {
            Some(ns) => vec![(self.one(), ns)],
            None => n
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_zero())
                .map(|(s, c)| {
                    let mut unit = vec![Q::zero(); s];
                    unit.push(Q::one());
                    (c.clone(), unit)
                })
                .collect(),
        };
        let mut sum = vec![];
        for (factor, ns) in numerators {
            let c = if degree == 2 {
                match self.rational_quadratic(&ns, &qs, j, k)? {
                    Some(c) => c,
                    None => {
                        let ns: Vec<Expr> = ns.iter().map(|c| self.rational_expr(c)).collect();
                        self.gegenbauer_coefficients(&ns, q, j, k)?
                    }
                }
            } else {
                match self.root_sum_coefficients(&ns, &qs, j, k)? {
                    Some(c) => c,
                    None => return Ok(None),
                }
            };
            sum.push(self.mul_(vec![factor, c]));
        }
        Ok(Some(self.add_(sum)))
    }
    fn rational_quadratic(&self, n: &[Q], q: &[Q], j: usize, k: &Expr) -> Result<Option<Expr>> {
        let number = |i: i64| Q::from_integer(BigInt::from(i));
        let (c0, c1, c2) = (&q[0], &q[1], &q[2]);
        let discriminant = c1 * c1 - number(4) * c0 * c2;
        let real = discriminant.is_positive();
        if !real {
            // cos(angle)**2 of a rational angle/pi is one of these.
            let square = c1 * c1 / (number(4) * c0 * c2) * number(4);
            if !square.is_integer() {
                return Ok(None);
            }
        }
        let root = self.sqrt(&self.rational_expr(&discriminant.abs()))?;
        // t = middle +- half*root, and 1/t = other +- part*root
        let middle = -c1 / (number(2) * c2);
        let half = Q::one() / (number(2) * c2);
        let other = self.rational_expr(&(-c1 / (number(2) * c0)));
        let part = self.mul_(vec![
            self.rational_expr(&(-Q::one() / (number(2) * c0))),
            root.clone(),
        ]);
        // b(t) = even +- odd*root, with polynomials in k
        let (mut even, mut odd) = (vec![], vec![]);
        for (d, b) in root_coefficients(n, q, j)?.iter().enumerate() {
            let (b0, b1) = linear(b);
            let kd = self.pow_(k, &self.int(d as i64));
            let term = |c: Q| self.mul_(vec![self.rational_expr(&c), kd.clone()]);
            even.push(term(&b0 + &b1 * &middle));
            odd.push(term(&b1 * &half));
        }
        let (even, odd) = (self.add_(even), self.mul_(vec![self.add_(odd), root]));
        if real {
            let branch = |odd: Expr, part: Expr| {
                self.mul_(vec![
                    self.add_(vec![even.clone(), odd]),
                    self.pow_(&self.add_(vec![other.clone(), part]), k),
                ])
            };
            return Ok(Some(self.add_(vec![
                branch(odd.clone(), part.clone()),
                branch(self.neg_(&odd), self.neg_(&part)),
            ])));
        }
        let angle = self.mul_(vec![k.clone(), self.sf2(Func::Atan2, &part, &other)]);
        let modulus = self.sqrt(&self.rational_expr(&(c2 / c0)))?;
        Ok(Some(self.mul_(vec![
            self.int(2),
            self.pow_(&modulus, k),
            self.sub_(
                &self.mul_(vec![even, self.sf1(Func::Cos, &angle)]),
                &self.mul_(vec![odd, self.sf1(Func::Sin, &angle)]),
            ),
        ])))
    }
    fn gegenbauer_coefficients(&self, n: &[Expr], q: &[Expr], j: usize, k: &Expr) -> Result<Expr> {
        let scale = self.sqrt(&self.div_(&q[2], &q[0]))?;
        let at = self.div_(
            &self.neg_(&q[1]),
            &self.mul_(vec![self.int(2), q[0].clone(), scale.clone()]),
        );
        let mut sum = vec![];
        for (s, c) in n.iter().enumerate().filter(|(_, c)| !c.is_zero()) {
            let index = self.sub_(k, &self.int(s as i64));
            let polynomial = if j == 1 {
                self.func_(Func::ChebyshevU, vec![index.clone(), at.clone()])
            } else {
                let order = self.int(j as i64);
                self.func_(Func::Gegenbauer, vec![index.clone(), order, at.clone()])
            };
            sum.push(self.mul_(vec![c.clone(), self.pow_(&scale, &index), polynomial]));
        }
        let front = self.pow_(&q[0], &self.int(-(j as i64)));
        Ok(self.mul_(vec![front, self.add_(sum)]))
    }
    fn root_sum_coefficients(&self, n: &[Q], q: &[Q], j: usize, k: &Expr) -> Result<Option<Expr>> {
        let t = self.dummy(Some("t"), &[], None)?;
        let ts = std::slice::from_ref(&t);
        let polynomial = |a: &[Q]| {
            self.add_(
                a.iter()
                    .enumerate()
                    .map(|(i, c)| {
                        self.mul_(vec![
                            self.rational_expr(c),
                            self.pow_(&t, &self.int(i as i64)),
                        ])
                    })
                    .collect(),
            )
        };
        let modulus = polynomial(q);
        if q.len() > 5 {
            let roots =
                self.roots_expr(&modulus, ts, bela_polytools::roots::RootsOpts::default())?;
            let found: usize = roots
                .map(|r| self.roots_merge(r))
                .iter()
                .flatten()
                .map(|(_, multiplicity)| multiplicity)
                .sum();
            if found + 1 != q.len() {
                return Ok(None);
            }
        }
        let mut sum = vec![];
        for (d, b) in root_coefficients(n, q, j)?.iter().enumerate() {
            let ascending: Vec<Q> = b
                .iter()
                .rev()
                .map(|c| linear(std::slice::from_ref(c)).0)
                .collect();
            let kd = self.pow_(k, &self.int(d as i64));
            sum.push(self.mul_(vec![polynomial(&ascending), kd]));
        }
        let term = self.mul_(vec![self.add_(sum), self.pow_(&t, &self.neg_(k))]);
        let function = self.lambda1(&t, &term)?;
        Ok(Some(self.rootsum_new(
            &modulus,
            Some(&function),
            Some(&t),
            true,
            false,
            false,
        )?))
    }
    fn rational_expr(&self, q: &Q) -> Expr {
        self.number(bela_core::Number::from_big_rational(q.clone()))
    }
}
