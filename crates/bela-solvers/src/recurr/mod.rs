//! Linear recurrence solvers, after SymPy 1.14 solvers/recurr.py.
//! Abramov--Bronstein--Petkovsek (ISSAC 1995), Abramov (ISSAC 1995),
//! and Petkovsek's Hyper algorithm (1992).
//! Copyright (c) SymPy Development Team. BSD-3-Clause.
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;
use crate::{Error, Expr, Result};
use bela_polytools::poly::Poly;
use bela_polytools::prelude::DispersionContext as _;
use bela_polytools::prelude::PolyApiContext as _;
use bela_polytools::prelude::PolyApiDivisionContext as _;
use bela_polytools::prelude::PolyApiGcdContext as _;
use bela_polytools::prelude::PolyApiRepresentationContext as _;
use bela_polytools::prelude::PolyFactorizationContext as _;
use bela_polytools::prelude::PolyMoreContext as _;
use bela_polytools::prelude::RootsContext as _;
use bela_polytools::prelude::RootsResultsContext as _;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
use bela_polytools::roots::RootsOpts;

pub type RecurrenceSolution = Option<(Expr, Vec<Expr>)>;

mod verify;

#[cfg(test)]
mod tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait RecurrContext {
    /// Derive the indicial degree bound; solve the full coefficient system,
    /// never a fixed low-degree search.
    fn rsolve_poly(
        &self,
        coeffs: &[Expr],
        f: &Expr,
        n: &Expr,
        shift: i64,
    ) -> Result<RecurrenceSolution>;
    /// Abramov's universal denominator, via the existing dispersion API.
    fn rsolve_ratio(&self, coeffs: &[Expr], f: &Expr, n: &Expr) -> Result<RecurrenceSolution>;
    /// Petkovsek's Hyper: similar-term reduction followed by factor-pair
    /// candidate generation, indicial roots, and Casoratian independence.
    fn rsolve_hyper(&self, coeffs: &[Expr], f: &Expr, n: &Expr) -> Result<RecurrenceSolution>;
    /// Public equation normalization and exact initial-condition solve.
    /// Initial expressions are evaluated at the index of their own key,
    /// substituting only the recurrence variable.
    fn rsolve(&self, f: &Expr, y: &Expr, init: &[(Expr, Expr)]) -> Result<Option<Expr>>;
}

impl RecurrContext for crate::Context {
    fn rsolve_poly(
        &self,
        coeffs: &[Expr],
        f: &Expr,
        n: &Expr,
        shift: i64,
    ) -> Result<RecurrenceSolution> {
        if coeffs.is_empty() {
            return Err(Error::Index("list index out of range".into()));
        }
        if !self.rec_is_poly(f, n)? {
            return Ok(None);
        }
        let fp = self.rec_poly(f, n)?;
        let ps: Vec<Poly> = coeffs
            .iter()
            .map(|c| self.rec_poly(c, n))
            .collect::<Result<_>>()?;
        let r = ps.len() - 1;
        let mut leading = Vec::new();
        let mut transformed = Vec::new();
        let mut b = i64::MIN;
        for i in 0..=r {
            let mut p = self.zero();
            for (j, pj) in ps.iter().enumerate().skip(i) {
                p = self.add_(vec![
                    p,
                    self.mul_(vec![self.rec_binomial(j, i as i64), self.poly_as_expr(pj)]),
                ]);
            }
            let p = self.rec_poly(&p, n)?;
            let d = self.poly_degree(&p, 0);
            if let Some(d) = d {
                b = b.max(d - i as i64);
            }
            leading.push((d, self.poly_lc(&p)));
            transformed.push(self.poly_as_expr(&p));
        }
        if b == i64::MIN {
            return Err(Error::Type("Cannot convert -oo to int".into()));
        }
        let x = self.dummy(Some("x"), &[], None)?;
        let mut ind = self.zero();
        let mut falling = self.one();
        for (i, (d, c)) in leading.iter().enumerate() {
            if d.map(|d| d - i as i64) == Some(b) {
                ind = self.add_(vec![ind, self.mul_(vec![c.clone(), falling.clone()])]);
            }
            falling = self.mul_(vec![falling, self.sub_(&x, &self.int(i as i64))]);
        }
        let mut degree = -b - 1;
        if !f.is_zero() {
            degree = degree.max(self.poly_degree(&fp, 0).unwrap_or(0) - b);
        }
        for root in self.rec_roots(&ind, &x)? {
            if let Some(k) = Self::rec_nonnegative(&root) {
                degree = degree.max(k);
            }
        }
        if degree < 0 {
            return Ok(if f.is_zero() {
                Some((self.zero(), vec![]))
            } else {
                None
            });
        }
        if degree > r as i64 {
            return self.rec_poly_large(&transformed, f, n, degree, b, shift);
        }
        let cs: Vec<_> = (0..=degree)
            .map(|i| self.symbol(&format!("C{}", i + shift)))
            .collect();
        let y = self.add_(
            cs.iter()
                .enumerate()
                .map(|(i, c)| self.mul_(vec![c.clone(), self.pow_(n, &self.int(i as i64))]))
                .collect(),
        );
        let mut eq = self.neg_(f);
        for (i, a) in coeffs.iter().enumerate() {
            eq = self.add_(vec![
                eq,
                self.mul_(vec![a.clone(), self.rec_shift(&y, n, i as i64)?]),
            ]);
        }
        // An empty coefficient solution may mean no constraints or an
        // inconsistent system. Only the former makes the free ansatz valid.
        let solutions = match self.solve_undetermined_coeffs(
            &eq,
            &cs,
            std::slice::from_ref(n),
            &Default::default(),
        )? {
            None => return Ok(None),
            Some(crate::solve::SolveOutput::Dict(d)) => d,
            Some(_) => vec![],
        };
        if solutions.is_empty() && !self.expand(&eq)?.is_zero() {
            return Ok(None);
        }
        let mut result = self.subs_dict(&y, &solutions)?;
        let free: Vec<_> = cs
            .iter()
            .filter(|c| !solutions.iter().any(|(k, _)| k == *c))
            .cloned()
            .collect();
        if free.len() != cs.len() {
            // Renumber the free constants so they are contiguous.
            result = crate::ode_helpers::xreplace(
                &result,
                &free
                    .iter()
                    .cloned()
                    .zip(cs.iter().cloned())
                    .collect::<Vec<_>>(),
            )?;
        }
        Ok(Some((result, cs[..free.len()].to_vec())))
    }
    fn rsolve_ratio(&self, coeffs: &[Expr], f: &Expr, n: &Expr) -> Result<RecurrenceSolution> {
        if !self.rec_is_poly(f, n)? {
            return Ok(None);
        }
        if coeffs.is_empty() {
            return Err(Error::Index("list index out of range".into()));
        }
        let r = coeffs.len() - 1;
        let mut a = self.rec_poly(&self.rec_shift(&coeffs[r], n, -(r as i64))?, n)?;
        let mut b = self.rec_poly(&coeffs[0], n)?;
        if self.poly_degree(&a, 0).unwrap_or(-1) < 1 || self.poly_degree(&b, 0).unwrap_or(-1) < 1 {
            return self.rsolve_poly(coeffs, f, n, 0);
        }
        let dispersion = self
            .poly_dispersionset(&a, Some(&b))?
            .iter()
            .filter_map(Self::rec_nonnegative)
            .max();
        let Some(h) = dispersion else {
            return self.rsolve_poly(coeffs, f, n, 0);
        };
        let mut denom = self.one();
        for i in (0..=h).rev() {
            let d = self.poly_gcd2(&a, &self.poly_shift(&b, &self.int(i))?)?;
            a = self.poly_quo(&a, &d)?;
            b = self.poly_quo(&b, &self.poly_shift(&d, &self.int(-i))?)?;
            for j in 0..=i {
                denom = self.mul_(vec![
                    denom,
                    self.poly_as_expr(&self.poly_shift(&d, &self.int(-j))?),
                ]);
            }
        }
        let mut nums = vec![];
        let mut dens = vec![];
        for (i, c) in coeffs.iter().enumerate() {
            let cp = self.rec_poly(c, n)?;
            let dp = self.rec_poly(&self.rec_shift(&denom, n, i as i64)?, n)?;
            let g = self.poly_gcd2(&cp, &dp)?;
            nums.push(self.poly_as_expr(&self.poly_quo(&cp, &g)?));
            dens.push(self.poly_as_expr(&self.poly_quo(&dp, &g)?));
        }
        for (i, num) in nums.iter_mut().enumerate() {
            *num = self.mul_(
                std::iter::once(num.clone())
                    .chain(
                        dens.iter()
                            .enumerate()
                            .filter(|(j, _)| *j != i)
                            .map(|(_, d)| d.clone()),
                    )
                    .collect(),
            );
        }
        let rhs = self.mul_(std::iter::once(f.clone()).chain(dens).collect());
        let Some((sol, cs)) = self.rsolve_poly(&nums, &rhs, n, 0)? else {
            return Ok(None);
        };
        Ok(Some((self.rec_simplify(&self.div_(&sol, &denom))?, cs)))
    }
    fn rsolve_hyper(&self, coeffs: &[Expr], f: &Expr, n: &Expr) -> Result<RecurrenceSolution> {
        if coeffs.is_empty() {
            return Err(Error::Index("list index out of range".into()));
        }
        let r = coeffs.len() - 1;
        let mut result = self.zero();
        if !f.is_zero() {
            let mut groups: Vec<Expr> = vec![];
            for g in self.make_add_args(&self.expand(f)?) {
                if self.hypersimp(&g, n)?.is_none() {
                    return Ok(None);
                }
                let mut index = None;
                for (i, h) in groups.iter().enumerate() {
                    if self.hypersimilar(&g, h, n)? {
                        index = Some(i);
                        break;
                    }
                }
                if let Some(i) = index {
                    groups[i] = self.add_(vec![groups[i].clone(), g]);
                } else {
                    groups.push(g);
                }
            }
            for g in groups {
                let Some(s) = self.hypersimp(&g, n)? else {
                    return Err(Error::Attribute(
                        "'NoneType' object has no attribute 'subs'".into(),
                    ));
                };
                let mut factor = self.one();
                let mut polys = coeffs.to_vec();
                let mut dens = vec![self.one(); r + 1];
                for j in 1..=r {
                    factor = self.cancel(
                        &self.mul_(vec![factor, self.rec_shift(&s, n, j as i64 - 1)?]),
                        &[],
                    )?;
                    let (p, q) = self.as_numer_denom(&factor);
                    polys[j] = self.mul_(vec![polys[j].clone(), p]);
                    dens[j] = q;
                }
                for (j, p) in polys.iter_mut().enumerate() {
                    *p = self.mul_(
                        std::iter::once(p.clone())
                            .chain(
                                dens.iter()
                                    .enumerate()
                                    .filter(|(k, _)| *k != j)
                                    .map(|(_, q)| q.clone()),
                            )
                            .collect(),
                    );
                }
                let rhs = self.mul_(dens);
                let sol = self.rsolve_ratio(&polys, &rhs, n)?;
                let sol = match sol {
                    Some(v) => Some(v),
                    None => self.rsolve_poly(&polys, &rhs, n, 0)?,
                };
                let Some((v, cs)) = sol else { return Ok(None) };
                let v = self.subs_dict(
                    &v,
                    &cs.into_iter().map(|c| (c, self.zero())).collect::<Vec<_>>(),
                )?;
                if v.is_zero() {
                    return Ok(None);
                }
                result = self.add_(vec![result, self.mul_(vec![g, v])]);
            }
            result = self.rec_simplify(&result)?;
        }
        let proots = self.rec_roots(&coeffs[0], n)?;
        let qroots = self.rec_roots(&self.rec_shift(&coeffs[r], n, 1 - r as i64)?, n)?;
        let mut pairs = vec![];
        for p in &proots {
            pairs.push((self.sub_(n, p), self.one()));
        }
        pairs.push((self.one(), self.one()));
        for p in &proots {
            for q in &qroots {
                let skip = match (Self::rec_integer(p), Self::rec_integer(q)) {
                    (Some(p), Some(q)) => p <= q,
                    _ => false,
                };
                if !skip {
                    pairs.push((self.sub_(n, p), self.sub_(n, q)));
                }
            }
        }
        for q in &qroots {
            pairs.push((self.one(), self.sub_(n, q)));
        }
        let zvar = self.dummy(Some("Z"), &[], None)?;
        let mut kernel = vec![];
        for (a, b) in pairs {
            let divisor = self.rec_poly(
                &self.mul_(vec![a.clone(), self.rec_shift(&b, n, r as i64 - 1)?]),
                n,
            )?;
            let mut polys = vec![];
            let mut degree = -1;
            for (i, c) in coeffs.iter().enumerate() {
                let mut factors = vec![c.clone()];
                for j in 0..i {
                    factors.push(self.rec_shift(&a, n, j as i64)?);
                }
                for j in i..r {
                    factors.push(self.rec_shift(&b, n, j as i64)?);
                }
                let poly = self.poly_quo(&self.rec_poly(&self.mul_(factors), n)?, &divisor)?;
                degree = degree.max(self.poly_degree(&poly, 0).unwrap_or(-1));
                polys.push(poly);
            }
            if degree < 0 {
                return Ok(None);
            }
            let ind = self.add_(
                polys
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        self.mul_(vec![
                            self.poly_nth(p, &[degree as usize]),
                            self.pow_(&zvar, &self.int(i as i64)),
                        ])
                    })
                    .collect(),
            );
            for z in self.rec_roots(&ind, &zvar)? {
                if z.is_zero() {
                    continue;
                }
                let transformed: Vec<_> = polys
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        self.mul_(vec![
                            self.poly_as_expr(p),
                            self.pow_(&z, &self.int(i as i64)),
                        ])
                    })
                    .collect();
                let simple_constant = degree == 0
                    && !self
                        .rec_simplify(
                            &self.add_(
                                transformed
                                    .iter()
                                    .enumerate()
                                    .skip(1)
                                    .map(|(i, c)| self.mul_(vec![c.clone(), self.int(i as i64)]))
                                    .collect(),
                            ),
                        )?
                        .is_zero();
                if simple_constant && a == self.one() && b == self.one() {
                    let ratio = self.rec_simplify(&z)?;
                    let k = self.pow_(&ratio, n);
                    // Distinct characteristic roots have nonzero Vandermonde
                    // Casoratian; no expensive radical determinant is needed.
                    if !kernel.contains(&k) {
                        kernel.push(k);
                    }
                    continue;
                }
                let Some((sol, cs)) = self.rsolve_poly(&transformed, &self.zero(), n, 0)? else {
                    continue;
                };
                for c in cs {
                    let cn = self.expr_coeff(&self.expand(&sol)?, &c);
                    if cn.is_zero() {
                        continue;
                    }
                    let ratio = self.rec_simplify(&self.div_(
                        &self.mul_(vec![z.clone(), a.clone(), self.rec_shift(&cn, n, 1)?]),
                        &self.mul_(vec![b.clone(), cn]),
                    ))?;
                    let (_, den) = self.as_numer_denom(&ratio);
                    let mut n0 = self.zero();
                    for root in self.rec_roots(&den, n)? {
                        if super::util::has(&root, &self.imaginary_unit()) {
                            return Ok(None);
                        }
                        let next = self.add_(vec![root, self.one()]);
                        if crate::assume::ask(
                            &self.rec_simplify(&self.sub_(&next, &n0))?,
                            crate::assume::Fact::Positive,
                        ) == Some(true)
                        {
                            n0 = next;
                        }
                    }
                    let limit = self.tuple(&[n.clone(), n0, self.sub_(n, &self.one())])?;
                    let prod =
                        self.limits_new(crate::expr::Compound::Product, &ratio, &[limit], 1)?;
                    let mut k = self.product_doit(&prod, true)?;
                    if super::util::has_where(&k, |e| {
                        matches!(
                            e.node(),
                            crate::expr::Node::Func(
                                crate::expr::Func::Factorial
                                    | crate::expr::Func::RisingFactorial
                                    | crate::expr::Func::FallingFactorial,
                                _
                            )
                        )
                    }) {
                        k = self.rec_simplify(&k)?;
                    }
                    if self.rec_basis_independent(&kernel, &k, n)? {
                        kernel.push(k);
                    }
                }
            }
        }
        kernel.sort_by_key(crate::order::sort_key);
        let cs: Vec<_> = (0..kernel.len())
            .map(|i| self.symbol(&format!("C{i}")))
            .collect();
        for (c, k) in cs.iter().zip(kernel) {
            result = self.add_(vec![result, self.mul_(vec![c.clone(), k])]);
        }
        Ok(Some((result, cs)))
    }
    fn rsolve(&self, f: &Expr, y: &Expr, init: &[(Expr, Expr)]) -> Result<Option<Expr>> {
        use crate::display::to_str;
        use crate::expr::{Compound, Node};
        let Node::Apply(head, args) = y.node() else {
            return Err(Error::InvalidArgument(
                "expected an applied function".into(),
            ));
        };
        if args.len() != 1 {
            return Err(Error::InvalidArgument(
                "expected a univariate function".into(),
            ));
        }
        let n = &args[0];
        let f_original = if let Node::Compound(Compound::Equality, a) = f.node() {
            self.sub_(&a[0], &a[1])
        } else {
            f.clone()
        };
        let equation = self.expand(&f_original)?;
        let terms = super::util::atoms_where(
            &equation,
            |e| matches!(e.node(),Node::Apply(h,_) if h==head),
        );
        if terms.is_empty() {
            return Err(Error::InvalidArgument("no recurrence terms".into()));
        }
        let mut shifts = vec![];
        for t in &terms {
            let shift = self.expand(&self.sub_(&t.args()[0], n))?;
            let Some(k) = Self::rec_integer(&shift) else {
                return Err(Error::InvalidArgument(format!(
                    "'{}({} + k)' expected, got '{}'",
                    head.name(),
                    to_str(n),
                    to_str(t)
                )));
            };
            shifts.push(k);
        }
        for term in self.make_add_args(&equation) {
            for dep in self.make_mul_args(&term) {
                if terms.iter().any(|t| super::util::has(&dep, t)) && !terms.contains(&dep) {
                    return Err(Error::InvalidArgument(format!(
                        "'{}({} + k)' expected, got '{}'",
                        head.name(),
                        to_str(n),
                        to_str(&dep)
                    )));
                }
            }
        }
        let unknowns: Vec<_> = (0..terms.len())
            .map(|_| self.dummy(None, &[], None))
            .collect::<Result<_>>()?;
        let f = self.subs_dict(
            &equation,
            &terms
                .iter()
                .cloned()
                .zip(unknowns.iter().cloned())
                .collect::<Vec<_>>(),
        )?;
        // Explicitly verify linearity before extracting coefficients, preserving
        // the public ValueError for powers/products of dependent terms.
        let dicts = self
            .linear_eq_to_dict(&[f], &unknowns)
            .map_err(|e| match e {
                Error::InvalidArgument(ref message)
                    if message.trim_start().starts_with("nonlinear") =>
                {
                    Error::InvalidArgument(format!(
                        "'{}({} + k)' expected, got a nonlinear term",
                        head.name(),
                        to_str(n)
                    ))
                }
                e => e,
            })?;
        let (ind, dict) = &dicts[0];
        if !ind.is_zero() {
            for t in self.make_add_args(&self.expand(ind)?) {
                if self.hypersimp(&t, n)?.is_none() {
                    return Err(Error::InvalidArgument(format!(
                        "The independent term should be a sum of hypergeometric functions, got '{}'",
                        to_str(ind)
                    )));
                }
            }
        }
        let min = (*shifts.iter().min().unwrap()).min(0);
        let max = *shifts.iter().max().unwrap();
        let mut coeffs = vec![self.zero(); (max - min + 1) as usize];
        let mut original_coeffs = coeffs.clone();
        let mut common = self.rec_poly(&self.one(), n)?;
        for (i, u) in unknowns.iter().enumerate() {
            let a = dict
                .iter()
                .find(|(s, _)| s == u)
                .map(|(_, a)| a.clone())
                .unwrap_or_else(|| self.zero());
            original_coeffs[(shifts[i] - min) as usize] = a.clone();
            let a = self.rec_simplify(&a)?;
            let (p, q) = self.as_numer_denom(&a);
            if !self.rec_is_poly(&p, n)? || !self.rec_is_poly(&q, n)? {
                return Err(Error::InvalidArgument(format!(
                    "Polynomial or rational function expected, got '{}'",
                    to_str(&a)
                )));
            }
            common = self.poly_lcm2(&common, &self.rec_poly(&q, n)?)?;
            coeffs[(shifts[i] - min) as usize] = a;
        }
        let (_, iq) = self.as_numer_denom(ind);
        if self.rec_is_poly(&iq, n)? {
            common = self.poly_lcm2(&common, &self.rec_poly(&iq, n)?)?;
        }
        let common = self.poly_as_expr(&common);
        for a in &mut coeffs {
            *a = self.expand(&self.rec_shift(
                &self.cancel(&self.mul_(vec![common.clone(), a.clone()]), &[])?,
                n,
                -min,
            )?)?;
        }
        let rhs = self.expand(&self.rec_shift(
            &self.cancel(&self.mul_(vec![self.neg_(ind), common]), &[])?,
            n,
            -min,
        )?)?;
        let Some((mut solution, cs)) = self.rsolve_hyper(&coeffs, &rhs, n)? else {
            return Ok(None);
        };
        if cs.is_empty() && init.is_empty() && rhs.is_zero() {
            // Only 0 was found, which is not the general solution.
            return Ok(None);
        }
        let mut initial_values = Vec::with_capacity(init.len());
        for (k, v) in init {
            let k = match k.node() {
                Node::Apply(h, a) if h == head && a.len() == 1 => &a[0],
                _ => k,
            };
            let Some(index) = Self::rec_integer(k) else {
                return Err(Error::InvalidArgument(format!(
                    "Integer or term expected, got '{}'",
                    to_str(k)
                )));
            };
            // An initial-value expression is evaluated at its own index.
            // Use the same value for fitting, exact verification, and stepping.
            initial_values.push((index, self.subs(v, n, &self.int(index))?));
        }
        if !cs.is_empty() && !initial_values.is_empty() {
            let mut eqs = Vec::with_capacity(initial_values.len());
            for (k, v) in &initial_values {
                let k = self.int(*k);
                let mut eq = self.sub_(&self.subs(&solution, n, &k)?, v);
                if super::util::has(&eq, &self.nan()) {
                    eq = self.sub_(&self.limit(&solution, n, &k, "+")?, v);
                }
                eqs.push(eq);
            }
            let Some(vals) = self.rec_linear(&eqs, &cs)? else {
                return Ok(None);
            };
            solution = self.subs_dict(&solution, &cs.into_iter().zip(vals).collect::<Vec<_>>())?;
        }
        if !verify::initial(self, n, &initial_values, &solution)? {
            return Ok(None);
        }
        let original_rhs = self.neg_(ind);
        let original_terms = super::util::atoms_where(
            &f_original,
            |e| matches!(e.node(),Node::Apply(h,_) if h==head),
        );
        if (original_rhs.is_zero()
            && original_coeffs.iter().all(|a| !super::util::has(a, n))
            && verify::geometric(self, &f_original, &original_terms, min, n, &solution)?)
            || (verify::prefix(
                self,
                &original_coeffs,
                &original_rhs,
                n,
                min,
                &initial_values,
                &solution,
            )? && verify::equation(self, &f_original, &original_terms, n, &solution)?)
        {
            return Ok(Some(solution));
        }
        Ok(None)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait RecurrContextInternal {
    fn rec_poly(&self, e: &Expr, n: &Expr) -> Result<Poly>;
    fn rec_is_poly(&self, e: &Expr, n: &Expr) -> Result<bool>;
    fn rec_shift(&self, e: &Expr, n: &Expr, i: i64) -> Result<Expr>;
    fn rec_roots(&self, e: &Expr, n: &Expr) -> Result<Vec<Expr>>;
    fn rec_nonnegative(e: &Expr) -> Option<i64>;
    fn rec_simplify(&self, e: &Expr) -> Result<Expr>;
    fn rec_basis_independent(&self, basis: &[Expr], candidate: &Expr, n: &Expr) -> Result<bool>;
    fn rec_integer(e: &Expr) -> Option<i64>;
    fn rec_linear(&self, eqs: &[Expr], vars: &[Expr]) -> Result<Option<Vec<Expr>>>;
    fn rec_binomial(&self, n: usize, k: i64) -> Expr;
    fn rec_delta(&self, p: &Expr, n: &Expr, a: &Expr, k: usize) -> Result<Expr>;
    fn rec_poly_large(
        &self,
        polys: &[Expr],
        f: &Expr,
        n: &Expr,
        degree: i64,
        b: i64,
        shift: i64,
    ) -> Result<RecurrenceSolution>;
}

impl RecurrContextInternal for crate::Context {
    fn rec_poly(&self, e: &Expr, n: &Expr) -> Result<Poly> {
        self.poly_new(e, std::slice::from_ref(n), None)
    }
    fn rec_is_poly(&self, e: &Expr, n: &Expr) -> Result<bool> {
        match self.rec_poly(e, n) {
            Ok(_) => Ok(true),
            Err(Error::Polynomial(_)) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn rec_shift(&self, e: &Expr, n: &Expr, i: i64) -> Result<Expr> {
        self.subs(e, n, &self.add_(vec![n.clone(), self.int(i)]))
    }
    fn rec_roots(&self, e: &Expr, n: &Expr) -> Result<Vec<Expr>> {
        Ok(self
            .roots_merge(self.roots_poly(&self.rec_poly(e, n)?, RootsOpts::default(), false)?)
            .into_iter()
            .map(|(r, _)| r)
            .collect())
    }
    fn rec_nonnegative(e: &Expr) -> Option<i64> {
        match e.as_number() {
            Some(Number::Integer(i)) => i.to_i64().filter(|v| *v >= 0),
            _ => None,
        }
    }
    fn rec_simplify(&self, e: &Expr) -> Result<Expr> {
        self.simplify(e, Default::default())
    }
    fn rec_basis_independent(&self, basis: &[Expr], candidate: &Expr, n: &Expr) -> Result<bool> {
        let funcs: Vec<_> = basis.iter().chain(std::iter::once(candidate)).collect();
        let size = funcs.len();
        let mut a = vec![vec![self.zero(); size]; size];
        for (i, row) in a.iter_mut().enumerate() {
            for (j, f) in funcs.iter().enumerate() {
                row[j] = self.rec_shift(f, n, i as i64)?;
            }
        }
        for j in 0..size {
            let mut pivot = None;
            for (i, row) in a.iter_mut().enumerate().skip(j) {
                row[j] = self.rec_simplify(&row[j])?;
                if !row[j].is_zero() {
                    pivot = Some(i);
                    break;
                }
            }
            let Some(p) = pivot else { return Ok(false) };
            a.swap(j, p);
            let pivot_row = a[j].clone();
            for row in a.iter_mut().skip(j + 1) {
                let t = self.div_(&row[j], &pivot_row[j]);
                for (entry, pivot_entry) in row.iter_mut().zip(&pivot_row).skip(j + 1) {
                    *entry = self.rec_simplify(
                        &self.sub_(entry, &self.mul_(vec![t.clone(), pivot_entry.clone()])),
                    )?;
                }
                row[j] = self.zero();
            }
        }
        Ok(true)
    }
    fn rec_integer(e: &Expr) -> Option<i64> {
        match e.as_number() {
            Some(Number::Integer(v)) => v.to_i64(),
            _ => None,
        }
    }
    // Recurrence-local expression-field elimination also handles radical
    // constants in initial values (the generic linsolve rejects such domains).
    fn rec_linear(&self, eqs: &[Expr], vars: &[Expr]) -> Result<Option<Vec<Expr>>> {
        let dicts = self.linear_eq_to_dict(eqs, vars)?;
        let mut rows = vec![];
        for (c, d) in dicts {
            let mut row: Vec<_> = vars
                .iter()
                .map(|v| {
                    d.iter()
                        .find(|(s, _)| s == v)
                        .map(|(_, c)| c.clone())
                        .unwrap_or_else(|| self.zero())
                })
                .collect();
            row.push(self.neg_(&c));
            rows.push(row);
        }
        let mut pivots = vec![];
        let mut i = 0;
        for j in 0..vars.len() {
            let mut pivot = None;
            for (k, row) in rows.iter_mut().enumerate().skip(i) {
                row[j] = self.rec_simplify(&row[j])?;
                if !row[j].is_zero() {
                    pivot = Some(k);
                    break;
                }
            }
            let Some(k) = pivot else { continue };
            rows.swap(i, k);
            let p = rows[i][j].clone();
            for entry in rows[i].iter_mut().skip(j) {
                *entry = self.rec_simplify(&self.div_(entry, &p))?;
            }
            let pivot_row = rows[i].clone();
            for (k, row) in rows.iter_mut().enumerate() {
                if k == i {
                    continue;
                }
                let factor = row[j].clone();
                for (entry, pivot_entry) in row.iter_mut().zip(&pivot_row).skip(j) {
                    *entry = self.rec_simplify(
                        &self.sub_(entry, &self.mul_(vec![factor.clone(), pivot_entry.clone()])),
                    )?;
                }
            }
            pivots.push((i, j));
            i += 1;
        }
        for row in &rows {
            if row[..vars.len()].iter().all(Expr::is_zero)
                && !self.rec_simplify(&row[vars.len()])?.is_zero()
            {
                return Ok(None);
            }
        }
        let mut values = vars.to_vec();
        for (i, j) in pivots {
            let mut v = rows[i][vars.len()].clone();
            for k in 0..vars.len() {
                if k != j {
                    v = self.sub_(&v, &self.mul_(vec![rows[i][k].clone(), vars[k].clone()]));
                }
            }
            values[j] = v;
        }
        Ok(Some(values))
    }
    fn rec_binomial(&self, n: usize, k: i64) -> Expr {
        if k < 0 || k > n as i64 {
            return self.zero();
        }
        let mut v = self.one();
        for j in 1..=k {
            v = self.div_(
                &self.mul_(vec![v, self.int(n as i64 - j + 1)]),
                &self.int(j),
            );
        }
        v
    }
    fn rec_delta(&self, p: &Expr, n: &Expr, a: &Expr, k: usize) -> Result<Expr> {
        let mut terms = vec![];
        for j in 0..=k {
            let c = self.rec_binomial(k, j as i64);
            let c = if j % 2 == 0 { c } else { self.neg_(&c) };
            terms.push(self.mul_(vec![
                c,
                self.subs(p, n, &self.add_(vec![a.clone(), self.int((k - j) as i64)]))?,
            ]));
        }
        self.expand(&self.add_(terms))
    }
    // ABP's Newton-series reduction, retaining the reference's parameter
    // normalization.
    fn rec_poly_large(
        &self,
        polys: &[Expr],
        f: &Expr,
        n: &Expr,
        degree: i64,
        b: i64,
        shift: i64,
    ) -> Result<RecurrenceSolution> {
        let order = polys.len() - 1;
        let d = polys
            .iter()
            .map(|p| {
                self.rec_poly(p, n)
                    .map(|p| self.poly_degree(&p, 0).unwrap_or(-1))
            })
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .max()
            .unwrap_or(0) as usize;
        let u = (degree + order as i64 + b + 1) as usize;
        let mut a = 0;
        for root in self.rec_roots(&polys[order], n)? {
            if let Some(i) = Self::rec_nonnegative(&root) {
                a = a.max(i + 1)
            }
        }
        let a = self.int(a);
        let x = self.dummy(Some("x"), &[], None)?;
        let mut alpha = vec![];
        for i in -(order as i64)..=d as i64 {
            let mut terms = vec![];
            let mut newton = self.one();
            for k in 0..=d {
                if k > 0 {
                    newton = self.div_(
                        &self.mul_(vec![
                            newton,
                            self.add_(vec![x.clone(), self.int(i - k as i64 + 1)]),
                        ]),
                        &self.int(k as i64),
                    );
                }
                for (j, p) in polys.iter().enumerate() {
                    let bin = self.rec_binomial(k, i + j as i64);
                    if !bin.is_zero() {
                        terms.push(self.mul_(vec![
                            newton.clone(),
                            bin,
                            self.rec_delta(p, n, &a, k)?,
                        ]));
                    }
                }
            }
            alpha.push(self.expand(&self.add_(terms))?);
        }
        let mut v = vec![vec![self.zero(); order]; u];
        let mut g = vec![self.zero(); u];
        for (i, row) in v.iter_mut().enumerate().take(order) {
            row[i] = self.one();
        }
        for i in order..u {
            let mut row = vec![self.zero(); order];
            let mut rhs = self.zero();
            for k in 1..=(order as i64 + b).max(0) as usize {
                if i < k {
                    break;
                }
                let c = self.subs(&alpha[k], &x, &self.int((i - k) as i64))?;
                for j in 0..order {
                    row[j] = self.add_(vec![
                        row[j].clone(),
                        self.mul_(vec![c.clone(), v[i - k][j].clone()]),
                    ]);
                }
                rhs = self.add_(vec![rhs, self.mul_(vec![c, g[i - k].clone()])]);
            }
            let den = self.subs(&alpha[0], &x, &self.int(i as i64))?;
            for j in 0..order {
                v[i][j] = self.cancel(&self.neg_(&self.div_(&row[j], &den)), &[])?;
            }
            if !f.is_zero() {
                g[i] = self.cancel(
                    &self.div_(
                        &self.sub_(&self.rec_delta(f, n, &a, i - order)?, &rhs),
                        &den,
                    ),
                    &[],
                )?;
            }
        }
        let mut p = vec![self.one(); u];
        for i in 1..u {
            p[i] = self.expand(&self.div_(
                &self.mul_(vec![
                    p[i - 1].clone(),
                    self.sub_(n, &self.add_(vec![a.clone(), self.int(i as i64 - 1)])),
                ]),
                &self.int(i as i64),
            ))?;
        }
        let mut q = vec![];
        for j in v.first().map(|row| 0..row.len()).unwrap_or(0..0) {
            q.push(
                self.expand(
                    &self.add_(
                        (0..u)
                            .map(|i| self.mul_(vec![v[i][j].clone(), p[i].clone()]))
                            .collect(),
                    ),
                )?,
            );
        }
        let h = self.expand(
            &self.add_(
                (0..u)
                    .map(|i| self.mul_(vec![g[i].clone(), p[i].clone()]))
                    .collect(),
            ),
        )?;
        let cs: Vec<_> = (0..order)
            .map(|i| self.symbol(&format!("C{}", i as i64 + shift)))
            .collect();
        let mut eqs = vec![];
        for i in degree as usize + 1..u {
            let mut terms = vec![self.rec_delta(&h, n, &a, i)?];
            for (c, q) in cs.iter().zip(&q) {
                terms.push(self.mul_(vec![c.clone(), self.rec_delta(q, n, &a, i)?]));
            }
            eqs.push(self.add_(terms));
        }
        let values = if eqs.is_empty() {
            Some(cs.clone())
        } else {
            self.rec_linear(&eqs, &cs)?
        };
        let Some(values) = values else {
            return Ok(if f.is_zero() {
                Some((self.zero(), vec![]))
            } else {
                None
            });
        };
        // Where the equations put no condition on the constants, all are free
        // (SymPy's solver returns nothing then, and SymPy takes that for no
        // solution).
        let mut result = h;
        for (val, q) in values.iter().zip(&q) {
            result = self.add_(vec![
                result,
                self.expand(&self.mul_(vec![val.clone(), q.clone()]))?,
            ]);
        }
        let free: Vec<_> = cs
            .iter()
            .filter(|c| super::util::has(&result, c))
            .cloned()
            .collect();
        result = self.xreplace_one(
            &result,
            &free.iter().cloned().zip(cs.iter().cloned()).collect(),
        );
        Ok(Some((result, cs[..free.len()].to_vec())))
    }
}
