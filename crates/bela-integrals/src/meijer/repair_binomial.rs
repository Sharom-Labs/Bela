//! bela correction (not in SymPy 1.14): the binomial repair for a
//! Meijer-G antiderivative that branch_check.rs found wrong.
//!
//! For `f = k*x**m*(a + b*x**n)**p` with `m + 1 + n*(p + 1) = 0` and
//! `m != -1`,
//!
//! ```text
//! F = k*x**(m + 1)*(a + b*x**n)**(p + 1)/((m + 1)*a)
//! ```
//!
//! since `d/dx(x**(m+1)*(a + b*x**n)**(p+1)) = x**m*(a + b*x**n)**p*((m + 1)*a
//! + (m + 1 + n*(p + 1))*b*x**n)`. That uses only `u**(p + 1) = u*u**p` and
//! `(u**q)' = q*u**(q - 1)*u'` for principal powers, so `F` is right on the
//! whole plane off the cuts of `f` itself, for every `a != 0` and `b`. Like
//! SymPy's generic results (`log(x)/a`), the raw repair is not guarded for
//! `a = 0`. The indefinite-only guard below fills selected such cases without
//! changing definite integration, which must account for poles between the
//! endpoints rather than simply evaluating a local primitive.
//! meijerint lifts `x` to a polar number: `1/sqrt(1 + 1/x**2)` gets
//! `sqrt(x**2 + 1)`, wrong for every `x < 0`, and `1/sqrt(1 - 1/x**2)` gets
//! `Piecewise((sqrt(x**2 - 1), Abs(x**2) > 1), (I*sqrt(1 - x**2), True))`,
//! both pieces wrong for `x < 0` (docs/known-differences-index.md, bug 9). The repair
//! gives `x*sqrt(1 + 1/x**2)` and `x*sqrt(1 - 1/x**2)`.
use super::*;
use crate::assume::facts;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::rationaltools::RatintFlags;

/// Integrate a local homogeneous term. `numerator` includes the factor of
/// x that raises the integrand's local degree by one.
fn homogeneous_primitive(c: &Context, x: &Expr, numerator: Expr, degree: &Expr) -> Expr {
    if degree.is_zero() {
        c.mul_(vec![numerator, c.func_(Func::Log, vec![x.clone()])])
    } else {
        c.div_(&numerator, degree)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerRepairBinomialContextInternal {
    /// `(k, m, a, b, n, p)` for `f = k*x**m*(a + b*x**n)**p` with rational
    /// `m`, `n`, `p` (`n != 0`, `p` not an integer) and `a`, `b`, `k` free
    /// of `x`, or None.
    fn meijer_binomial_parts(&self, f: &Expr, x: &Expr) -> Result<Option<[Expr; 6]>>;
    /// The binomial repair (see the module comment), or None.
    fn meijer_repair_binomial(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// Recover a nonresonant binomial primitive without splitting a principal power.
    fn meijer_repair_binomial_phase(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// Recover a resonant binomial using a rational substitution.
    fn meijer_repair_binomial_resonance(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// Fill zero-parameter fibers in the indefinite radical repairs.
    fn meijer_guard_indefinite_binomial(&self, f: &Expr, x: &Expr, primitive: Expr)
    -> Result<Expr>;
}

impl MeijerRepairBinomialContextInternal for crate::Context {
    fn meijer_binomial_parts(&self, f: &Expr, x: &Expr) -> Result<Option<[Expr; 6]>> {
        let rational =
            |e: &Expr| matches!(e.node(), Node::Number(_)) && facts(e).rational() == Some(true);
        let mut m = self.zero();
        let mut binomial = None;
        let mut rest = vec![];
        for factor in self.make_mul_args(f) {
            if !super::super::has(&factor, x) {
                rest.push(factor);
                continue;
            }
            if factor == *x {
                m = self.add_(vec![m, self.one()]);
                continue;
            }
            let Node::Pow([base, e]) = factor.node() else {
                return Ok(None);
            };
            if !rational(e) {
                return Ok(None);
            }
            if base == x {
                m = self.add_(vec![m, e.clone()]);
                continue;
            }
            if binomial.is_some() || super::rewrite::integer(e).is_some() {
                return Ok(None);
            }
            binomial = Some((base.clone(), e.clone()));
        }
        let Some((base, p)) = binomial else {
            return Ok(None);
        };
        let terms = self.make_add_args(&base);
        let (constant, varying): (Vec<Expr>, Vec<Expr>) =
            terms.into_iter().partition(|t| !super::super::has(t, x));
        let [term] = varying.as_slice() else {
            return Ok(None);
        };
        let a = self.add_(constant);
        if a.is_zero() {
            return Ok(None);
        }
        let (b, n) = self.as_coeff_exponent(term, x)?;
        if super::super::has(&b, x) || !rational(&n) || n.is_zero() || b.is_zero() {
            return Ok(None);
        }
        Ok(Some([self.mul_(rest), m, a, b, n, p]))
    }
    fn meijer_repair_binomial(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let Some([k, m, a, b, n, p]) = self.meijer_binomial_parts(f, x)? else {
            return Ok(None);
        };
        let m1 = self.add_(vec![m, self.one()]);
        let p1 = self.add_(vec![p, self.one()]);
        if m1.is_zero()
            || !self
                .add_(vec![m1.clone(), self.mul_(vec![n.clone(), p1.clone()])])
                .is_zero()
        {
            return Ok(None);
        }
        let base = self.add_(vec![a.clone(), self.mul_(vec![b, self.pow_(x, &n)])]);
        Ok(Some(self.div_(
            &self.mul_(vec![k, self.pow_(x, &m1), self.pow_(&base, &p1)]),
            &self.mul_(vec![m1, a]),
        )))
    }
    fn meijer_repair_binomial_phase(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if !crate::assume::commutes(f) {
            return Ok(None);
        }
        let Some([k, m, a, b, n, p]) = self.meijer_binomial_parts(f, x)? else {
            return Ok(None);
        };
        let m1 = self.add2_(&m, &self.one());
        let rho = self.div_(&m1, &n);
        if facts(&rho).integer() == Some(true) && facts(&rho).nonpositive() == Some(true) {
            // rho = 0 needs a logarithmic primitive; the other excluded
            // values put a pole in the lower hypergeometric parameter.
            return Ok(None);
        }

        let term = self.mul_(vec![b, self.pow_(x, &n)]);
        let base = self.add2_(&a, &term);
        let t = self.div_(&term, &a);
        let unit = self.add2_(&self.one(), &t);
        let rho1 = self.add2_(&rho, &self.one());
        let h = self.hyper_new(&[self.neg_(&p), rho], &[rho1], &self.neg_(&t), true)?;
        let xp = self.pow_(x, &m1);

        // The hypergeometric primitive differentiates to x**m * unit**p:
        // termwise differentiation cancels (rho)_j/(rho+1)_j. The ratio
        // base**p/unit**p has logarithmic derivative zero wherever both
        // branches are analytic, because base = a*unit. Keep the ratio
        // intact: a**p would pick just one phase for all x.
        let generic = self.div_(
            &self.mul_(vec![k.clone(), xp.clone(), self.pow_(&base, &p), h]),
            &self.mul_(vec![m1.clone(), self.pow_(&unit, &p)]),
        );
        if facts(&a).zero() == Some(false) {
            return Ok(Some(generic));
        }

        // When a = 0 the integrand is locally homogeneous. Again keep
        // (b*x**n)**p intact rather than choosing a branch for b**p*x**(n*p).
        let degree = self.add2_(&m1, &self.mul_(vec![n, p.clone()]));
        let homogeneous = self.mul_(vec![k, xp, self.pow_(&term, &p)]);
        let zero_fiber = homogeneous_primitive(self, x, homogeneous, &degree);
        let guard = self.relational(crate::expr::Compound::Unequality, &a, &self.zero())?;
        Ok(Some(self.piecewise(
            vec![(generic, guard), (zero_fiber, self.special(Special::True))],
            true,
        )))
    }
    fn meijer_repair_binomial_resonance(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        use super::rewrite::integer;
        if !crate::assume::commutes(f) {
            return Ok(None);
        }
        let Some([k, m, a, b, n, p]) = self.meijer_binomial_parts(f, x)? else {
            return Ok(None);
        };
        let m1 = self.add2_(&m, &self.one());
        let Some(rho @ -4..=0) = integer(&self.div_(&m1, &n)) else {
            return Ok(None);
        };
        let (num, den) = self.as_numer_denom(&p);
        let (Some(num @ -32..=32), Some(d @ 2..=8)) = (integer(&num), integer(&den)) else {
            return Ok(None);
        };
        // With u = b*x**n/a and y = (1+u)**(1/d), the normalized primitive
        // is (b/a)**(-rho)/n times the rational primitive of
        // d*y**(num+d-1)/(y**d-1)**(1-rho). The coefficients of that
        // rational function are exact integers. Bound its degree before
        // rational integration; no unbounded expansion in a user's powers.
        let y = self.dummy(Some("y"), &[], None)?;
        let yd = self.pow_(&y, &den);
        let rational = self.div_(
            &self.mul_(vec![den, self.pow_(&y, &self.int(num + d - 1))]),
            &self.pow_(&self.sub_(&yd, &self.one()), &self.int(1 - rho)),
        );
        let flags = RatintFlags {
            real: Some(false),
            ..Default::default()
        };
        let Ok(primitive) = self.ratint(&rational, &y, &flags) else {
            return Ok(None);
        };
        let term = self.mul_(vec![b.clone(), self.pow_(x, &n)]);
        let base = self.add2_(&a, &term);
        let unit = self.add2_(&self.one(), &self.div_(&term, &a));
        let primitive = self.subs(&primitive, &y, &self.pow_(&unit, &self.mj_rat(1, d)))?;
        // Restore the original principal-power phase, with zero logarithmic
        // derivative wherever both powers are analytic.
        let generic = self.div_(
            &self.mul_(vec![
                k.clone(),
                self.pow_(&self.div_(&b, &a), &self.int(-rho)),
                self.pow_(&base, &p),
                primitive,
            ]),
            &self.mul_(vec![n.clone(), self.pow_(&unit, &p)]),
        );
        let xk = self.mul_(vec![k, self.pow_(x, &m1)]);
        let degree_a0 = self.add2_(&m1, &self.mul_(vec![n, p.clone()]));
        let fiber_a0 = homogeneous_primitive(
            self,
            x,
            self.mul_(vec![xk.clone(), self.pow_(&term, &p)]),
            &degree_a0,
        );
        let fiber_b0 = homogeneous_primitive(self, x, self.mul_(vec![xk, self.pow_(&a, &p)]), &m1);
        let eq_zero = |c| self.relational(crate::expr::Compound::Equality, c, &self.zero());
        Ok(Some(self.piecewise(
            vec![
                (fiber_a0, eq_zero(&a)?),
                (fiber_b0, eq_zero(&b)?),
                (generic, self.special(Special::True)),
            ],
            true,
        )))
    }
    fn meijer_guard_indefinite_binomial(
        &self,
        f: &Expr,
        x: &Expr,
        primitive: Expr,
    ) -> Result<Expr> {
        let Some([k, m, a, b, n, p]) = self.meijer_binomial_parts(f, x)? else {
            return Ok(primitive);
        };
        // Use a single local logarithmic primitive rather than splicing
        // atanh and acoth along an artificial unit-modulus seam.
        let log_radical = k.is_one()
            && m == self.int(-1)
            && b.is_one()
            && n == self.int(2)
            && p == self.mj_rat(-1, 2)
            && matches!(primitive.node(), Node::Func(Func::Piecewise, _))
            && (a == self.int(3)
                || matches!(a.node(), Node::Pow([base, power])
                if matches!(base.node(), Node::Symbol(_)) && (*power == self.int(2) || *power == self.int(3))));
        if log_radical {
            let half = self.mj_rat(1, 2);
            let x2 = self.pow_(x, &n);
            let root = self.pow_(&self.add_(vec![x2.clone(), a.clone()]), &half);
            let c = self.pow_(&a, &half);
            let ratio = self.div_(&self.sub_(&root, &c), &self.add_(vec![root, c.clone()]));
            let logarithm = self.func_(Func::Log, vec![ratio]);
            let generic = self.div_(&logarithm, &self.mul_(vec![self.int(2), c]));
            if facts(&a).zero() == Some(false) {
                return Ok(generic);
            }
            let fallback = self.div_(&self.int(-1), &self.pow_(&x2, &half));
            let guard = self.relational(crate::expr::Compound::Unequality, &a, &self.zero())?;
            return Ok(self.piecewise(
                vec![(generic, guard), (fallback, self.special(Special::True))],
                true,
            ));
        }
        let ordinary = m.is_zero() && b.is_one() && n == self.int(2) && p == self.mj_rat(-3, 2);
        let reciprocal =
            m.is_zero() && b == self.int(-1) && n == self.int(-2) && p == self.mj_rat(-1, 2);
        let weighted =
            m == self.int(-4) && b.is_one() && n == self.int(2) && p == self.mj_rat(1, 2);
        let square = if weighted { self.neg_(&a) } else { a.clone() };
        if !(ordinary || reciprocal || weighted)
            || !matches!(k.node(), Node::Number(_))
            || facts(&k).rational() != Some(true)
            || facts(&a).zero().is_some()
            || !matches!(square.node(), Node::Pow([base, power]) if power == &self.int(2) && matches!(base.node(), Node::Symbol(_)))
            || self.meijer_repair_binomial(f, x)?.as_ref() != Some(&primitive)
        {
            return Ok(primitive);
        }
        // At a=0 the integrand is locally homogeneous of degree -1-n
        // by resonance. Do not denest the principal power.
        let radical = self.pow_(&self.mul_(vec![b, self.pow_(x, &n)]), &p);
        let zero_fiber = self.div_(
            &self.mul_(vec![
                k,
                self.pow_(x, &self.add_(vec![m, self.one()])),
                radical,
            ]),
            &self.neg_(&n),
        );
        let nonzero = self.relational(crate::expr::Compound::Unequality, &a, &self.zero())?;
        Ok(self.piecewise(
            vec![
                (primitive, nonzero),
                (zero_fiber, self.special(Special::True)),
            ],
            true,
        ))
    }
}
