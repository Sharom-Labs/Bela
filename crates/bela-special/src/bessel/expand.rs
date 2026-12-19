//! `_eval_expand_func` of the Bessel functions: the recurrence down to
//! orders in `(-1, 1]` for the cylindrical functions, and the closed forms
//! of the spherical ones of integer order (`spherical_bessel_fn`).
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::util::is_integer_lit;
use super::{ab, is_spherical};
use crate::assume::{Fact, ask};
use crate::expr::{Expr, Func, Node};
use crate::orthopoly_data::OrthoKind;

fn t(e: &Expr, f: Fact) -> bool {
    ask(e, f) == Some(true)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BesselExpandContextInternal {
    /// `f(nu, z)._eval_expand_func()` where `f(nu, z)` evaluated to
    /// another node: a Bessel node expands, anything else is kept.
    fn bessel_expand_node(&self, e: &Expr) -> Expr;
    /// `_eval_expand_func` of a Bessel function, or `None` for `self`.
    fn bessel_expand_func(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr>;
    fn bessel_expand_func_guarded(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr>;
    /// `spherical_bessel_fn(n, z)`.
    fn sph_fn(&self, n: &Expr, z: &Expr) -> Expr;
    /// `_jn(n, z)`: `fn(n, z)*sin(z) + (-1)**(n + 1)*fn(-n - 1, z)*cos(z)`.
    fn sph_jn(&self, n: &Expr, z: &Expr) -> Expr;
    /// `_yn(n, z)`: `(-1)**(n + 1)*fn(-n - 1, z)*sin(z) - fn(n, z)*cos(z)`.
    fn sph_yn(&self, n: &Expr, z: &Expr) -> Expr;
    /// `SphericalBesselBase._eval_expand_func` (and the Hankel ones').
    fn spherical_expand(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr>;
}

impl BesselExpandContextInternal for crate::Context {
    fn bessel_expand_node(&self, e: &Expr) -> Expr {
        match e.node() {
            Node::Func(f, a) if f.is_bessel() => self
                .bessel_expand_func(e, *f, a)
                .unwrap_or_else(|| e.clone()),
            _ => e.clone(),
        }
    }
    fn bessel_expand_func(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr> {
        crate::recursion::nested_or(|| None, || self.bessel_expand_func_guarded(e, f, a))
    }
    fn bessel_expand_func_guarded(&self, e: &Expr, f: Func, a: &[Expr]) -> Option<Expr> {
        let (nu, z) = (&a[0], &a[1]);
        if is_spherical(f) {
            return self.spherical_expand(f, nu, z);
        }
        if !t(nu, Fact::Real) {
            return None;
        }
        let (aa, bb) = ab(f);
        let one = self.one();
        let g = |k: i64| self.bessel_expand_node(&self.sf2(f, &self.a2(nu, &self.int(k)), z));
        if t(&self.sub_(nu, &one), Fact::Positive) {
            // -a*b*f(nu - 2, z) + 2*a*(nu - 1)*f(nu - 1, z)/z
            let lower = g(-2);
            if crate::build::deferred_error_pending() {
                return None;
            }
            let l = self.m2(&self.int(-aa * bb), &lower);
            let r = self.m2(&self.m2(&self.int(2 * aa), &self.sub_(nu, &one)), &g(-1));
            return Some(self.a2(&l, &self.div_(&r, z)));
        }
        if t(&self.a2(nu, &one), Fact::Negative) {
            // 2*b*(nu + 1)*f(nu + 1, z)/z - a*b*f(nu + 2, z)
            let higher = g(1);
            if crate::build::deferred_error_pending() {
                return None;
            }
            let l = self.m2(&self.m2(&self.int(2 * bb), &self.a2(nu, &one)), &higher);
            let r = self.m2(&self.int(aa * bb), &g(2));
            return Some(self.sub_(&self.div_(&l, z), &r));
        }
        let _ = e;
        None
    }
    fn sph_fn(&self, n: &Expr, z: &Expr) -> Expr {
        self.named_poly_expr(OrthoKind::SphericalBesselFn, n, Some(z), &[])
            .expect("an integer order")
    }
    fn sph_jn(&self, n: &Expr, z: &Expr) -> Expr {
        let m = self.sub_(&self.neg_(n), &self.one());
        let a = self.m2(&self.sph_fn(n, z), &self.sf1(Func::Sin, z));
        let s = self.pow_(&self.int(-1), &self.a2(n, &self.one()));
        let b = self.m2(&self.m2(&s, &self.sph_fn(&m, z)), &self.sf1(Func::Cos, z));
        self.a2(&a, &b)
    }
    fn sph_yn(&self, n: &Expr, z: &Expr) -> Expr {
        let m = self.sub_(&self.neg_(n), &self.one());
        let s = self.pow_(&self.int(-1), &self.a2(n, &self.one()));
        let a = self.m2(&self.m2(&s, &self.sph_fn(&m, z)), &self.sf1(Func::Sin, z));
        let b = self.m2(&self.sph_fn(n, z), &self.sf1(Func::Cos, z));
        self.sub_(&a, &b)
    }
    fn spherical_expand(&self, f: Func, nu: &Expr, z: &Expr) -> Option<Expr> {
        let hankel = matches!(f, Func::Hn1 | Func::Hn2);
        let hi = || {
            let s = if f == Func::Hn1 { 1 } else { -1 };
            self.m2(&self.int(s), &self.i_unit())
        };
        if !is_integer_lit(nu) {
            if !hankel {
                return None;
            }
            // jn(nu, z) + hks*I*yn(nu, z)
            let y = self.m2(&hi(), &self.sf2(Func::Yn, nu, z));
            return Some(self.a2(&self.sf2(Func::Jn, nu, z), &y));
        }
        Some(match f {
            Func::Jn => self.sph_jn(nu, z),
            Func::Yn => self.sph_yn(nu, z),
            _ => {
                let s = self.a2(&self.sph_jn(nu, z), &self.m2(&hi(), &self.sph_yn(nu, z)));
                self.expand_(&s)
            }
        })
    }
}
