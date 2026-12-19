//! The methods of `ImplicitRegion(Tuple(variables), equation)`, as
//! SymPy's `sympy/vector/implicitregion.py`: its degree, a regular point
//! (a conic's from [`super::conic_point`]), the singular points and their
//! multiplicities, and the rational parametrization of a monoid.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_polytools::prelude::PolyApiContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};
use crate::order::sympy_args;

/// A parameter of `rational_parametrization`: a name (`_symbol(name,
/// real=True)`) or a symbol, used as given.
#[derive(Clone, Debug)]
pub enum RegionParam {
    Name(String),
    Symbol(Expr),
}

impl RegionParam {
    fn is_name(&self, n: &str) -> bool {
        matches!(self, RegionParam::Name(s) if s == n)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait ImplicitRegionContext {
    /// `total_degree(e)`.
    fn total_degree(&self, e: &Expr) -> Result<i64>;
    /// `region.multiplicity(point)`: the multiplicity of a singular point
    /// of an `ImplicitRegion`.
    fn region_multiplicity(&self, r: &Expr, point: &[Expr]) -> Result<i64>;
    /// `region.singular_points()`: `nonlinsolve` of the equation and its
    /// partial derivatives.
    fn region_singular_points(&self, r: &Expr) -> Result<Expr>;
    /// `conic_coeff(variables, equation)`: `(a, b, c, d, e, f)`.
    fn conic_coeff(&self, vars: &[Expr], eq: &Expr) -> Result<[Expr; 6]>;
    /// `region.regular_point()`.
    fn region_regular_point(&self, r: &Expr) -> Result<Vec<Expr>>;
    /// `region.regular_point()`, and whether SymPy gives its first two
    /// coordinates as Python `int`s (a point of a surface, found by
    /// trying integer `x` and `y`).
    fn region_regular_point_typed(&self, r: &Expr) -> Result<(Vec<Expr>, bool)>;
    /// `region.rational_parametrization(parameters, reg_point)`.
    fn rational_parametrization(
        &self,
        r: &Expr,
        parameters: &[RegionParam],
        reg_point: Option<&[Expr]>,
    ) -> Result<Vec<Expr>>;
    /// `parametric_region_list(region, parameters)` of an
    /// `ImplicitRegion`: its rational parametrization with each parameter
    /// `p` replaced by `tan(p/2)` (and the result `trigsimp`ed), over
    /// `(p, 0, 2*pi)`.
    fn implicit_region_parametric(&self, r: &Expr, parameters: &[RegionParam]) -> Result<Expr>;
}

impl ImplicitRegionContext for crate::Context {
    fn total_degree(&self, e: &Expr) -> Result<i64> {
        if e.as_number().is_some() {
            return Ok(0);
        }
        let p = self.poly_new(e, &[], None)?;
        Ok(self
            .poly_terms(&p)
            .iter()
            .map(|(m, _)| m.iter().sum::<usize>() as i64)
            .max()
            .unwrap_or(0))
    }
    fn region_multiplicity(&self, r: &Expr, point: &[Expr]) -> Result<i64> {
        let (vars, eq) = (r.args()[0].args(), &r.args()[1]);
        let mut e = eq.clone();
        for (v, p) in vars.iter().zip(point) {
            e = self.subs_(&e, v, &self.add_(vec![v.clone(), p.clone()]))?;
        }
        let e = self.expand(&e)?;
        let args = sympy_args(&e);
        if args.is_empty() {
            return self.total_degree(&e);
        }
        let mut m = i64::MAX;
        for t in &args {
            m = m.min(self.total_degree(t)?);
        }
        Ok(m)
    }
    fn region_singular_points(&self, r: &Expr) -> Result<Expr> {
        let (vars, eq) = (r.args()[0].args(), &r.args()[1]);
        let mut eqs = vec![eq.clone()];
        for v in vars {
            eqs.push(self.diff1(eq, v)?);
        }
        crate::ext::solve::nonlinsolve(self, &eqs, vars)
    }
    fn conic_coeff(&self, vars: &[Expr], eq: &Expr) -> Result<[Expr; 6]> {
        if self.total_degree(eq)? != 2 {
            return Err(super::value_error(""));
        }
        let (x, y) = (&vars[0], &vars[1]);
        let eq = self.expand(eq)?;
        let two = self.int(2);
        Ok([
            self.coeff_n(&eq, &self.pow_(x, &two), 1),
            self.coeff_n(&eq, &self.mul_(vec![x.clone(), y.clone()]), 1),
            self.coeff_n(&eq, &self.pow_(y, &two), 1),
            self.coeff_n(&self.coeff_n(&eq, x, 1), y, 0),
            self.coeff_n(&self.coeff_n(&eq, y, 1), x, 0),
            self.coeff_n(&self.coeff_n(&eq, x, 0), y, 0),
        ])
    }
    fn region_regular_point(&self, r: &Expr) -> Result<Vec<Expr>> {
        self.region_regular_point_typed(r).map(|(p, _)| p)
    }
    fn region_regular_point_typed(&self, r: &Expr) -> Result<(Vec<Expr>, bool)> {
        let (vars, eq) = (r.args()[0].args(), &r.args()[1]);
        let reals = self.reals();
        match vars.len() {
            1 => {
                let s = crate::ext::solve::solveset(self, eq, &vars[0], &reals)?;
                return Ok((vec![self.region_first(&s)?], false));
            }
            2 if self.total_degree(eq)? == 2 => {
                let k = self.conic_coeff(vars, eq)?;
                let disc = self.pow_(&k[1], &self.int(2));
                let four_ac = self.mul_(vec![self.int(4), k[0].clone(), k[2].clone()]);
                let (x, y) = if disc == four_ac {
                    self.conic_point_parabola(&k)?
                } else {
                    self.conic_point_ellipse(&k)?
                };
                return Ok((vec![x, y], false));
            }
            3 => {
                for xr in -10..10 {
                    for yr in -10..10 {
                        let (xr, yr) = (self.int(xr), self.int(yr));
                        let sub = self.subs_dict(
                            eq,
                            &[(vars[0].clone(), xr.clone()), (vars[1].clone(), yr.clone())],
                        )?;
                        let s = crate::ext::solve::solveset(self, &sub, &vars[2], &reals)?;
                        if self.set_is_empty(&s)? != Some(true) {
                            let complexes = self.complexes();
                            let all =
                                crate::ext::solve::solveset_full(self, &sub, None, &complexes)?;
                            return Ok((vec![xr, yr, self.region_first(&all)?], true));
                        }
                    }
                }
            }
            _ => {}
        }
        let singular = self.region_singular_points(r)?;
        if !self.region_set_items(&singular)?.is_empty() {
            // SymPy's `list[self.singular_points()][0]`.
            return Err(Error::Type(format!(
                "list[{singular}] is not a generic class"
            )));
        }
        Err(Error::NotImplemented(String::new()))
    }
    fn rational_parametrization(
        &self,
        r: &Expr,
        parameters: &[RegionParam],
        reg_point: Option<&[Expr]>,
    ) -> Result<Vec<Expr>> {
        let (vars, eq) = (r.args()[0].args(), &r.args()[1]);
        let degree = self.total_degree(eq)?;
        if degree == 1 {
            return match vars.len() {
                1 => Ok(vec![eq.clone()]),
                2 => {
                    let y = crate::ext::solve::solveset(self, eq, &vars[1], &self.complexes())?;
                    Ok(vec![vars[0].clone(), self.region_first(&y)?])
                }
                _ => Err(Error::NotImplemented(String::new())),
            };
        }
        let mut point: Vec<Expr> = vec![];
        let singular = self.region_set_items(&self.region_singular_points(r)?)?;
        if degree == 2 {
            point = match reg_point {
                Some(p) => p.to_vec(),
                None => match singular.first() {
                    Some(s) => Self::point_coords(s),
                    None => self.region_regular_point(r)?,
                },
            };
        }
        for spoint in &singular {
            let mut spoint = Self::point_coords(spoint);
            let syms = self.free_symbols_sorted(&self.tuple_(spoint.clone()));
            if !syms.is_empty() {
                let rep: Vec<(Expr, Expr)> =
                    syms.iter().map(|s| (s.clone(), self.int(2))).collect();
                spoint = spoint
                    .iter()
                    .map(|s| self.subs_dict(s, &rep))
                    .collect::<Result<_>>()?;
            }
            if self.region_multiplicity(r, &spoint)? == degree - 1 {
                point = spoint;
                break;
            }
        }
        if point.is_empty() {
            // The region is not a monoid.
            return Err(Error::NotImplemented(String::new()));
        }
        let mut shifted = eq.clone();
        for (v, p) in vars.iter().zip(&point) {
            shifted = self.subs_(&shifted, v, &self.add_(vec![v.clone(), p.clone()]))?;
        }
        let shifted = self.expand(&shifted)?;
        let (mut hn, mut hn_1) = (vec![], vec![]);
        for term in sympy_args(&shifted) {
            if self.total_degree(&term)? == degree {
                hn.push(term);
            } else {
                hn_1.push(term);
            }
        }
        // SymPy sums the terms onto the int 0, which has no `subs`.
        let no_terms = hn.is_empty() || hn_1.is_empty();
        let hn = self.add_(hn);
        let hn_1 = self.neg_(&self.add_(hn_1));
        let n = vars.len();
        if n != 2 && n != 3 {
            return Err(Error::NotImplemented(String::new()));
        }
        // The homogenizing variable and the parameters, in the order of
        // the region's variables.
        let mut syms = Vec::with_capacity(n);
        if n == 2 {
            let p1 = parameters
                .first()
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            let s = if p1.is_name("s") { "s_" } else { "s" };
            syms.push(self.symbol_with(s, &[(crate::assume::Fact::Real, true)])?);
            syms.push(self.region_symbol(p1)?);
        } else {
            let [p1, p2] = parameters else {
                return Err(super::value_error(format!(
                    "not enough values to unpack (expected 2, got {})",
                    parameters.len()
                )));
            };
            let rname = if parameters.iter().any(|p| p.is_name("r")) {
                "r_"
            } else {
                "r"
            };
            syms.push(self.symbol_with(rname, &[(crate::assume::Fact::Real, true)])?);
            syms.push(self.region_symbol(p2)?);
            syms.push(self.region_symbol(p1)?);
        }
        if no_terms {
            return Err(Error::Attribute(
                "'int' object has no attribute 'subs'".into(),
            ));
        }
        let rep: Vec<(Expr, Expr)> = vars.iter().cloned().zip(syms.iter().cloned()).collect();
        let hn = self.subs_dict(&hn, &rep)?;
        let hn_1 = self.subs_dict(&hn_1, &rep)?;
        let ratio = self.div_(&hn_1, &hn);
        let lead = &syms[0];
        syms.iter()
            .zip(&point)
            .map(|(s, p)| {
                let par = self.subs_(
                    &self.mul_(vec![s.clone(), ratio.clone()]),
                    lead,
                    &self.one(),
                )?;
                Ok(self.add_(vec![par, p.clone()]))
            })
            .collect()
    }
    fn implicit_region_parametric(&self, r: &Expr, parameters: &[RegionParam]) -> Result<Expr> {
        let mut def = self.rational_parametrization(r, parameters, None)?;
        let mut bounds = vec![];
        for i in 0..r.args()[0].args().len().saturating_sub(1) {
            let p = parameters
                .get(i)
                .ok_or_else(|| Error::Index("tuple index out of range".into()))?;
            let p = self.region_symbol(p)?;
            let half = self.func(crate::expr::Func::Tan, &[self.div_(&p, &self.int(2))])?;
            def = def
                .iter()
                .map(|e| self.trigsimp(&self.subs_(e, &p, &half)?, "matching", false))
                .collect::<Result<_>>()?;
            let two_pi = self.mul_(vec![self.int(2), self.special(crate::expr::Special::Pi)]);
            bounds.push(self.tuple_(vec![p, self.zero(), two_pi]));
        }
        self.parametric_region(def, &bounds)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ImplicitRegionContextInternal {
    /// `list(s)` for a finite set (`len`, indexing and iteration).
    fn region_set_items(&self, s: &Expr) -> Result<Vec<Expr>>;
    /// `list(s)[0]`.
    fn region_first(&self, s: &Expr) -> Result<Expr>;
    /// The components of a point: a `Tuple`'s arguments.
    fn point_coords(p: &Expr) -> Vec<Expr>;
    /// `_symbol(p, real=True)`.
    fn region_symbol(&self, p: &RegionParam) -> Result<Expr>;
}

impl ImplicitRegionContextInternal for crate::Context {
    fn region_set_items(&self, s: &Expr) -> Result<Vec<Expr>> {
        match s.node() {
            Node::Compound(Compound::EmptySet, _) => Ok(vec![]),
            Node::Compound(Compound::FiniteSet, a) => Ok(a.to_vec()),
            _ => Err(Error::Type(format!("Unable to iterate over {s}"))),
        }
    }
    fn region_first(&self, s: &Expr) -> Result<Expr> {
        self.region_set_items(s)?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Index("list index out of range".into()))
    }
    fn point_coords(p: &Expr) -> Vec<Expr> {
        match p.node() {
            Node::Compound(Compound::Tuple, a) => a.to_vec(),
            _ => vec![p.clone()],
        }
    }
    fn region_symbol(&self, p: &RegionParam) -> Result<Expr> {
        match p {
            RegionParam::Name(n) => self.symbol_with(n, &[(crate::assume::Fact::Real, true)]),
            RegionParam::Symbol(s) => Ok(s.clone()),
        }
    }
}
