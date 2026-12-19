//! `Univariate`, `GeneralSumOfSquares`, `GeneralPythagorean` and
//! `GeneralSumOfEvenPowers`, with their `diop_*` entry points.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::SolveContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use num_integer::Integer as _;
use num_traits::{One as _, Signed as _, Zero as _};

use super::Limit;
use super::classify::{DiopEq, DiopType, as_z, zexpr};
use super::numbers::{Z, ilcm, sgn, z};
use super::power::PowerRepresentation;
use super::solutions::SolutionSet;
use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait DiophantineGeneralContext {
    /// `diop_univariate(eq)`: `None` unless univariate.
    fn diop_univariate(&self, eq: &Expr) -> Result<Option<Vec<Expr>>>;
    /// `diop_general_pythagorean(eq, param)`: `None` unless of the type.
    fn diop_general_pythagorean(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
    ) -> Result<Option<Vec<Expr>>>;
    /// `diop_general_sum_of_squares(eq, limit)` and
    /// `diop_general_sum_of_even_powers(eq, limit)`.
    fn diop_general_sum(
        &self,
        eq: &Expr,
        limit: Limit,
        even_powers: bool,
    ) -> Result<Option<Vec<Vec<Expr>>>>;
}

impl DiophantineGeneralContext for crate::Context {
    fn diop_univariate(&self, eq: &Expr) -> Result<Option<Vec<Expr>>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::Univariate {
            return Ok(None);
        }
        self.diop_integer_roots(eq, &d.free_symbols[0]).map(Some)
    }
    fn diop_general_pythagorean(
        &self,
        eq: &Expr,
        param: Option<&Expr>,
    ) -> Result<Option<Vec<Expr>>> {
        let (t, d) = self.classify_diop(eq)?;
        if t != DiopType::GeneralPythagorean {
            return Ok(None);
        }
        let params = match param {
            Some(p) => Some(self.int_symbols(&super::linear::symbol_name(p), 1, d.dimension)?),
            None => None,
        };
        let r = self.diop_type_solve(&d, t, params.as_deref(), Limit::Default)?;
        r.sols
            .into_iter()
            .next()
            .map(Some)
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }
    fn diop_general_sum(
        &self,
        eq: &Expr,
        limit: Limit,
        even_powers: bool,
    ) -> Result<Option<Vec<Vec<Expr>>>> {
        let (t, d) = self.classify_diop(eq)?;
        let want = if even_powers {
            DiopType::GeneralSumOfEvenPowers
        } else {
            DiopType::GeneralSumOfSquares
        };
        if t != want {
            return Ok(None);
        }
        let r = self.diop_type_solve(&d, t, None, limit)?;
        Ok(Some(r.sols))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait DiophantineGeneralContextInternal {
    /// `solveset_real(eq, x).intersect(S.Integers)` as a list.
    fn diop_integer_roots(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>>;
    /// `Univariate(eq).solve()`.
    fn diop_solve_univariate(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet>;
    /// `[-1 if x.is_nonpositive else 1 for x in var]`.
    fn var_signs(&self, var: &[Expr]) -> Vec<Z>;
    /// The first `limit` representations with the variables' signs.
    fn signed_representations(
        &self,
        result: &mut SolutionSet,
        var: &[Expr],
        reps: PowerRepresentation,
        limit: &Limit,
    ) -> Result<()>;
    /// `GeneralSumOfSquares(eq).solve(limit=limit)`.
    fn diop_solve_sum_of_squares(
        &self,
        d: &DiopEq,
        params: &[Expr],
        limit: &Limit,
    ) -> Result<SolutionSet>;
    /// `GeneralSumOfEvenPowers(eq).solve(limit=limit)`.
    fn diop_solve_even_powers(
        &self,
        d: &DiopEq,
        params: &[Expr],
        limit: &Limit,
    ) -> Result<SolutionSet>;
    /// `GeneralPythagorean(eq).solve(parameters)`.
    fn diop_solve_pythagorean(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet>;
}

impl DiophantineGeneralContextInternal for crate::Context {
    fn diop_integer_roots(&self, eq: &Expr, x: &Expr) -> Result<Vec<Expr>> {
        let s = self.solveset_real(eq, x)?;
        let ints = self.set_singleton(Compound::Integers);
        let r = self.intersect2(&s, &ints)?;
        match r.node() {
            Node::Compound(Compound::FiniteSet, xs) => Ok(xs.to_vec()),
            Node::Compound(Compound::EmptySet, _) => Ok(vec![]),
            _ => Err(Error::Type(format!(
                "'{}' object is not iterable",
                crate::order::class_name(&r)
            ))),
        }
    }
    fn diop_solve_univariate(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet> {
        let mut result = SolutionSet::new(&d.free_symbols, params);
        for i in self.diop_integer_roots(&d.equation, &d.free_symbols[0])? {
            result.add(self, vec![i])?;
        }
        Ok(result)
    }
    fn var_signs(&self, var: &[Expr]) -> Vec<Z> {
        var.iter()
            .map(|x| {
                if ask(x, Fact::Nonpositive) == Some(true) {
                    z(-1)
                } else {
                    z(1)
                }
            })
            .collect()
    }
    fn signed_representations(
        &self,
        result: &mut SolutionSet,
        var: &[Expr],
        reps: PowerRepresentation,
        limit: &Limit,
    ) -> Result<()> {
        let signs = self.var_signs(var);
        let negs = signs.iter().any(|s| s.is_negative());
        let mut took = Z::zero();
        for t in reps {
            let t: Vec<Expr> = if negs {
                t.iter()
                    .zip(&signs)
                    .map(|(j, s)| self.integer(s * j))
                    .collect()
            } else {
                t.into_iter().map(|j| self.integer(j)).collect()
            };
            result.add(self, t)?;
            took += 1;
            if let Limit::Finite(l) = limit {
                if took == *l {
                    break;
                }
            }
        }
        Ok(())
    }
    fn diop_solve_sum_of_squares(
        &self,
        d: &DiopEq,
        params: &[Expr],
        limit: &Limit,
    ) -> Result<SolutionSet> {
        let var = &d.free_symbols;
        let k = -d.coeff.get(&self.one());
        let n = Z::from(d.dimension);
        let mut result = SolutionSet::new(var, params);
        if k.is_negative() || limit.below_one() {
            return Ok(result);
        }
        let reps = PowerRepresentation::new(&k, &z(2), &n, true)?;
        self.signed_representations(&mut result, var, reps, limit)?;
        Ok(result)
    }
    fn diop_solve_even_powers(
        &self,
        d: &DiopEq,
        params: &[Expr],
        limit: &Limit,
    ) -> Result<SolutionSet> {
        let var = &d.free_symbols;
        let mut p: Option<Z> = None;
        for (q, c) in &d.coeff.0 {
            if let Node::Pow([_, e]) = q.node() {
                if !c.is_zero() {
                    p = as_z(e);
                }
            }
        }
        let k = Z::from(var.len());
        let n = -d.coeff.get(&self.one());
        let mut result = SolutionSet::new(var, params);
        if n.is_negative() || limit.below_one() {
            return Ok(result);
        }
        let p = p.ok_or_else(|| Error::Type("power_representation() needs an exponent".into()))?;
        let reps = PowerRepresentation::new(&n, &p, &k, false)?;
        self.signed_representations(&mut result, var, reps, limit)?;
        Ok(result)
    }
    fn diop_solve_pythagorean(&self, d: &DiopEq, params: &[Expr]) -> Result<SolutionSet> {
        let mut coeff = d.coeff.clone();
        let var = &d.free_symbols;
        let n = d.dimension;
        let sq: Vec<Expr> = var.iter().map(|v| self.diop_sq(v)).collect();
        let s3: Z = (0..3).map(|i| sgn(&coeff.get(&sq[i]))).sum();
        if s3.is_negative() {
            for (_, c) in coeff.0.iter_mut() {
                *c = -c.clone();
            }
        }
        let mut result = SolutionSet::new(var, params);
        let mut index = 0;
        for (i, s) in sq.iter().enumerate() {
            if coeff.get(s).is_negative() {
                index = i;
            }
        }
        let m = params;
        let ith = self.add_(m.iter().map(|mi| self.diop_sq(mi)).collect());
        let mut l = vec![self.sub_(&ith, &self.mul_(vec![self.int(2), self.diop_sq(&m[n - 2])]))];
        for mi in &m[..n - 2] {
            l.push(self.mul_(vec![self.int(2), mi.clone(), m[n - 2].clone()]));
        }
        let mut sol = l[..index].to_vec();
        sol.push(ith);
        sol.extend(l[index..].iter().cloned());
        let isqrt = |v: &Z| -> Result<Z> {
            let (r, exact) = bela_ntheory::integer_nthroot(v, 2);
            if exact {
                Ok(r)
            } else {
                Err(Error::Type("ilcm of a non-integer".into()))
            }
        };
        let mut lcm = Z::one();
        for (i, s) in sq.iter().enumerate() {
            let cv = coeff.get(s);
            if i == index || (index > 0 && i == 0) || (index == 0 && i == 1) {
                lcm = ilcm(&[lcm, isqrt(&cv.abs())?]);
            } else {
                let r = isqrt(&cv)?;
                lcm = ilcm(&[
                    lcm,
                    if r.is_odd() {
                        r.clone()
                    } else {
                        r.div_floor(&z(2))
                    },
                ]);
            }
        }
        for (i, s) in sq.iter().enumerate() {
            let den = isqrt(&coeff.get(s).abs())?;
            sol[i] = self.div_(
                &self.mul_(vec![zexpr(self, &lcm), sol[i].clone()]),
                &zexpr(self, &den),
            );
        }
        result.add(self, sol)?;
        Ok(result)
    }
}
