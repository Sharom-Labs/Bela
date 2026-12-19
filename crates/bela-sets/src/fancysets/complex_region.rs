//! `ComplexRegion(sets, polar=False)`: `CartesianComplexRegion` and
//! `PolarComplexRegion`, with `S.Complexes` the cartesian region of
//! `Reals x Reals`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::is_complex_region;
use crate::assume::facts;
use crate::build::set_support::fuzzy_bool;
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::lazy_and;
use crate::lazy_or;
use crate::set_node::is_finiteset;
use crate::set_node::set_kind;

/// The fixed `dummy_index`es of the regions' variables.
const VAR_INDEX: [u64; 4] = [
    u64::MAX - 0x31,
    u64::MAX - 0x32,
    u64::MAX - 0x33,
    u64::MAX - 0x34,
];

fn is_kind(e: &Expr, k: Compound) -> bool {
    matches!(e.node(), Node::Compound(c, _) if *c == k)
}

/// Whether the region is in polar form.
pub(crate) fn is_polar(e: &Expr) -> bool {
    is_kind(e, Compound::PolarComplexRegion)
}

/// `_a.is_FiniteSet` for the factors of a product.
fn is_finiteset_flag_strict(e: &Expr) -> bool {
    is_finiteset(e) || set_kind(e) == Some(Compound::EmptySet)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsComplexRegionContext {
    /// `ComplexRegion(sets, polar)`.
    fn complex_region(&self, sets: &Expr, polar: bool) -> Result<Expr>;
    /// `CartesianComplexRegion(sets)`.
    fn cartesian_complex_region(&self, sets: &Expr) -> Result<Expr>;
    /// `PolarComplexRegion(sets)`: the angles normalized.
    fn polar_complex_region(&self, sets: &Expr) -> Result<Expr>;
    /// `ComplexRegion.sets`.
    fn complex_region_sets(&self, cr: &Expr) -> Result<Expr>;
    /// `ComplexRegion.psets`: the product sets of the region.
    fn complex_region_psets(&self, cr: &Expr) -> Result<Vec<Expr>>;
    /// `ComplexRegion.a_interval` (`i = 0`) and `b_interval` (`i = 1`).
    fn complex_region_interval(&self, cr: &Expr, i: usize) -> Result<Expr>;
    /// `ComplexRegion.variables`: `(x, y)` or `(r, theta)`, dummies.
    fn complex_region_variables(&self, cr: &Expr) -> Result<[Expr; 2]>;
    /// `ComplexRegion.expr`: `x + I*y` or `r*(cos(theta) + I*sin(theta))`.
    fn complex_region_expr(&self, cr: &Expr) -> Result<Expr>;
    /// `ComplexRegion.from_real(sets)`.
    fn complex_region_from_real(&self, sets: &Expr) -> Result<Expr>;
}

impl FancysetsComplexRegionContext for crate::Context {
    fn complex_region(&self, sets: &Expr, polar: bool) -> Result<Expr> {
        crate::install();
        if polar {
            self.polar_complex_region(sets)
        } else {
            self.cartesian_complex_region(sets)
        }
    }
    fn cartesian_complex_region(&self, sets: &Expr) -> Result<Expr> {
        crate::install();
        self.check(sets)?;
        let rr = self.product_set(vec![self.reals(), self.reals()])?;
        if self.set_eq(sets, &rr) {
            return Ok(self.set_singleton(Compound::Complexes));
        }
        let a = sets.args();
        if a.len() == 2 && a.iter().all(is_finiteset_flag_strict) {
            let mut nums = vec![];
            for x in self.elements(&a[0]).to_vec() {
                for y in self.elements(&a[1]).to_vec() {
                    let iy = self.mul([self.imaginary_unit(), y])?;
                    nums.push(self.add([x.clone(), iy])?);
                }
            }
            return self.finite_set(nums, true);
        }
        Ok(self.set_raw(Compound::CartesianComplexRegion, vec![sets.clone()]))
    }
    fn polar_complex_region(&self, sets: &Expr) -> Result<Expr> {
        crate::install();
        self.check(sets)?;
        let parts: Vec<Expr> = if is_kind(sets, Compound::ProductSet) {
            vec![sets.clone()]
        } else {
            sets.args().to_vec()
        };
        let mut new_sets = vec![];
        for v in parts {
            let theta = self.normalize_theta_set(&v.args()[1])?;
            new_sets.push(self.product_set(vec![v.args()[0].clone(), theta])?);
        }
        let sets = self.set_union(new_sets, true)?;
        Ok(self.set_raw(Compound::PolarComplexRegion, vec![sets]))
    }
    fn complex_region_sets(&self, cr: &Expr) -> Result<Expr> {
        crate::install();
        if is_kind(cr, Compound::Complexes) {
            return self.product_set(vec![self.reals(), self.reals()]);
        }
        Ok(cr.args()[0].clone())
    }
    fn complex_region_psets(&self, cr: &Expr) -> Result<Vec<Expr>> {
        crate::install();
        let sets = self.complex_region_sets(cr)?;
        if is_kind(&sets, Compound::ProductSet) {
            return Ok(vec![sets]);
        }
        Ok(sets.args().to_vec())
    }
    fn complex_region_interval(&self, cr: &Expr, i: usize) -> Result<Expr> {
        crate::install();
        let parts = self
            .complex_region_psets(cr)?
            .iter()
            .map(|p| p.args()[i].clone())
            .collect();
        self.set_union(parts, true)
    }
    fn complex_region_variables(&self, cr: &Expr) -> Result<[Expr; 2]> {
        crate::install();
        let (names, idx) = if is_polar(cr) {
            (["r", "theta"], [VAR_INDEX[2], VAR_INDEX[3]])
        } else {
            (["x", "y"], [VAR_INDEX[0], VAR_INDEX[1]])
        };
        Ok([
            self.dummy(Some(names[0]), &[], Some(idx[0]))?,
            self.dummy(Some(names[1]), &[], Some(idx[1]))?,
        ])
    }
    fn complex_region_expr(&self, cr: &Expr) -> Result<Expr> {
        crate::install();
        let [a, b] = self.complex_region_variables(cr)?;
        let i = self.imaginary_unit();
        if is_polar(cr) {
            let c = self.func(Func::Cos, std::slice::from_ref(&b))?;
            let s = self.func(Func::Sin, std::slice::from_ref(&b))?;
            let sum = self.add([c, self.mul([i, s])?])?;
            return self.mul([a, sum]);
        }
        self.add([a, self.mul([i, b])?])
    }
    fn complex_region_from_real(&self, sets: &Expr) -> Result<Expr> {
        crate::install();
        if self.set_is_subset(sets, &self.reals())? != Some(true) {
            return Err(Error::InvalidArgument(
                "sets must be a subset of the real line".into(),
            ));
        }
        let zero = self.finite_set(vec![self.zero()], true)?;
        let p = self.product_set(vec![sets.clone(), zero])?;
        self.cartesian_complex_region(&p)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait FancysetsComplexRegionContextInternal {
    /// `ComplexRegion._contains(other)`.
    fn complex_region_contains(&self, cr: &Expr, other: &Expr) -> Result<Option<Expr>>;
    /// `intersection_sets(ComplexRegion, other)`.
    fn complex_region_intersect(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
    /// `union_sets(ComplexRegion, other)`.
    fn complex_region_union(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>>;
}

impl FancysetsComplexRegionContextInternal for crate::Context {
    fn complex_region_contains(&self, cr: &Expr, other: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let is_tuple = is_kind(other, Compound::Tuple);
        if is_tuple && other.args().len() != 2 {
            return Err(Error::InvalidArgument("expecting Tuple of length 2".into()));
        }
        if !is_tuple && !crate::build::logic::is_expr(other) {
            return Ok(Some(self.boolean(false)));
        }
        let psets = self.complex_region_psets(cr)?;
        let tfn = |r: Option<bool>| r.map(|b| self.boolean(b));
        let contains = |s: &Expr, e: &Expr| -> Result<Option<bool>> {
            Ok(self.set_contains_raw(s, e)?.as_ref().and_then(fuzzy_bool))
        };
        if !is_polar(cr) {
            let (re, im) = if is_tuple {
                (other.args()[0].clone(), other.args()[1].clone())
            } else {
                self.as_real_imag_pub(other)?
            };
            let r = lazy_or(&psets, |p| {
                lazy_and([0usize, 1], |i| {
                    contains(&p.args()[i], if i == 0 { &re } else { &im })
                })
            })?;
            return Ok(tfn(r));
        }
        if facts(other).zero() == Some(true) {
            let z = self.zero();
            let r = lazy_or(&psets, |p| contains(&p.args()[0], &z))?;
            return Ok(tfn(r));
        }
        let (r, theta) = if is_tuple {
            (other.args()[0].clone(), other.args()[1].clone())
        } else {
            (
                self.func(Func::Abs, std::slice::from_ref(other))?,
                self.func(Func::Arg, std::slice::from_ref(other))?,
            )
        };
        if facts(&theta).real() == Some(true) && crate::assume::is_number(&theta) {
            let two_pi = self.mul([self.int(2), self.special(Special::Pi)])?;
            let theta = self.func(Func::Mod, &[theta, two_pi])?;
            let res = lazy_or(&psets, |p| {
                lazy_and([0usize, 1], |i| {
                    contains(&p.args()[i], if i == 0 { &r } else { &theta })
                })
            })?;
            return Ok(tfn(res));
        }
        Ok(None)
    }
    fn complex_region_intersect(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        if is_complex_region(b) {
            let (pa, pb) = (is_polar(a), is_polar(b));
            if !pa && !pb {
                let sa = self.complex_region_sets(a)?;
                let sb = self.complex_region_sets(b)?;
                let i = self.intersect2(&sa, &sb)?;
                return self.cartesian_complex_region(&i).map(Some);
            }
            if pa && pb {
                let (r1, t1) = (
                    self.complex_region_interval(a, 0)?,
                    self.complex_region_interval(a, 1)?,
                );
                let (r2, t2) = (
                    self.complex_region_interval(b, 0)?,
                    self.complex_region_interval(b, 1)?,
                );
                let r = self.intersect2(&r1, &r2)?;
                let mut t = self.intersect2(&t1, &t2)?;
                let two_pi = self.mul([self.int(2), self.special(Special::Pi)])?;
                let z = self.zero();
                if (self.set_in(&t1, &two_pi)? && self.set_in(&t2, &z)?)
                    || (self.set_in(&t2, &two_pi)? && self.set_in(&t1, &z)?)
                {
                    let zs = self.finite_set(vec![z], true)?;
                    t = self.union2(&t, &zs)?;
                }
                let p = self.product_set(vec![r, t])?;
                return self.polar_complex_region(&p).map(Some);
            }
        }
        if self.set_is_subset(b, &self.reals())? == Some(true) {
            let mut parts = vec![];
            let z = self.zero();
            let pi = self.special(Special::Pi);
            for el in self.complex_region_psets(a)? {
                let (e0, e1) = (&el.args()[0], &el.args()[1]);
                if self.set_in(e1, &z)? {
                    parts.push(e0.clone());
                }
                if is_polar(a) {
                    if self.set_in(e1, &pi)? {
                        let x =
                            self.dummy(Some("x"), &[(crate::assume::Fact::Real, true)], None)?;
                        let lam = self.lambda1(&x, &self.neg(&x)?)?;
                        parts.push(self.imageset_new(&lam, vec![e0.clone()])?);
                    }
                    if self.set_in(e0, &z)? {
                        parts.push(self.finite_set(vec![z.clone()], true)?);
                    }
                }
            }
            let u = self.set_union(parts, true)?;
            return self.intersect2(&u, b).map(Some);
        }
        Ok(None)
    }
    fn complex_region_union(&self, a: &Expr, b: &Expr) -> Result<Option<Expr>> {
        crate::install();
        let b = if self.set_is_subset(b, &self.reals())? == Some(true) {
            self.complex_region_from_real(b)?
        } else {
            b.clone()
        };
        if is_complex_region(&b) {
            let (pa, pb) = (is_polar(a), is_polar(&b));
            if pa == pb {
                let sa = self.complex_region_sets(a)?;
                let sb = self.complex_region_sets(&b)?;
                let u = self.union2(&sa, &sb)?;
                return self.complex_region(&u, pa).map(Some);
            }
        }
        Ok(None)
    }
}
