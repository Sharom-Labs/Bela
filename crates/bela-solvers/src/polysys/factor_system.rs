//! `factor_system` and its variants (SymPy 1.14's `polysys.py`): a
//! polynomial system as the union of the systems of its irreducible
//! factors, one factor of each equation per system.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::OptionsConstructContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDomainConversionContext as _;
use bela_polytools::prelude::PolyApiFactorizationContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyConversionContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use std::cmp::Ordering;
use std::collections::BTreeSet;

use bela_polys::densebasic::Dmp;
use bela_polys::domain::Coef;

use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr};
use bela_polytools::poly::Poly;

/// A set of factors, each an index into the list of distinct factors.
pub type FactorSet = BTreeSet<usize>;

/// `_factor_sets(eqs)`: the minimal sets that take one factor of each
/// equation (`eqs` as indices of the factors).
pub fn factor_sets(eqs: &[Vec<usize>]) -> Vec<FactorSet> {
    if eqs.is_empty() {
        return vec![FactorSet::new()];
    }
    // `min(eqs, key=len)`: the first shortest.
    let cur = (0..eqs.len()).min_by_key(|&i| eqs[i].len()).unwrap();
    let others: Vec<usize> = (0..eqs.len()).filter(|&i| i != cur).collect();
    let mut stack: Vec<(Vec<usize>, FactorSet)> = eqs[cur]
        .iter()
        .map(|&f| {
            let rem = others
                .iter()
                .copied()
                .filter(|&s| !eqs[s].contains(&f))
                .collect();
            (rem, FactorSet::from([f]))
        })
        .collect();
    let mut result: Vec<FactorSet> = vec![];
    while let Some((remaining, solution)) = stack.pop() {
        if remaining.is_empty() {
            if !result.contains(&solution) {
                result.push(solution);
            }
            continue;
        }
        let next = *remaining.iter().min_by_key(|&&i| eqs[i].len()).unwrap();
        let next_remaining: Vec<usize> = remaining.iter().copied().filter(|&s| s != next).collect();
        for &f in &eqs[next] {
            let valid = next_remaining
                .iter()
                .copied()
                .filter(|&s| !eqs[s].contains(&f))
                .collect();
            let mut sol = solution.clone();
            sol.insert(f);
            stack.push((valid, sol));
        }
    }
    minimal(result)
}

/// `_factor_sets_slow(eqs)`: the same sets from the cartesian product.
pub fn factor_sets_slow(eqs: &[Vec<usize>]) -> Vec<FactorSet> {
    if eqs.is_empty() {
        return vec![FactorSet::new()];
    }
    let mut systems: Vec<FactorSet> = vec![FactorSet::new()];
    for eq in eqs {
        let mut next = vec![];
        for s in &systems {
            for &f in eq {
                let mut t = s.clone();
                t.insert(f);
                next.push(t);
            }
        }
        systems = next;
    }
    let mut unique: Vec<FactorSet> = vec![];
    for s in systems {
        if !unique.contains(&s) {
            unique.push(s);
        }
    }
    minimal(unique)
}

/// The sets with no proper subset among the others.
fn minimal(sets: Vec<FactorSet>) -> Vec<FactorSet> {
    sets.iter()
        .filter(|s1| {
            !sets
                .iter()
                .any(|s2| s2.len() < s1.len() && s2.is_subset(s1))
        })
        .cloned()
        .collect()
}

/// Python's `<` of two domain elements, as SymPy's sort keys compare them.
fn cmp_coef(a: &Coef, b: &Coef) -> Ordering {
    match (a, b) {
        (Coef::Int(x), Coef::Int(y)) => x.cmp(y),
        (Coef::Rat(x), Coef::Rat(y)) => x.cmp(y),
        (Coef::Mod(x), Coef::Mod(y)) => x.cmp(y),
        // `GaussianElement.__lt__`: `[y, x] < [y', x']`.
        (Coef::GInt(x), Coef::GInt(y)) => (&x.1, &x.0).cmp(&(&y.1, &y.0)),
        (Coef::GRat(x), Coef::GRat(y)) => (&x.1, &x.0).cmp(&(&y.1, &y.0)),
        // `PolyElement.sort_key`: `(len(p), p.terms())`.
        (Coef::Poly(x), Coef::Poly(y)) => x.terms.len().cmp(&y.terms.len()).then_with(|| {
            for ((ma, ca), (mb, cb)) in x.terms.iter().rev().zip(y.terms.iter().rev()) {
                let o = ma.cmp(mb).then_with(|| cmp_coef(ca, cb));
                if o != Ordering::Equal {
                    return o;
                }
            }
            Ordering::Equal
        }),
        _ => Ordering::Equal,
    }
}

/// `rep.to_list()` compared as nested Python lists.
fn cmp_dmp(a: &Dmp, b: &Dmp) -> Ordering {
    match (a, b) {
        (Dmp::L(x), Dmp::L(y)) => cmp_lists(x, y, cmp_coef),
        (Dmp::N(x), Dmp::N(y)) => cmp_lists(x, y, cmp_dmp),
        _ => Ordering::Equal,
    }
}

fn cmp_lists<T: PartialEq>(x: &[T], y: &[T], f: impl Fn(&T, &T) -> Ordering) -> Ordering {
    for (a, b) in x.iter().zip(y) {
        if a != b {
            return f(a, b);
        }
    }
    x.len().cmp(&y.len())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PolysysFactorSystemContext {
    /// `factor_system_poly(polys)`.
    fn factor_system_poly(&self, polys: &[Poly]) -> Result<Vec<Vec<Poly>>>;
    /// `factor_system_cond(eqs, gens)` from the polys of
    /// `parallel_poly_from_expr` (`only_numbers` when it needed a dummy
    /// generator).
    fn factor_system_cond_polys(
        &self,
        polys: &[Poly],
        only_numbers: bool,
    ) -> Result<Vec<Vec<Expr>>>;
    /// `factor_system(eqs, gens)`: the systems without a constant equation.
    fn factor_system_exprs(&self, polys: &[Poly], only_numbers: bool) -> Result<Vec<Vec<Expr>>>;
    /// `factor_system_bool(eqs, gens)`: `Or` of the `And`s of `Eq(f, 0)`.
    fn factor_system_bool(&self, polys: &[Poly], only_numbers: bool) -> Result<Expr>;
    /// The polys of `_factor_system_poly_from_expr(eqs, gens, **kwargs)`
    /// and whether the equations had no generators (then the polys are
    /// in a dummy generator).
    fn factor_system_parallel_polys(
        &self,
        eqs: &[Expr],
        opts: &bela_polytools::options::PolyOpts,
    ) -> Result<(Vec<Poly>, bool)>;
}

impl PolysysFactorSystemContext for crate::Context {
    fn factor_system_poly(&self, polys: &[Poly]) -> Result<Vec<Vec<Poly>>> {
        if polys.is_empty() {
            return Ok(vec![vec![]]);
        }
        let (base_dom, base_gens) = (&polys[0].dom, &polys[0].gens);
        if polys[1..]
            .iter()
            .any(|p| p.dom != *base_dom || p.gens != *base_gens)
        {
            return Err(Error::Polynomial(
                "DomainError: All polynomials must have the same domain and generators".into(),
            ));
        }
        let mut factors: Vec<Poly> = vec![];
        let mut index = |p: Poly| -> usize {
            match factors.iter().position(|q| *q == p) {
                Some(i) => i,
                None => {
                    factors.push(p);
                    factors.len() - 1
                }
            }
        };
        let mut eq_sets: Vec<Vec<usize>> = vec![];
        for poly in polys {
            let (constant, mult) = self.poly_factor_list_pub(poly)?;
            match ask(&constant, Fact::Zero) {
                Some(true) => continue,
                Some(false) => {
                    if mult.is_empty() {
                        return Ok(vec![]);
                    }
                    eq_sets.push(mult.into_iter().map(|(f, _)| index(f)).collect());
                }
                None => {
                    let ft = self.factor_terms(&constant, false, false, true);
                    let (_, rest) = self.as_coeff_mul_expr(&ft);
                    let c = self.sqf_part_expr(&rest)?;
                    let constp = self.poly_new(&c, base_gens, None)?;
                    let constp = self.poly_set_domain(&constp, base_dom)?;
                    let mut fs: Vec<usize> = mult.into_iter().map(|(f, _)| index(f)).collect();
                    fs.push(index(constp));
                    eq_sets.push(fs);
                }
            }
        }
        if eq_sets.is_empty() {
            return Ok(vec![vec![]]);
        }
        let systems = factor_sets(&eq_sets)
            .into_iter()
            .map(|s| s.into_iter().map(|i| factors[i].clone()).collect())
            .collect();
        Ok(self.sort_systems(systems))
    }
    fn factor_system_cond_polys(
        &self,
        polys: &[Poly],
        only_numbers: bool,
    ) -> Result<Vec<Vec<Expr>>> {
        let systems = self.factor_system_polys(polys, only_numbers)?;
        Ok(systems
            .iter()
            .map(|s| s.iter().map(|p| self.poly_as_expr(p)).collect())
            .collect())
    }
    fn factor_system_exprs(&self, polys: &[Poly], only_numbers: bool) -> Result<Vec<Vec<Expr>>> {
        let systems = self.factor_system_polys(polys, only_numbers)?;
        Ok(systems
            .iter()
            .filter(|s| !s.iter().any(|p| self.poly_is_ground(p)))
            .map(|s| s.iter().map(|p| self.poly_as_expr(p)).collect())
            .collect())
    }
    fn factor_system_bool(&self, polys: &[Poly], only_numbers: bool) -> Result<Expr> {
        let systems = self.factor_system_cond_polys(polys, only_numbers)?;
        let mut ors = vec![];
        for s in systems {
            let mut ands = vec![];
            for e in s {
                ands.push(self.relational(Compound::Equality, &e, &self.zero())?);
            }
            ors.push(self.and_or(true, ands)?);
        }
        self.and_or(false, ors)
    }
    fn factor_system_parallel_polys(
        &self,
        eqs: &[Expr],
        opts: &bela_polytools::options::PolyOpts,
    ) -> Result<(Vec<Poly>, bool)> {
        match self.parallel_poly_from_expr_api(eqs, opts) {
            Ok(Some(p)) => return Ok((p, false)),
            Ok(None) => {}
            Err(Error::Polynomial(m)) if m.starts_with("GeneratorsNeeded") => {}
            Err(e) => return Err(e),
        }
        let mut o = opts.clone();
        o.gens = vec![self.dummy(Some("u"), &[], None)?];
        let polys = self
            .parallel_poly_from_expr_api(eqs, &o)?
            .ok_or_else(|| Error::Polynomial("PolificationFailed".into()))?;
        Ok((polys, true))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PolysysFactorSystemContextInternal {
    /// `_poly_sort_key(poly)`: `(poly.degree_list(), poly.rep.to_list())`.
    fn poly_sort_cmp(&self, a: &Poly, b: &Poly) -> Ordering;
    /// `_sort_systems(systems)`.
    fn sort_systems(&self, systems: Vec<Vec<Poly>>) -> Vec<Vec<Poly>>;
    /// `sqf_part(e)` of an expression.
    fn sqf_part_expr(&self, e: &Expr) -> Result<Expr>;
    /// `_factor_system_poly_from_expr` after the polys are built.
    fn factor_system_polys(&self, polys: &[Poly], only_numbers: bool) -> Result<Vec<Vec<Poly>>>;
    fn poly_is_zero_poly(&self, p: &Poly) -> bool;
}

impl PolysysFactorSystemContextInternal for crate::Context {
    fn poly_sort_cmp(&self, a: &Poly, b: &Poly) -> Ordering {
        let deg = |p: &Poly| -> Vec<i64> {
            (0..p.gens.len())
                .map(|i| self.poly_degree(p, i).unwrap_or(i64::MIN))
                .collect()
        };
        deg(a).cmp(&deg(b)).then_with(|| cmp_dmp(&a.rep, &b.rep))
    }
    fn sort_systems(&self, systems: Vec<Vec<Poly>>) -> Vec<Vec<Poly>> {
        let mut systems: Vec<Vec<Poly>> = systems
            .into_iter()
            .map(|mut s| {
                s.sort_by(|a, b| self.poly_sort_cmp(b, a));
                s
            })
            .collect();
        // `_sys_sort_key(sys)`: `list(zip(*map(_poly_sort_key, sys)))`,
        // the degree lists, then the reps.
        let cmp_sys = |a: &Vec<Poly>, b: &Vec<Poly>| -> Ordering {
            let deg = |p: &Poly| -> Vec<i64> {
                (0..p.gens.len())
                    .map(|i| self.poly_degree(p, i).unwrap_or(i64::MIN))
                    .collect()
            };
            let da: Vec<_> = a.iter().map(deg).collect();
            let db: Vec<_> = b.iter().map(deg).collect();
            cmp_lists(&da, &db, |x, y| x.cmp(y)).then_with(|| {
                let ra: Vec<&Dmp> = a.iter().map(|p| &p.rep).collect();
                let rb: Vec<&Dmp> = b.iter().map(|p| &p.rep).collect();
                cmp_lists(&ra, &rb, |x, y| cmp_dmp(x, y))
            })
        };
        systems.sort_by(|a, b| cmp_sys(b, a));
        systems
    }
    fn sqf_part_expr(&self, e: &Expr) -> Result<Expr> {
        match self.poly_from_expr(e, &[])? {
            Ok(p) => Ok(self.poly_as_expr(&self.poly_sqf_part(&p)?)),
            Err(_) => Ok(e.clone()),
        }
    }
    fn factor_system_polys(&self, polys: &[Poly], only_numbers: bool) -> Result<Vec<Vec<Poly>>> {
        if only_numbers {
            let all_zero = polys.iter().all(|p| self.poly_is_zero_poly(p));
            return Ok(if all_zero { vec![vec![]] } else { vec![] });
        }
        self.factor_system_poly(polys)
    }
    fn poly_is_zero_poly(&self, p: &Poly) -> bool {
        bela_polys::densebasic::dmp_to_dict(&p.rep, p.gens.len() - 1).is_empty()
    }
}
