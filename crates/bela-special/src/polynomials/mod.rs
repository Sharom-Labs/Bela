//! The orthogonal `Function` classes of
//! `sympy/functions/special/polynomials.py` (`jacobi`, `gegenbauer`,
//! `chebyshevt`, `chebyshevu`, their roots, `legendre`, `assoc_legendre`,
//! `hermite`, `hermite_prob`, `laguerre` and `assoc_laguerre`): each
//! `eval`, `fdiff` and `_eval_conjugate`.
//!
//! What needs `Sum` or `hyper` (the derivatives in the parameters, the
//! `Sum` rewrites and `jacobi(n, a, b, 0)`) is in `sums`. Polynomial
//! generators live in bela-polytools; shared metadata stays in the kernel.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::assume::facts;
use crate::build::func::raise_eval;
use crate::error::Error;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::number::Number;

mod continuation;
mod float_eval;
pub mod sums;

pub use crate::orthopoly_data::OrthoKind;

/// SymPy's `is_Number`: numbers, `oo`, `-oo` and `nan` (not `zoo`).
fn is_number_class(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Number(_)
            | Node::Special(Special::Infinity | Special::NegativeInfinity | Special::NaN)
    )
}

fn is_special(e: &Expr, s: Special) -> bool {
    matches!(e.node(), Node::Special(t) if *t == s)
}

/// The `TypeError` of `bool(rel)` for an undecided relational, as it
/// leaves `Function.__new__`: SymPy's cache wrapper calls `startswith` on
/// the lazy message and fails.
fn lazy_message_error() -> Error {
    Error::Attribute("'LazyExceptionMessage' object has no attribute 'startswith'".into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolynomialsContext {
    /// The orthogonal function rewrites (including the two Hermite conventions).
    fn orthopoly_rewrite(
        &self,
        f: Func,
        args: &[Expr],
        target: bela_core::rewrite::Target,
    ) -> Result<Option<Expr>>;
    /// The `eval` classmethods of `polynomials.py`.
    fn eval_orthopoly(&self, f: Func, args: &[Expr]) -> Option<Expr>;
    /// `fdiff(i + 1)` of an orthogonal polynomial: `None` for
    /// `ArgumentIndexError` (an unevaluated `Derivative`).
    fn orthopoly_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Result<Option<Expr>>;
    /// `_eval_conjugate`: the conjugates of every argument but the index
    /// (`None` for the roots, which have none).
    fn orthopoly_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `jacobi_normalized(n, a, b, x)`.
    fn jacobi_normalized(&self, n: &Expr, a: &Expr, b: &Expr, x: &Expr) -> Result<Expr>;
}

impl PolynomialsContext for crate::Context {
    fn orthopoly_rewrite(
        &self,
        f: Func,
        args: &[Expr],
        target: bela_core::rewrite::Target,
    ) -> Result<Option<Expr>> {
        use bela_core::rewrite::Target;
        match (f, target) {
            (_, Target::Sum | Target::Polynomial) => self.orthopoly_as_sum(f, args),
            (Func::Hermite, Target::HermiteProb) => {
                let (n, x) = (&args[0], &args[1]);
                let s2 = self.pow_(&self.int(2), &self.half());
                let h = self.func_(Func::HermiteProb, vec![n.clone(), self.o_mul(x, &s2)]);
                Ok(Some(self.o_mul(&self.pow_(&s2, n), &h)))
            }
            (Func::HermiteProb, Target::Hermite) => {
                let (n, x) = (&args[0], &args[1]);
                let s2 = self.pow_(&self.int(2), &self.half());
                let h = self.func_(Func::Hermite, vec![n.clone(), self.div_(x, &s2)]);
                Ok(Some(self.o_mul(&self.pow_(&s2, &self.neg_(n)), &h)))
            }
            _ => Ok(None),
        }
    }
    fn eval_orthopoly(&self, f: Func, args: &[Expr]) -> Option<Expr> {
        let r = match f {
            Func::Jacobi => self.eval_jacobi(&args[0], &args[1], &args[2], &args[3]),
            Func::Gegenbauer => self.eval_gegenbauer(&args[0], &args[1], &args[2]),
            Func::ChebyshevT => self.eval_chebyshevt(&args[0], &args[1]),
            Func::ChebyshevU => self.eval_chebyshevu(&args[0], &args[1]),
            Func::ChebyshevTRoot | Func::ChebyshevURoot => {
                self.eval_chebyshev_root(f == Func::ChebyshevURoot, &args[0], &args[1])
            }
            Func::Legendre => self.eval_legendre(&args[0], &args[1]),
            Func::AssocLegendre => self.eval_assoc_legendre(&args[0], &args[1], &args[2]),
            Func::Hermite => self.eval_hermite(false, &args[0], &args[1]),
            Func::HermiteProb => self.eval_hermite(true, &args[0], &args[1]),
            Func::Laguerre => self.eval_laguerre(&args[0], &args[1]),
            Func::AssocLaguerre => self.eval_assoc_laguerre(&args[0], &args[1], &args[2]),
            _ => unreachable!("not an orthogonal polynomial"),
        };
        match r {
            Ok(r) => r,
            Err(e) => {
                // Reported by `Context::func`, or when the result of `subs` and
                // the like reaches the caller.
                raise_eval(e.clone());
                crate::build::defer_error(e);
                None
            }
        }
    }
    fn orthopoly_fdiff(&self, f: Func, a: &[Expr], i: usize) -> Result<Option<Expr>> {
        let one = self.one();
        let two = self.int(2);
        let last = a.len() - 1;
        Ok(Some(match (f, i) {
            (Func::ChebyshevTRoot | Func::ChebyshevURoot, _) => return Ok(None),
            (_, 0) => return Ok(None),
            (Func::Jacobi, 1 | 2) | (Func::Gegenbauer | Func::AssocLaguerre, 1) => {
                return self.orthopoly_param_fdiff(f, a, i).map(Some);
            }
            (Func::AssocLegendre, 1) => return Ok(None),
            (_, j) if j != last => return Ok(None),
            (Func::Jacobi, _) => {
                // S.Half * (a + b + n + 1) * jacobi(n - 1, a + 1, b + 1, x)
                let (n, p, q, x) = (&a[0], &a[1], &a[2], &a[3]);
                let s = self.o_add(&self.o_add(&self.o_add(p, q), n), &one);
                let j = self.o_f(
                    Func::Jacobi,
                    &[
                        &self.sub_(n, &one),
                        &self.o_add(p, &one),
                        &self.o_add(q, &one),
                        x,
                    ],
                );
                self.o_mul(&self.o_mul(&self.half(), &s), &j)
            }
            (Func::Gegenbauer, _) => {
                // 2*a*gegenbauer(n - 1, a + 1, x)
                let (n, p, x) = (&a[0], &a[1], &a[2]);
                let g = self.o_f(
                    Func::Gegenbauer,
                    &[&self.sub_(n, &one), &self.o_add(p, &one), x],
                );
                self.o_mul(&self.o_mul(&two, p), &g)
            }
            (Func::ChebyshevT, _) => {
                // n * chebyshevu(n - 1, x)
                let (n, x) = (&a[0], &a[1]);
                self.o_mul(n, &self.o_f(Func::ChebyshevU, &[&self.sub_(n, &one), x]))
            }
            (Func::ChebyshevU, _) => {
                // ((n + 1) * chebyshevt(n + 1, x) - x * chebyshevu(n, x)) / (x**2 - 1)
                let (n, x) = (&a[0], &a[1]);
                let n1 = self.o_add(n, &one);
                let t = self.o_mul(&n1, &self.o_f(Func::ChebyshevT, &[&n1, x]));
                let u = self.o_mul(x, &self.o_f(Func::ChebyshevU, &[n, x]));
                let d = self.sub_(&self.o_pow(x, &two), &one);
                self.div_(&self.sub_(&t, &u), &d)
            }
            (Func::Legendre, _) => {
                // n/(x**2 - 1)*(x*legendre(n, x) - legendre(n - 1, x))
                let (n, x) = (&a[0], &a[1]);
                let d = self.sub_(&self.o_pow(x, &two), &one);
                let l1 = self.o_mul(x, &self.o_f(Func::Legendre, &[n, x]));
                let l2 = self.o_f(Func::Legendre, &[&self.sub_(n, &one), x]);
                self.o_mul(&self.div_(n, &d), &self.sub_(&l1, &l2))
            }
            (Func::AssocLegendre, _) => {
                // 1/(x**2 - 1)*(x*n*assoc_legendre(n, m, x)
                //     - (m + n)*assoc_legendre(n - 1, m, x))
                let (n, m, x) = (&a[0], &a[1], &a[2]);
                let d = self.sub_(&self.o_pow(x, &two), &one);
                let l1 = self.o_mul(
                    &self.o_mul(x, n),
                    &self.o_f(Func::AssocLegendre, &[n, m, x]),
                );
                let l2 = self.o_mul(
                    &self.o_add(m, n),
                    &self.o_f(Func::AssocLegendre, &[&self.sub_(n, &one), m, x]),
                );
                self.o_mul(&self.div_(&one, &d), &self.sub_(&l1, &l2))
            }
            (Func::Hermite, _) => {
                // 2*n*hermite(n - 1, x)
                let (n, x) = (&a[0], &a[1]);
                let h = self.o_f(Func::Hermite, &[&self.sub_(n, &one), x]);
                self.o_mul(&self.o_mul(&two, n), &h)
            }
            (Func::HermiteProb, _) => {
                // n*hermite_prob(n-1, x)
                let (n, x) = (&a[0], &a[1]);
                self.o_mul(n, &self.o_f(Func::HermiteProb, &[&self.sub_(n, &one), x]))
            }
            (Func::Laguerre, _) => {
                // -assoc_laguerre(n - 1, 1, x)
                let (n, x) = (&a[0], &a[1]);
                let l = self.o_f(Func::AssocLaguerre, &[&self.sub_(n, &one), &one, x]);
                self.neg_(&l)
            }
            (Func::AssocLaguerre, _) => {
                // -assoc_laguerre(n - 1, alpha + 1, x)
                let (n, al, x) = (&a[0], &a[1], &a[2]);
                let l = self.o_f(
                    Func::AssocLaguerre,
                    &[&self.sub_(n, &one), &self.o_add(al, &one), x],
                );
                self.neg_(&l)
            }
            _ => unreachable!("not an orthogonal polynomial"),
        }))
    }
    fn orthopoly_conjugate(&self, f: Func, a: &[Expr]) -> Option<Expr> {
        if matches!(f, Func::ChebyshevTRoot | Func::ChebyshevURoot) {
            return None;
        }
        let mut args = vec![a[0].clone()];
        args.extend(a[1..].iter().map(|x| self.conjugate_(x)));
        Some(self.func_(f, args))
    }
    fn jacobi_normalized(&self, n: &Expr, a: &Expr, b: &Expr, x: &Expr) -> Result<Expr> {
        self.check_all([n, a, b, x])?;
        let _ = crate::build::func::take_eval_error();
        let one = self.one();
        let gamma = |e: &Expr| self.o_f(Func::Gamma, &[e]);
        // (S(2)**(a + b + 1) * (gamma(n + a + 1) * gamma(n + b + 1))
        //  / (2*n + a + b + 1) / (factorial(n) * gamma(n + a + b + 1)))
        let ab1 = self.o_add(&self.o_add(a, b), &one);
        let t = self.o_pow(&self.int(2), &ab1);
        let g = self.o_mul(
            &gamma(&self.o_add(&self.o_add(n, a), &one)),
            &gamma(&self.o_add(&self.o_add(n, b), &one)),
        );
        let t = self.o_mul(&t, &g);
        let d1 = self.o_add(
            &self.o_add(&self.o_add(&self.o_mul(&self.int(2), n), a), b),
            &one,
        );
        let t = self.div_(&t, &d1);
        let d2 = self.o_mul(
            &self.o_f(Func::Factorial, &[n]),
            &gamma(&self.o_add(&self.o_add(&self.o_add(n, a), b), &one)),
        );
        let nfactor = self.div_(&t, &d2);
        let j = self.o_f(Func::Jacobi, &[n, a, b, x]);
        let r = self.div_(&j, &self.o_pow(&nfactor, &self.half()));
        match crate::build::func::take_eval_error() {
            Some(e) => Err(e),
            None => Ok(r),
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolynomialsContextInternal {
    fn o_add(&self, a: &Expr, b: &Expr) -> Expr;
    fn o_mul(&self, a: &Expr, b: &Expr) -> Expr;
    fn o_pow(&self, a: &Expr, b: &Expr) -> Expr;
    fn o_f(&self, f: Func, args: &[&Expr]) -> Expr;
    fn o_sqrt_pi(&self) -> Expr;
    /// `S.NegativeOne**n`.
    fn o_sign(&self, n: &Expr) -> Expr;
    /// `bool(lhs < rhs)` and the others, as `Function.__new__` reports an
    /// undecided relational.
    fn o_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool>;
    /// `cls._eval_at_order(n, x)`: `cls._ortho_poly(int(n), _x).subs(_x, x)`
    /// for a nonnegative integer `n`, else `None`.
    fn ortho_at_order(&self, kind: OrthoKind, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// SymPy's module-level `_x = Dummy('x')` of `polynomials.py` (any
    /// fresh dummy: it is substituted away).
    fn ortho_dummy(&self) -> Expr;
    /// `jacobi.eval(n, a, b, x)`.
    fn eval_jacobi(&self, n: &Expr, a: &Expr, b: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `gegenbauer.eval(n, a, x)`.
    fn eval_gegenbauer(&self, n: &Expr, a: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `chebyshevt.eval(n, x)`.
    fn eval_chebyshevt(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// The values of `chebyshevt` and `chebyshevu` at `0`, `1` and `oo`.
    fn cheb_special(&self, n: &Expr, x: &Expr, second: bool) -> Option<Expr>;
    /// `chebyshevu.eval(n, x)`.
    fn eval_chebyshevu(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `chebyshevt_root.eval(n, k)` and `chebyshevu_root.eval(n, k)`.
    fn eval_chebyshev_root(&self, second: bool, n: &Expr, k: &Expr) -> Result<Option<Expr>>;
    /// `legendre.eval(n, x)`.
    fn eval_legendre(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `assoc_legendre.eval(n, m, x)`.
    fn eval_assoc_legendre(&self, n: &Expr, m: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `hermite.eval(n, x)` and `hermite_prob.eval(n, x)`.
    fn eval_hermite(&self, prob: bool, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `laguerre.eval(n, x)`.
    fn eval_laguerre(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>>;
    /// `assoc_laguerre.eval(n, alpha, x)`.
    fn eval_assoc_laguerre(&self, n: &Expr, alpha: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

impl PolynomialsContextInternal for crate::Context {
    fn o_add(&self, a: &Expr, b: &Expr) -> Expr {
        self.add2_(a, b)
    }
    fn o_mul(&self, a: &Expr, b: &Expr) -> Expr {
        self.mul_(vec![a.clone(), b.clone()])
    }
    fn o_pow(&self, a: &Expr, b: &Expr) -> Expr {
        self.pow_(a, b)
    }
    fn o_f(&self, f: Func, args: &[&Expr]) -> Expr {
        self.func_(f, args.iter().map(|a| (*a).clone()).collect())
    }
    fn o_sqrt_pi(&self) -> Expr {
        self.pow_(&self.special(Special::Pi), &self.half())
    }
    fn o_sign(&self, n: &Expr) -> Expr {
        self.pow_(&self.int(-1), n)
    }
    fn o_truth(&self, k: Compound, lhs: &Expr, rhs: &Expr) -> Result<bool> {
        let r = self.relational(k, lhs, rhs)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(lazy_message_error()),
        }
    }
    fn ortho_at_order(&self, kind: OrthoKind, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        // `n.is_integer and n >= 0`: a Float is an integer only when zero.
        let n = match n.as_number() {
            Some(Number::Integer(i)) if !i.is_negative() => n.clone(),
            Some(Number::Float(f)) if f.is_zero() => self.zero(),
            _ => return Ok(None),
        };
        let n = &n;
        let d = self.ortho_dummy();
        // `laguerre_poly(n, _x)` has `alpha=0`.
        let params = if kind == OrthoKind::Laguerre {
            vec![self.zero()]
        } else {
            vec![]
        };
        // Substituting a Float into expanded terms rounds each one before
        // adding; near a root it can even change the sign. A Float is an
        // exact dyadic input here, so evaluate at that point and round once.
        let p = self.named_poly_expr(kind, n, Some(&d), &params)?;
        if let Some(Number::Float(f)) = x.as_number() {
            if p.as_number().is_some() {
                return Ok(Some(p));
            }
            let m = f.mpf();
            let span = m
                .exp
                .to_i64()
                .map(|e| e.unsigned_abs().saturating_add(m.bc as u64));
            let order = match n.as_number() {
                Some(Number::Integer(i)) => i.to_i64().unwrap_or(i64::MAX) as u64,
                _ => unreachable!("order was normalized to an integer"),
            };
            if span.is_some_and(|span| span.saturating_mul(order) <= 262_144)
                && let Ok((num, den)) = bela_mp::mpf::to_rational(m)
            {
                let exact = self.subs_(&p, &d, &self.rat(num.into(), den.into()))?;
                return Ok(exact
                    .as_number()
                    .map(|n| self.number(Number::Float(n.to_float(f.prec())))));
            }
            return Ok(float_eval::rounded_wide(self, &p, &d, f));
        }
        self.subs_(&p, &d, x).map(Some)
    }
    fn ortho_dummy(&self) -> Expr {
        self.dummy(Some("x"), &[], None).expect("a dummy")
    }
    fn eval_jacobi(&self, n: &Expr, a: &Expr, b: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if is_number_class(n) && continuation::needed(n) && facts(n).negative() != Some(true) {
            // The polynomial generator converts the degree to an integer.
            // Leave fractional degrees for the numerical continuation; it
            // refuses negative ones.
            return Ok(None);
        }
        let half = self.half();
        let one = self.one();
        let rf = |p: &Expr, q: &Expr| self.o_f(Func::RisingFactorial, &[p, q]);
        if a == b {
            if *a == self.rat((-1).into(), 2.into()) {
                // RisingFactorial(S.Half, n) / factorial(n) * chebyshevt(n, x)
                let t = self.div_(&rf(&half, n), &self.o_f(Func::Factorial, &[n]));
                return Ok(Some(self.o_mul(&t, &self.o_f(Func::ChebyshevT, &[n, x]))));
            }
            if facts(a).zero() == Some(true) {
                return Ok(Some(self.o_f(Func::Legendre, &[n, x])));
            }
            if *a == half {
                let t = self.div_(
                    &rf(&self.rat(3.into(), 2.into()), n),
                    &self.o_f(Func::Factorial, &[&self.o_add(n, &one)]),
                );
                return Ok(Some(self.o_mul(&t, &self.o_f(Func::ChebyshevU, &[n, x]))));
            }
            // RisingFactorial(a + 1, n) / RisingFactorial(2*a + 1, n)
            //     * gegenbauer(n, a + S.Half, x)
            let t = self.div_(
                &rf(&self.o_add(a, &one), n),
                &rf(&self.o_add(&self.o_mul(&self.int(2), a), &one), n),
            );
            let g = self.o_f(Func::Gegenbauer, &[n, &self.o_add(a, &half), x]);
            return Ok(Some(self.o_mul(&t, &g)));
        }
        if *b == self.neg_(a) {
            // gamma(n + a + 1) / gamma(n + 1) * (1 + x)**(a/2) / (1 - x)**(a/2)
            //     * assoc_legendre(n, -a, x)
            let g1 = self.o_f(Func::Gamma, &[&self.o_add(&self.o_add(n, a), &one)]);
            let g2 = self.o_f(Func::Gamma, &[&self.o_add(n, &one)]);
            let a2 = self.div_(a, &self.int(2));
            let t = self.o_mul(&self.div_(&g1, &g2), &self.o_pow(&self.o_add(&one, x), &a2));
            let t = self.div_(&t, &self.o_pow(&self.sub_(&one, x), &a2));
            let l = self.o_f(Func::AssocLegendre, &[n, &self.neg_(a), x]);
            return Ok(Some(self.o_mul(&t, &l)));
        }
        if !is_number_class(n) {
            if facts(n).integer() != Some(false) && self.could_extract_minus_sign(x) {
                let j = self.o_f(Func::Jacobi, &[n, b, a, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &j)));
            }
            if facts(x).zero() == Some(true) {
                return Ok(Some(self.jacobi_at_zero(n, a, b)));
            }
            if *x == one {
                let t = rf(&self.o_add(a, &one), n);
                return Ok(Some(self.div_(&t, &self.o_f(Func::Factorial, &[n]))));
            }
            if is_special(x, Special::Infinity) && facts(n).positive() == Some(true) {
                let s = self.o_add(&self.o_add(a, b), &self.o_mul(&self.int(2), n));
                if facts(&s).integer() == Some(true) {
                    return Err(Error::InvalidArgument(
                        "Error. a + b + 2*n should not be an integer.".into(),
                    ));
                }
                let t = rf(&self.o_add(&self.o_add(&self.o_add(a, b), n), &one), n);
                return Ok(Some(self.o_mul(&t, &self.special(Special::Infinity))));
            }
            return Ok(None);
        }
        self.named_poly_expr(OrthoKind::Jacobi, n, Some(x), &[a.clone(), b.clone()])
            .map(Some)
    }
    fn eval_gegenbauer(&self, n: &Expr, a: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if is_number_class(n) && continuation::needed(n) {
            // The polynomial generator converts the degree to an integer.
            // Leave fractional degrees for the numerical continuation.
            return Ok(None);
        }
        let one = self.one();
        let half = self.half();
        let pi = self.special(Special::Pi);
        let gamma = |e: &Expr| self.o_f(Func::Gamma, &[e]);
        if facts(n).negative() == Some(true) && !continuation::needed(n) {
            return Ok(Some(self.zero()));
        }
        if *a == half {
            return Ok(Some(self.o_f(Func::Legendre, &[n, x])));
        }
        if *a == one {
            return Ok(Some(self.o_f(Func::ChebyshevU, &[n, x])));
        }
        // C_n^(-1) vanishes only for n >= 3 (generating function
        // 1 - 2*x*r + r**2): a given integer order takes the polynomial
        // branch, giving 1, -2*x and 1 at n = 0, 1, 2. SymPy's 0 for a
        // symbolic order is kept, as documented in
        // docs/known-differences/constructors-apply-generic-parameter-values-at-special-parameters.md.
        if *a == self.int(-1) && crate::gamma::int_of(n).is_none() {
            return Ok((!bela_core::build::memo::profile::is_native()).then(|| self.zero()));
        }
        if !is_number_class(n) {
            let two_a = self.o_mul(&self.int(2), a);
            if *x == self.int(-1) {
                let re = self.o_f(Func::Re, &[a]);
                let gt = self.relational(Compound::StrictGreaterThan, &re, &half)?;
                if is_special(&gt, Special::True) {
                    return Ok(Some(self.zoo()));
                }
                // cos(S.Pi*(a+n)) * sec(S.Pi*a) * gamma(2*a+n)
                //     / (gamma(2*a) * gamma(n+1))
                let c = self.o_f(Func::Cos, &[&self.o_mul(&pi, &self.o_add(a, n))]);
                let s = self.o_f(Func::Sec, &[&self.o_mul(&pi, a)]);
                let t = self.o_mul(&self.o_mul(&c, &s), &gamma(&self.o_add(&two_a, n)));
                let d = self.o_mul(&gamma(&two_a), &gamma(&self.o_add(n, &one)));
                return Ok(Some(self.div_(&t, &d)));
            }
            if facts(n).integer() != Some(false) && self.could_extract_minus_sign(x) {
                let g = self.o_f(Func::Gegenbauer, &[n, a, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &g)));
            }
            if facts(x).zero() == Some(true) {
                // 2**n * sqrt(S.Pi) * gamma(a + S.Half*n)
                //     / (gamma((1 - n)/2) * gamma(n + 1) * gamma(a))
                let t = self.o_mul(&self.o_pow(&self.int(2), n), &self.o_sqrt_pi());
                let t = self.o_mul(&t, &gamma(&self.o_add(a, &self.o_mul(&half, n))));
                let g1 = gamma(&self.div_(&self.sub_(&one, n), &self.int(2)));
                let d = self.o_mul(&self.o_mul(&g1, &gamma(&self.o_add(n, &one))), &gamma(a));
                return Ok(Some(self.div_(&t, &d)));
            }
            if *x == one {
                let d = self.o_mul(&gamma(&two_a), &gamma(&self.o_add(n, &one)));
                return Ok(Some(self.div_(&gamma(&self.o_add(&two_a, n)), &d)));
            }
            if is_special(x, Special::Infinity) && facts(n).positive() == Some(true) {
                let t = self.o_f(Func::RisingFactorial, &[a, n]);
                return Ok(Some(self.o_mul(&t, &self.special(Special::Infinity))));
            }
            return Ok(None);
        }
        self.named_poly_expr(OrthoKind::Gegenbauer, n, Some(x), std::slice::from_ref(a))
            .map(Some)
    }
    fn eval_chebyshevt(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if !is_number_class(n) {
            // Reflection is a polynomial parity identity, not a
            // principal-branch identity for arbitrary degrees.
            if facts(n).integer() == Some(true) && self.could_extract_minus_sign(x) {
                let t = self.o_f(Func::ChebyshevT, &[n, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &t)));
            }
            if self.could_extract_minus_sign(n) {
                return Ok(Some(self.o_f(Func::ChebyshevT, &[&self.neg_(n), x])));
            }
            return Ok(self.cheb_special(n, x, false));
        }
        if facts(n).negative() == Some(true) {
            return self.ortho_at_order(OrthoKind::ChebyshevT, &self.neg_(n), x);
        }
        self.ortho_at_order(OrthoKind::ChebyshevT, n, x)
    }
    fn cheb_special(&self, n: &Expr, x: &Expr, second: bool) -> Option<Expr> {
        if facts(x).zero() == Some(true) {
            let pi = self.special(Special::Pi);
            let arg = self.o_mul(&self.o_mul(&self.half(), &pi), n);
            return Some(self.o_f(Func::Cos, &[&arg]));
        }
        if *x == self.one() {
            return Some(if second {
                self.o_add(&self.one(), n)
            } else {
                self.one()
            });
        }
        if is_special(x, Special::Infinity) {
            return Some(self.special(Special::Infinity));
        }
        None
    }
    fn eval_chebyshevu(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let two = self.int(2);
        if !is_number_class(n) {
            if facts(n).integer() != Some(false) && self.could_extract_minus_sign(x) {
                let u = self.o_f(Func::ChebyshevU, &[n, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &u)));
            }
            if self.could_extract_minus_sign(n) {
                if *n == self.int(-1) {
                    return Ok(Some(self.zero()));
                }
                let m = self.sub_(&self.neg_(n), &two);
                if !self.could_extract_minus_sign(&m) {
                    return Ok(Some(self.neg_(&self.o_f(Func::ChebyshevU, &[&m, x]))));
                }
            }
            return Ok(self.cheb_special(n, x, true));
        }
        if facts(n).negative() == Some(true) {
            // U_(-1) = 0, also at a Float order -1.0.
            if facts(&self.o_add(n, &self.one())).zero() == Some(true) {
                return Ok(Some(self.zero()));
            }
            let m = self.sub_(&self.neg_(n), &two);
            return match self.ortho_at_order(OrthoKind::ChebyshevU, &m, x)? {
                Some(r) => Ok(Some(self.neg_(&r))),
                // A noninteger order: SymPy negates None and raises
                // TypeError. U_(-n-2) = -U_n still holds; reflect only onto
                // a nonnegative order so the two never bounce.
                None if facts(&m).negative() == Some(true) => Ok(None),
                None => Ok(Some(self.neg_(&self.o_f(Func::ChebyshevU, &[&m, x])))),
            };
        }
        self.ortho_at_order(OrthoKind::ChebyshevU, n, x)
    }
    fn eval_chebyshev_root(&self, second: bool, n: &Expr, k: &Expr) -> Result<Option<Expr>> {
        // not ((0 <= k) and (k < n))
        let ok = self.o_truth(Compound::GreaterThan, k, &self.zero())?
            && self.o_truth(Compound::StrictLessThan, k, n)?;
        if !ok {
            return Err(Error::InvalidArgument(format!(
                "must have 0 <= k < n, got k = {} and n = {}",
                crate::display::to_str(k),
                crate::display::to_str(n)
            )));
        }
        let pi = self.special(Special::Pi);
        let one = self.one();
        let two = self.int(2);
        let arg = if second {
            // S.Pi*(k + 1)/(n + 1)
            self.div_(&self.o_mul(&pi, &self.o_add(k, &one)), &self.o_add(n, &one))
        } else {
            // S.Pi*(2*k + 1)/(2*n)
            let num = self.o_mul(&pi, &self.o_add(&self.o_mul(&two, k), &one));
            self.div_(&num, &self.o_mul(&two, n))
        };
        Ok(Some(self.o_f(Func::Cos, &[&arg])))
    }
    fn eval_legendre(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let one = self.one();
        if !is_number_class(n) {
            if bela_core::build::memo::profile::is_native()
                && matches!(
                    x.node(),
                    Node::Special(Special::Infinity | Special::NegativeInfinity)
                )
            {
                return Ok(None);
            }
            if facts(n).integer() != Some(false) && self.could_extract_minus_sign(x) {
                let l = self.o_f(Func::Legendre, &[n, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &l)));
            }
            let m = self.sub_(&self.neg_(n), &one);
            if self.could_extract_minus_sign(n) && !self.could_extract_minus_sign(&m) {
                return Ok(Some(self.o_f(Func::Legendre, &[&m, x])));
            }
            if facts(x).zero() == Some(true) {
                // sqrt(S.Pi)/(gamma(S.Half - n/2)*gamma(S.One + n/2))
                let n2 = self.div_(n, &self.int(2));
                let g1 = self.o_f(Func::Gamma, &[&self.sub_(&self.half(), &n2)]);
                let g2 = self.o_f(Func::Gamma, &[&self.o_add(&one, &n2)]);
                return Ok(Some(self.div_(&self.o_sqrt_pi(), &self.o_mul(&g1, &g2))));
            }
            if *x == one {
                return Ok(Some(one));
            }
            if is_special(x, Special::Infinity) {
                return Ok(Some(self.special(Special::Infinity)));
            }
            return Ok(None);
        }
        let n = if facts(n).negative() == Some(true) {
            self.sub_(&self.neg_(n), &one)
        } else {
            n.clone()
        };
        self.ortho_at_order(OrthoKind::Legendre, &n, x)
    }
    fn eval_assoc_legendre(&self, n: &Expr, m: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let one = self.one();
        let two = self.int(2);
        if self.could_extract_minus_sign(m) {
            // S.NegativeOne**(-m) * (factorial(m + n)/factorial(n - m))
            //     * assoc_legendre(n, -m, x)
            let nm = self.neg_(m);
            let f1 = self.o_f(Func::Factorial, &[&self.o_add(m, n)]);
            let f2 = self.o_f(Func::Factorial, &[&self.sub_(n, m)]);
            let t = self.o_mul(&self.o_sign(&nm), &self.div_(&f1, &f2));
            let l = self.o_f(Func::AssocLegendre, &[n, &nm, x]);
            return Ok(Some(self.o_mul(&t, &l)));
        }
        if *m == self.zero() {
            return Ok(Some(self.o_f(Func::Legendre, &[n, x])));
        }
        if *x == self.zero() {
            // 2**m*sqrt(S.Pi) / (gamma((1 - m - n)/2)*gamma(1 - (m - n)/2))
            let t = self.o_mul(&self.o_pow(&two, m), &self.o_sqrt_pi());
            let g1 = self.o_f(
                Func::Gamma,
                &[&self.div_(&self.sub_(&self.sub_(&one, m), n), &two)],
            );
            let g2 = self.o_f(
                Func::Gamma,
                &[&self.sub_(&one, &self.div_(&self.sub_(m, n), &two))],
            );
            return Ok(Some(self.div_(&t, &self.o_mul(&g1, &g2))));
        }
        // `n.is_integer`: a Float zero is an integer too (`Float(0.0)`).
        let float_zero = crate::number::Integer::from(0);
        let ni = match n.as_number() {
            Some(Number::Integer(ni)) => ni,
            Some(Number::Float(f)) if f.is_zero() => &float_zero,
            _ => return Ok(None),
        };
        let Some(Number::Integer(mi)) = m.as_number() else {
            return Ok(None);
        };
        if ni.is_negative() {
            return Err(Error::InvalidArgument(format!(
                "assoc_legendre : 1st index must be nonnegative integer (got {})",
                crate::display::to_str(n)
            )));
        }
        if mi.abs().to_big() > ni.to_big() {
            return Err(Error::InvalidArgument(format!(
                "assoc_legendre : abs('2nd index') must be <= '1st index' (got {}, {})",
                crate::display::to_str(n),
                crate::display::to_str(m)
            )));
        }
        let mm = mi
            .abs()
            .to_i64()
            .ok_or_else(|| Error::Unsupported("assoc_legendre of a huge order".into()))?;
        // P = legendre_poly(n, _x, polys=True).diff((_x, m))
        // S.NegativeOne**m * (1 - _x**2)**Rational(m, 2) * P.as_expr()
        let d = self.ortho_dummy();
        let dp = crate::ext::polys::polys().named_poly_derivative(
            self,
            OrthoKind::Legendre,
            n,
            &d,
            &[],
            mm as usize,
        )?;
        let s = self.int(if mm % 2 == 0 { 1 } else { -1 });
        let w = self.o_pow(
            &self.sub_(&one, &self.o_pow(&d, &two)),
            &self.rat(mm.into(), 2.into()),
        );
        let r = self.o_mul(&self.o_mul(&s, &w), &dp);
        self.subs_(&r, &d, x).map(Some)
    }
    fn eval_hermite(&self, prob: bool, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let f = if prob {
            Func::HermiteProb
        } else {
            Func::Hermite
        };
        if !is_number_class(n) {
            if facts(n).integer() != Some(false) && self.could_extract_minus_sign(x) {
                let h = self.o_f(f, &[n, &self.neg_(x)]);
                return Ok(Some(self.o_mul(&self.o_sign(n), &h)));
            }
            if facts(x).zero() == Some(true) {
                // H_n(0) = 2^n sqrt(pi)/Gamma((1-n)/2), and
                // He_n(x) = 2^(-n/2) H_n(x/sqrt(2)).
                let g = self.o_f(
                    Func::Gamma,
                    &[&self.div_(&self.sub_(&self.one(), n), &self.int(2))],
                );
                let exponent = if prob {
                    self.div_(n, &self.int(2))
                } else {
                    n.clone()
                };
                let t = self.o_mul(&self.o_pow(&self.int(2), &exponent), &self.o_sqrt_pi());
                return Ok(Some(self.div_(&t, &g)));
            }
            if is_special(x, Special::Infinity) {
                return Ok(Some(self.special(Special::Infinity)));
            }
            return Ok(None);
        }
        if facts(n).negative() == Some(true) {
            if prob {
                // hermite_prob builds the ValueError but doesn't raise it.
                return Ok(None);
            }
            return Err(Error::InvalidArgument(format!(
                "The index n must be nonnegative integer (got {})",
                crate::display::to_str(n)
            )));
        }
        let kind = if prob {
            OrthoKind::HermiteProb
        } else {
            OrthoKind::Hermite
        };
        self.ortho_at_order(kind, n, x)
    }
    fn eval_laguerre(&self, n: &Expr, x: &Expr) -> Result<Option<Expr>> {
        let one = self.one();
        if facts(n).integer() == Some(false) {
            return Err(Error::InvalidArgument(
                "Error: n should be an integer.".into(),
            ));
        }
        let reflect = |n: &Expr| {
            // exp(x)*laguerre(-n - 1, -x)
            let m = self.sub_(&self.neg_(n), &one);
            let l = self.o_f(Func::Laguerre, &[&m, &self.neg_(x)]);
            self.o_mul(&self.o_f(Func::Exp, &[x]), &l)
        };
        if !is_number_class(n) {
            if bela_core::build::memo::profile::is_native()
                && matches!(
                    x.node(),
                    Node::Special(Special::Infinity | Special::NegativeInfinity)
                )
            {
                return Ok(None);
            }
            let m = self.sub_(&self.neg_(n), &one);
            if self.could_extract_minus_sign(n) && !self.could_extract_minus_sign(&m) {
                return Ok(Some(reflect(n)));
            }
            if facts(x).zero() == Some(true) {
                return Ok(Some(one));
            }
            if is_special(x, Special::NegativeInfinity) {
                return Ok(Some(self.special(Special::Infinity)));
            }
            if is_special(x, Special::Infinity) {
                let oo = self.special(Special::Infinity);
                return Ok(Some(self.o_mul(&self.o_sign(n), &oo)));
            }
            return Ok(None);
        }
        if facts(n).negative() == Some(true) {
            return Ok(Some(reflect(n)));
        }
        self.ortho_at_order(OrthoKind::Laguerre, n, x)
    }
    fn eval_assoc_laguerre(&self, n: &Expr, alpha: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if continuation::needed(n) && !(is_number_class(n) && facts(n).negative() == Some(true)) {
            return Ok(continuation::laguerre(self, n, alpha, x));
        }
        if facts(alpha).zero() == Some(true) {
            return Ok(Some(self.o_f(Func::Laguerre, &[n, x])));
        }
        if !is_number_class(n) {
            if facts(x).zero() == Some(true) {
                let b = self.o_f(Func::Binomial, &[&self.o_add(n, alpha), alpha]);
                return Ok(Some(b));
            }
            let oo = self.special(Special::Infinity);
            if is_special(x, Special::Infinity)
                && self.o_truth(Compound::StrictGreaterThan, n, &self.zero())?
            {
                return Ok(Some(self.o_mul(&self.o_sign(n), &oo)));
            }
            if is_special(x, Special::NegativeInfinity)
                && self.o_truth(Compound::StrictGreaterThan, n, &self.zero())?
            {
                return Ok(Some(oo));
            }
            return Ok(None);
        }
        if facts(n).negative() == Some(true) {
            return Err(Error::InvalidArgument(format!(
                "The index n must be nonnegative integer (got {})",
                crate::display::to_str(n)
            )));
        }
        self.named_poly_expr(OrthoKind::Laguerre, n, Some(x), std::slice::from_ref(alpha))
            .map(Some)
    }
}
