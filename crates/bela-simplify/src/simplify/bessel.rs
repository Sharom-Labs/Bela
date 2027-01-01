//! `besselsimp` (`sympy/simplify/simplify.py`): factors of `I` and `-1` in
//! the arguments of `besselj` and `besseli` move out, half-integer orders
//! become trigonometric functions, integer orders above 1 recur down, and
//! `besselj`/`bessely` triples of consecutive orders are merged.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::rewrite::Target;
use crate::settings::SimplifyOpts;
use crate::traverse::post_order;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SimplifyBesselContext {
    /// `besselsimp(expr)`.
    fn besselsimp(&self, expr: &Expr) -> Result<Expr>;
}

impl SimplifyBesselContext for crate::Context {
    fn besselsimp(&self, expr: &Expr) -> Result<Expr> {
        self.check(expr)?;
        let orig = expr.clone();
        let i = self.i_unit();
        let pi = self.pi_();
        let ep = |a: Expr| self.sf1(Func::ExpPolar, &a);
        let ipi = self.m2(&i, &pi);
        let ifactors = [
            i.clone(),
            ep(self.div_(&ipi, &self.int(2))),
            ep(self.neg_(&self.div_(&ipi, &self.int(2)))),
        ];
        let minus = [self.int(-1), ep(ipi.clone())];
        let has_factor =
            |z: &Expr, fs: &[Expr]| self.make_mul_args(z).iter().any(|a| fs.contains(a));
        let mut e = expr.clone();
        for (f, g) in [
            (Func::Besselj, Func::Besseli),
            (Func::Besseli, Func::Besselj),
        ] {
            e = self.bs_replace_fn(&e, f, &mut |nu, z| {
                let b = self.sf2(f, nu, z);
                if has_factor(z, &ifactors) {
                    self.rewrite(&b, Target::Fn(g))
                } else {
                    Ok(b)
                }
            })?;
        }
        for f in [Func::Besselj, Func::Besseli] {
            e = self.bs_replace_fn(&e, f, &mut |nu, z| {
                if has_factor(z, &minus) {
                    // exp(I*pi*nu)*fro(nu, exp_polar(-I*pi)*z)
                    let ex = self.exp1(&self.mul_(vec![i.clone(), pi.clone(), nu.clone()]));
                    let w = self.m2(&ep(self.neg_(&ipi)), z);
                    Ok(self.m2(&ex, &self.sf2(f, nu, &w)))
                } else {
                    Ok(self.sf2(f, nu, z))
                }
            })?;
        }
        let plain = self.new_dummy(Some("z"), &[]);
        // `I` and `K` of half an integer go through `J`, which is short for a
        // positive argument. The elementary result has the same branch cut, so
        // it holds for the others too.
        let positive = self.new_dummy(Some("z"), &[(bela_core::assume::Fact::Positive, true)]);
        for f in [Func::Besselj, Func::Bessely, Func::Besseli, Func::Besselk] {
            let z0 = match f {
                Func::Besseli | Func::Besselk => &positive,
                _ => &plain,
            };
            e = self.bs_replace_fn(&e, f, &mut |nu, z| self.bessel_expander(f, nu, z, z0))?;
        }
        e = self.bessel_simp_recursion(&e)?;
        if e != orig {
            e = crate::ext::polys::polys().factor(self, &e, &[])?;
        }
        Ok(e)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SimplifyBesselContextInternal {
    /// `expr.replace(fro, repl)` for the function class `fro`.
    fn bs_replace_fn(
        &self,
        e: &Expr,
        fro: Func,
        repl: &mut dyn FnMut(&Expr, &Expr) -> Result<Expr>,
    ) -> Result<Expr>;
    /// `expander(fro)(nu, z)` of `besselsimp`.
    fn bessel_expander(&self, f: Func, nu: &Expr, z: &Expr, z0: &Expr) -> Result<Expr>;
    /// `a < b` as Python's `bool(Lt(a, b))` for the numeric order offset.
    fn bs_lt_truth(&self, a: &Expr, b: &Expr) -> Result<bool>;
    /// `_bessel_simp_recursion(expr)`.
    fn bessel_simp_recursion(&self, expr: &Expr) -> Result<Expr>;
    fn bs_has_fn(&self, e: &Expr, f: Func) -> bool;
    /// `_use_recursion(bessel, expr)`.
    fn use_bessel_recursion(&self, f: Func, expr: &Expr) -> Result<Expr>;
    fn bessel_recursion_step(&self, f: Func, e: &Expr) -> Result<Option<Expr>>;
    /// `e.has(s)` for a subexpression.
    fn bs_has_sub(&self, e: &Expr, s: &Expr) -> bool;
}

impl SimplifyBesselContextInternal for crate::Context {
    fn bs_replace_fn(
        &self,
        e: &Expr,
        fro: Func,
        repl: &mut dyn FnMut(&Expr, &Expr) -> Result<Expr>,
    ) -> Result<Expr> {
        self.replace_bottom_up(e, &mut |x| match x.node() {
            Node::Func(f, a) if *f == fro => repl(&a[0], &a[1]).map(Some),
            _ => Ok(None),
        })
    }
    fn bessel_expander(&self, f: Func, nu: &Expr, z: &Expr, z0: &Expr) -> Result<Expr> {
        let m = self.func_(Func::Mod, vec![nu.clone(), self.one()]);
        if m == self.half() {
            let b = self.sf2(f, nu, z0);
            let b = self.rewrite(&b, Target::Fn(Func::Besselj))?;
            let b = self.rewrite(&b, Target::Fn(Func::Jn))?;
            let b = self.expand_(&self.expand_func(&b, true)?);
            let b = self.subs1(&self.unpolarify_with(&b, false), z0, z)?;
            let b = self.trigsimp(&b, "matching", false)?;
            return self.simplify(&b, SimplifyOpts::default());
        }
        // SymPy tests the Integer class and compares its arbitrary-width
        // value. A machine-int conversion silently skips huge orders.
        if nu.as_number().is_some_and(|n| {
            matches!(n,
            crate::Number::Integer(k) if k > &crate::Integer::Small(1))
        }) {
            let b = self.sf2(f, nu, z);
            return Ok(self.expand_(&self.expand_func(&b, true)?));
        }
        Ok(self.sf2(f, nu, z))
    }
    fn bs_lt_truth(&self, a: &Expr, b: &Expr) -> Result<bool> {
        let r = self.relational(Compound::StrictLessThan, a, b)?;
        match r.node() {
            Node::Special(Special::True) => Ok(true),
            Node::Special(Special::False) => Ok(false),
            _ => Err(Error::RelationalTruth(r)),
        }
    }
    fn bessel_simp_recursion(&self, expr: &Expr) -> Result<Expr> {
        let mut e = expr.clone();
        for f in [Func::Besselj, Func::Bessely] {
            if self.bs_has_fn(&e, f) {
                e = self.use_bessel_recursion(f, &e)?;
            }
        }
        Ok(e)
    }
    fn bs_has_fn(&self, e: &Expr, f: Func) -> bool {
        post_order(std::slice::from_ref(e))
            .iter()
            .any(|x| matches!(x.node(), Node::Func(g, _) if *g == f))
    }
    fn use_bessel_recursion(&self, f: Func, expr: &Expr) -> Result<Expr> {
        let mut e = expr.clone();
        loop {
            match self.bessel_recursion_step(f, &e)? {
                Some(next) if next != e => e = next,
                Some(_) | None => return Ok(e),
            }
        }
    }
    fn bessel_recursion_step(&self, f: Func, e: &Expr) -> Result<Option<Expr>> {
        let mut bs: Vec<Expr> = vec![];
        for x in post_order(std::slice::from_ref(e)) {
            if matches!(x.node(), Node::Func(g, _) if *g == f) && !bs.contains(&x) {
                bs.push(x);
            }
        }
        // Master's order key separates a canonical symbolic base from its
        // numeric offset. Comparing whole symbolic real parts can raise on
        // NaN or undecidable relations and prematurely abandon recurrence.
        let keys: Vec<_> = bs
            .iter()
            .map(|b| {
                let (offset, base) = self.as_coeff_add_number(&self.re_(&b.args()[0]));
                (crate::order::sort_key(&base), offset)
            })
            .collect();
        let mut idx: Vec<usize> = (0..bs.len()).collect();
        for k in 1..idx.len() {
            let mut j = k;
            while j > 0 {
                let (left, right) = (&keys[idx[j]], &keys[idx[j - 1]]);
                let less = match left.0.cmp(&right.0) {
                    std::cmp::Ordering::Less => true,
                    std::cmp::Ordering::Greater => false,
                    std::cmp::Ordering::Equal => self.bs_lt_truth(&left.1, &right.1)?,
                };
                if !less {
                    break;
                }
                idx.swap(j, j - 1);
                j -= 1;
            }
        }
        for &k in &idx {
            let ba = &bs[k];
            let (a, x) = (&ba.args()[0], &ba.args()[1]);
            // Master's recurrence poisons a NaN order. Do not numerically
            // evaluate that undefined order as a hypergeometric parameter.
            if matches!(a.node(), Node::Special(Special::NaN)) {
                return self.subs1(e, ba, &self.nan()).map(Some);
            }
            let bap1 = self.sf2(f, &self.a2(a, &self.one()), x);
            let bap2 = self.sf2(f, &self.a2(a, &self.int(2)), x);
            // Infinite/unshiftable orders do not form three distinct
            // consecutive orders. Preserve their held form, rather than
            // entering an unproductive recurrence cycle.
            if bap1 == *ba || bap2 == *ba || bap1 == bap2 {
                continue;
            }
            if self.bs_has_sub(e, &bap1) && self.bs_has_sub(e, &bap2) {
                let c = self.div_(&self.m2(&self.int(2), &self.a2(a, &self.one())), x);
                let new = self.sub_(&self.m2(&c, &bap1), &bap2);
                return self.subs1(e, ba, &new).map(Some);
            }
        }
        Ok(None)
    }
    fn bs_has_sub(&self, e: &Expr, s: &Expr) -> bool {
        post_order(std::slice::from_ref(e)).iter().any(|x| x == s)
    }
}

// Trace-only counterparts; ordinary implementations above are unchanged.
include!(concat!(env!("OUT_DIR"), "/trace_16.rs"));
