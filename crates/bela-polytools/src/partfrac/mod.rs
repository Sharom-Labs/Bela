//! `sympy.polys.partfrac`: partial fraction decomposition.
//!
//! - this module: `apart` and the `Poly` steps it shares with `apart_list`;
//! - [`undetermined`]: `apart_undetermined_coeffs`, by solving for the
//!   numerators' coefficients;
//! - [`full`]: Bronstein's full decomposition (`apart_list`,
//!   `apart_list_full_decomposition`, `assemble_partfrac_list`).
//!
//! Ported from SymPy 1.14 (`sympy/polys/partfrac.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod full;
pub mod undetermined;

use crate::Result;
use crate::assume::commutes;
use crate::error::Error;
use crate::expr::{Compound, Expr, Node, Special};
use crate::hash::ExprMap;
use crate::options::PolyOpts;
use crate::poly::{Poly, dom_coef_to_expr, is_polynomial_error, poly_err};
use crate::rootsum::is_rootsum;
use bela_polys::euclidtools as eu;

/// Whether an `apart` error is SymPy's `NotImplementedError`, which the
/// noncommutative branches catch.
fn is_not_implemented(e: &Error) -> bool {
    matches!(e, Error::NotImplemented(_) | Error::Unsupported(_))
}

/// The options SymPy's `apart` and `apart_list` take by default:
/// `set_defaults(options, extension=True)`.
pub fn apart_default_opts() -> PolyOpts {
    PolyOpts {
        extension: true,
        ..PolyOpts::default()
    }
}

#[cfg(test)]
mod fuzz_unit_denominator_tests;

#[cfg(test)]
mod fuzz_nonunit_denominator_tests;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait PartfracContext {
    /// `apart(f, x, full)` with the default options (`extension=True`).
    fn apart(&self, f: &Expr, x: Option<&Expr>, full: bool) -> Result<Expr>;
    /// `apart(f, x, full, **options)`, `opts` with SymPy's defaults set.
    fn apart_opts(&self, f: &Expr, x: Option<&Expr>, full: bool, opts: &PolyOpts) -> Result<Expr>;
    /// `f.cancel(g)` for polys: `(cp/cq, p, q)`.
    fn poly_cancel_pair(&self, f: &Poly, g: &Poly) -> Result<(Expr, Poly, Poly)>;
    /// `f.cancel(g, include=True)` for polys: `(p, q)` with `f/g = p/q`.
    fn poly_cancel_include(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
    /// `f.rat_clear_denoms(g)`.
    fn rat_clear_denoms(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)>;
}

impl PartfracContext for crate::Context {
    fn apart(&self, f: &Expr, x: Option<&Expr>, full: bool) -> Result<Expr> {
        self.apart_opts(f, x, full, &apart_default_opts())
    }
    fn apart_opts(&self, f: &Expr, x: Option<&Expr>, full: bool, opts: &PolyOpts) -> Result<Expr> {
        self.check_owned(f)?;
        // xthreaded handles MatrixBase before inspecting its Basic args.
        // Recursive NC traversal must also stop here, not enter the tuple
        // holding an explicit matrix's entries.
        if let Some(result) = crate::ext::operations::elementwise(self, f, &mut |entry| {
            self.apart_unthreaded_opts(entry, x, full, opts)
        }) {
            return result;
        }
        if let Node::Compound(k, args) = f.node() {
            if *k == Compound::ExprCondPair {
                // xthreaded iterates the pair, calling the undecorated
                // function on each item. Constructing the pair from one
                // list then raises TypeError, which the decorator catches.
                for item in args {
                    match self.apart_unthreaded_opts(item, x, full, opts) {
                        Ok(_) => {}
                        Err(Error::Type(_) | Error::RelationalTruth(_)) => return Ok(f.clone()),
                        Err(err) => return Err(err),
                    }
                }
                return Ok(f.clone());
            }
            if k.is_relational() {
                let sides = args
                    .iter()
                    .map(|a| self.apart_unthreaded_opts(a, x, full, opts))
                    .collect::<Result<Vec<_>>>()?;
                return self.rebuild(f.node(), sides);
            }
        }
        self.apart_unthreaded_opts(f, x, full, opts)
    }
    fn poly_cancel_pair(&self, f: &Poly, g: &Poly) -> Result<(Expr, Poly, Poly)> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = f.gens.len() - 1;
        let (cp, cq, p, q) = eu::dmp_cancel_parts(&f.rep, &g.rep, u, &f.dom).map_err(poly_err)?;
        let dom = if f.dom.has_assoc_ring() {
            f.dom.get_ring()
        } else {
            f.dom.clone()
        };
        let c = self.py_div(
            &dom_coef_to_expr(self, &cp, &dom),
            &dom_coef_to_expr(self, &cq, &dom),
        )?;
        Ok((c, self.poly_per(&f, p), self.poly_per(&f, q)))
    }
    fn poly_cancel_include(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (f, g) = self.poly_unify(f, g)?;
        let u = f.gens.len() - 1;
        let (p, q) = eu::dmp_cancel(&f.rep, &g.rep, u, &f.dom).map_err(poly_err)?;
        Ok((self.poly_per(&f, p), self.poly_per(&f, q)))
    }
    fn rat_clear_denoms(&self, f: &Poly, g: &Poly) -> Result<(Poly, Poly)> {
        let (f, g) = self.poly_unify(f, g)?;
        if !(f.dom.is_field() && f.dom.has_assoc_ring()) {
            return Ok((f, g));
        }
        let (a, f) = self.poly_clear_denoms(&f, true)?;
        let (b, g) = self.poly_clear_denoms(&g, true)?;
        let f = self.poly_ground_op(&f, "mul", &b)?;
        let g = self.poly_ground_op(&g, "mul", &a)?;
        Ok((f, g))
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait PartfracContextInternal {
    /// The undecorated apart function, also used by xthreaded on items.
    fn apart_unthreaded_opts(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        full: bool,
        opts: &PolyOpts,
    ) -> Result<Expr>;
    /// `term.has(RootSum)`.
    fn has_rootsum(&self, e: &Expr) -> bool;
    /// The `PolynomialError` branch of `apart` for a noncommutative `f`.
    fn apart_nc(&self, f: &Expr, x: Option<&Expr>, full: bool, opts: &PolyOpts) -> Result<Expr>;
    /// The `preorder_traversal` of `apart_nc`: each subexpression that
    /// `apart` handles is replaced and not entered.
    fn apart_nc_visit(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        full: bool,
        opts: &PolyOpts,
        reps: &mut ExprMap<Expr>,
    ) -> Result<()>;
}

impl PartfracContextInternal for crate::Context {
    fn apart_unthreaded_opts(
        &self,
        f: &Expr,
        x: Option<&Expr>,
        full: bool,
        opts: &PolyOpts,
    ) -> Result<Expr> {
        use crate::coefficient_domain::{
            needs_coefficient_validation, validate_coefficient_algorithm,
        };
        if needs_coefficient_validation(f) {
            validate_coefficient_algorithm(|| self.apart_unthreaded_opts(f, x, full, opts))?;
        }
        if f.args().is_empty() {
            return Ok(f.clone());
        }
        if let Node::Compound(k, _) = f.node()
            && crate::poly::not_an_expr(f)
        {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'as_numer_denom'",
                k.name(),
            )));
        }
        let (p, q) = self.as_numer_denom(f);
        if opts.domain.is_none()
            && q.is_one()
            && let Node::Mul(factors) = f.node()
        {
            let is_inf = |e: &Expr| {
                matches!(
                    e.node(),
                    Node::Special(Special::Infinity | Special::NegativeInfinity)
                )
            };
            let has_add = factors.iter().any(|a| matches!(a.node(), Node::Add(_)));
            let infinity_factor = factors.iter().any(is_inf);
            let infinity_sum = factors
                .iter()
                .any(|a| matches!(a.node(), Node::Add(terms) if terms.iter().any(is_inf)));
            let sums = factors
                .iter()
                .filter(|a| matches!(a.node(), Node::Add(_)))
                .count();
            if has_add && (infinity_factor || infinity_sum && sums >= 2) {
                // Nothing to decompose. Distributing signed infinity over
                // finite sums can introduce indeterminate opposite infinities.
                return Ok(f.clone());
            }
        }
        let opts = PolyOpts {
            gens: x.into_iter().cloned().collect(),
            ..opts.clone()
        };
        let polys = match self.parallel_poly_from_expr_opts(&[p, q], &opts) {
            Ok(Ok(ps)) => Ok(ps),
            Ok(Err(failed)) => Err(Error::Polynomial(format!(
                "PolificationFailed: can't construct a polynomial from {}",
                crate::display::to_str(&failed.expr)
            ))),
            Err(Error::Polynomial(m)) if is_polynomial_error(&m) => Err(Error::Polynomial(m)),
            Err(e) => return Err(e),
        };
        let ps = match polys {
            Ok(ps) => ps,
            Err(e) if commutes(f) => return Err(e),
            Err(_) => return self.apart_nc(f, x, full, &opts),
        };
        // Domain inference may correctly store nonfinite numeric complex
        // parts in EX. Partial-fraction field arithmetic still requires the
        // original finite numerical coefficient conversion to succeed.
        for p in &ps {
            self.require_finite_complex_ground(p)?;
        }
        // Apart constructs a rational identity, not an antiderivative.
        // Validation above must succeed first; then use the same explicit
        // coefficient representation for cancellation and division. Doing
        // those operations in EX instead can attempt oo/oo normalization.
        // Convert coefficients to actual expressions at the ordinary output
        // boundary, preserving 1.14's content and denominator normalization.
        let ps = if opts.domain.is_none() {
            self.formal_rational_coefficients(&ps, opts.field)?
                .unwrap_or(ps)
        } else {
            ps
        };
        let (pp, qq) = (ps[0].clone(), ps[1].clone());
        if pp.gens.len() > 1 {
            let fc = self.cancel(f, &[])?;
            if fc != *f {
                return self.apart_opts(&fc, x, full, &opts);
            }
            return Err(Error::NotImplemented(
                "multivariate partial fraction decomposition".into(),
            ));
        }
        // Preserve the unit-denominator shortcut for inexact and explicitly
        // nonfinite coefficients: unnecessary field arithmetic can normalize
        // oo/oo or materialize a huge Float's exact rational. Historical
        // validation above must still exercise cancellation, and EX storage
        // alone never certifies field arithmetic. Ordinary finite exact
        // polynomials, however, still need cancellation's canonical-unit
        // normalization: emitting pp directly loses its coefficient sign
        // (x*(-y-5) rather than -x*(y+5)).
        if !crate::coefficient_domain::coefficient_validation_active()
            && !pp.dom.is_ex()
            && (!pp.dom.is_exact() || needs_coefficient_validation(f))
            && self.poly_as_expr(&qq).is_one()
        {
            return Ok(self.poly_as_expr(&pp));
        }
        let (common, pp, qq) = match self.poly_cancel_pair(&pp, &qq) {
            Err(Error::Polynomial(message))
                if message.starts_with("PolynomialDivisionFailed:")
                    && pp.dom.is_ex()
                    && self.poly_as_expr(&qq).is_one() =>
            {
                // These are the actual univariate division operands, not
                // expression-pattern diagnostics. Keep the reference's
                // explanation of an undecidable zero in EX.
                let coefficients = self.poly_all_coeffs(&pp)?;
                let coefficients = coefficients
                    .iter()
                    .map(|coefficient| format!("EX({})", crate::display::to_str(coefficient)))
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(Error::Polynomial(format!(
                    "PolynomialDivisionFailed: couldn't reduce degree in a polynomial division algorithm when dividing [{coefficients}] by [EX(1)]. This can happen when it's not possible to detect zero in the coefficient domain. The domain of computation is EX. You may want to use a different simplification algorithm. Note that in general it's not possible to guarantee to detect zero in this domain."
                )));
            }
            result => result?,
        };
        let (poly, pp) = self.poly_div(&pp, &qq)?;
        let (pp, qq) = self.rat_clear_denoms(&pp, &qq)?;
        let partial = if self.poly_degree(&qq, 0).unwrap_or(-1) <= 1 {
            self.py_div(&self.poly_as_expr(&pp), &self.poly_as_expr(&qq))?
        } else if !full {
            self.apart_undetermined_coeffs(&pp, &qq)?
        } else {
            self.apart_full_decomposition(&pp, &qq)?
        };
        let mut terms = self.zero();
        for term in self.make_add_args(&partial) {
            let t = if self.has_rootsum(&term) {
                term
            } else {
                self.factor(&term, &[])?
            };
            terms = self.py_add(&terms, &t)?;
        }
        self.py_mul(&common, &self.py_add(&self.poly_as_expr(&poly), &terms)?)
    }
    fn has_rootsum(&self, e: &Expr) -> bool {
        is_rootsum(e) || e.args().iter().any(|a| self.has_rootsum(a))
    }
    fn apart_nc(&self, f: &Expr, x: Option<&Expr>, full: bool, opts: &PolyOpts) -> Result<Expr> {
        match f.node() {
            Node::Mul(_) => {
                // args_cnc(split_1=False)
                let args = crate::order::sympy_args(f);
                let i = args.iter().position(|a| !commutes(a)).unwrap_or(args.len());
                let nc = self.mul_(args[i..].to_vec());
                if i == 0 {
                    return Ok(nc);
                }
                let c = self.apart_opts(&self.raw_mul(args[..i].to_vec()), x, full, opts)?;
                self.py_mul(&c, &nc)
            }
            Node::Add(_) => {
                let (mut c, mut nc) = (vec![], vec![]);
                for i in crate::order::sympy_args(f) {
                    if commutes(&i) {
                        c.push(i);
                    } else {
                        match self.apart_opts(&i, x, full, opts) {
                            Ok(r) => nc.push(r),
                            Err(e) if is_not_implemented(&e) => nc.push(i),
                            Err(e) => return Err(e),
                        }
                    }
                }
                let c = self.apart_opts(&self.add_(c), x, full, opts)?;
                self.py_add(&c, &self.add_(nc))
            }
            _ => {
                let mut reps = ExprMap::default();
                for a in f.args() {
                    self.apart_nc_visit(a, x, full, opts, &mut reps)?;
                }
                Ok(self.xreplace_one(f, &reps))
            }
        }
    }
    fn apart_nc_visit(
        &self,
        e: &Expr,
        x: Option<&Expr>,
        full: bool,
        opts: &PolyOpts,
        reps: &mut ExprMap<Expr>,
    ) -> Result<()> {
        match self.apart_opts(e, x, full, opts) {
            Ok(r) => {
                reps.insert(e.clone(), r);
                return Ok(());
            }
            Err(err) if is_not_implemented(&err) => {}
            Err(err) => return Err(err),
        }
        for a in e.args() {
            self.apart_nc_visit(a, x, full, opts, reps)?;
        }
        Ok(())
    }
}
