//! Dirac gamma matrices in abstract index notation
//! (`sympy/physics/hep/gamma_matrices.py`): simplification of gamma
//! matrix products (Kahane's algorithm, [`kahane`]) and their traces.
//! The gamma matrix head and the Lorentz index type are `sympy.tensor`
//! objects the caller passes in. Ported from SymPy 1.14 (BSD-3-Clause).
#[allow(unused_imports)]
use crate::prelude::*;
pub mod kahane;
pub mod physical_matrices;
pub mod trace;

use crate::matrix_data::Matrix;
use crate::{Context, Error, Expr, Node, Result};
use bela_core::matrix_node as immutable;
use bela_tensor::tens as tn;
use bela_tensor::tens::T;

/// A result that may be SymPy's mutable `eye(4)*x`.
#[derive(Clone, Debug)]
pub enum Gamma {
    Expr(Expr),
    Matrix(Matrix),
}

/// The gamma matrix head and the Lorentz index type.
#[derive(Clone, Copy)]
pub struct Dirac<'a> {
    pub gamma: &'a Expr,
    pub lorentz: &'a Expr,
}

/// `a * b` as Python computes it (tensors among them or not).
pub(super) fn times(ctx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    tn::expr::times(ctx, a, b)
}

/// `a + b` as Python computes it.
pub(super) fn plus(ctx: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if tn::is_tens_expr(a) || tn::is_tens_expr(b) {
        tn::expr::add(a, b)
    } else {
        ctx.add([a.clone(), b.clone()])
    }
}

/// Python's truth value of a SymPy object (only numbers can be false).
pub(super) fn truthy(e: &Expr) -> bool {
    !(e.as_number().is_some() && e.is_zero())
        && !matches!(e.node(), Node::Special(crate::expr::Special::False))
}

impl Gamma {
    /// `self * other`.
    pub(super) fn times(self, ctx: &Context, other: &Expr) -> Result<Gamma> {
        match self {
            Gamma::Expr(e) => Ok(Gamma::Expr(times(ctx, &e, other)?)),
            Gamma::Matrix(m) => matrix_times(ctx, &m, other),
        }
    }
}

/// `matrix * x`: a tensor takes the (immutable) matrix as a coefficient.
fn matrix_times(ctx: &Context, m: &Matrix, x: &Expr) -> Result<Gamma> {
    if tn::is_tens_expr(x) {
        let node = immutable::from_matrix(ctx, m);
        return Ok(Gamma::Expr(tn::expr::mul(&node, x)?));
    }
    Ok(Gamma::Matrix(ctx.matrix_scalar_mul(m, x, false)))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HepContext {
    /// `extract_type_tens(expression, component)`: the product of the
    /// tensors of `component` and the product of the rest.
    fn hep_extract_type_tens(&self, e: &Expr, component: &Expr) -> Result<(Expr, Expr)>;
    /// Extraction with a host-data component comparison (e.g. reflected
    /// equality on a caller-supplied component); tensor arithmetic stays here.
    fn hep_extract_type_tens_with<E: From<Error>>(
        &self,
        e: &Expr,
        matches: impl FnMut(&Expr) -> std::result::Result<bool, E>,
    ) -> std::result::Result<(Expr, Expr), E>;
    /// `simplify_gamma_expression(expression)`.
    fn hep_simplify_gamma_expression(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma>;
    /// `_simplify_single_line(expression)`.
    fn hep_simplify_single_line(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma>;
    /// `simplify_gpgp(ex, sort)`: contracted pairs `G(i)*p(-i)*G(j)*p(-j)`
    /// of equal momenta replaced by `p(mu)*p(-mu)`.
    fn hep_simplify_gpgp(&self, ex: &Expr, sort: bool, d: Dirac<'_>) -> Result<Expr>;
}

impl HepContext for crate::Context {
    fn hep_extract_type_tens(&self, e: &Expr, component: &Expr) -> Result<(Expr, Expr)> {
        self.hep_extract_type_tens_with(e, |head| Ok::<_, Error>(head == component))
    }
    fn hep_extract_type_tens_with<E: From<Error>>(
        &self,
        e: &Expr,
        mut matches: impl FnMut(&Expr) -> std::result::Result<bool, E>,
    ) -> std::result::Result<(Expr, Expr), E> {
        let factors = if tn::is_tensor(e) {
            vec![e.clone()]
        } else if tn::is(e, T::TensMul) {
            e.args().to_vec()
        } else {
            return Err(Error::InvalidArgument("wrong type".into()).into());
        };
        let (mut new, mut residual) = (self.one(), self.one());
        for f in &factors {
            if tn::is_tensor(f) && matches(tn::component(f))? {
                new = times(self, &new, f)?;
            } else {
                residual = times(self, &residual, f)?;
            }
        }
        Ok((new, residual))
    }
    fn hep_simplify_gamma_expression(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma> {
        let (extracted, residual) = self.hep_extract_type_tens(e, d.gamma)?;
        self.hep_simplify_single_line(&extracted, d)?
            .times(self, &residual)
    }
    fn hep_simplify_single_line(&self, e: &Expr, d: Dirac<'_>) -> Result<Gamma> {
        let (t1, t2) = self.hep_extract_type_tens(e, d.gamma)?;
        let t1 = if t1 != self.one() {
            self.hep_kahane_simplify(&t1, d)?
        } else {
            Gamma::Expr(t1)
        };
        t1.times(self, &t2)
    }
    fn hep_simplify_gpgp(&self, ex: &Expr, sort: bool, d: Dirac<'_>) -> Result<Expr> {
        let mut ex = if sort {
            tn::mul::sorted_components(ex)?
        } else {
            ex.clone()
        };
        loop {
            let t = self.hep_simplify_gpgp_once(&ex, d)?;
            if t == ex {
                return Ok(t);
            }
            ex = t;
        }
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait HepContextInternal {
    fn hep_simplify_gpgp_once(&self, ex: &Expr, d: Dirac<'_>) -> Result<Expr>;
}

impl HepContextInternal for crate::Context {
    fn hep_simplify_gpgp_once(&self, ex: &Expr, d: Dirac<'_>) -> Result<Expr> {
        let components = tn::expr::components(ex)?;
        let mut comp_map = vec![];
        for (i, c) in components.iter().enumerate() {
            comp_map.extend(std::iter::repeat_n(i, tn::head::head_rank(c)));
        }
        let dum: Vec<(usize, usize)> = tn::expr::dum(ex)?
            .into_iter()
            .map(|(p, q)| (comp_map[p], comp_map[q]))
            .collect();
        let mut a: Vec<(usize, usize)> = vec![];
        for (i, c) in components.iter().enumerate() {
            if c != d.gamma {
                continue;
            }
            for &(c1, c2) in &dum {
                let other = if c1 == i {
                    c2
                } else if c2 == i {
                    c1
                } else {
                    continue;
                };
                let comp = &components[other];
                if tn::head_comm(comp) == 0 && tn::head::head_rank(comp) == 1 {
                    a.push((i, other));
                }
            }
        }
        if a.is_empty() {
            return Ok(ex.clone());
        }
        let mut elim = std::collections::BTreeSet::new();
        let mut tv = vec![];
        let mut coeff = self.one();
        let mut ta: Option<Vec<Expr>> = None;
        let mut hit = true;
        while hit {
            hit = false;
            for i in 0..a.len() - 1 {
                let (ai, next) = (a[i], a[i + 1]);
                if elim.contains(&ai.0) || ai.0 + 1 != next.0 {
                    continue;
                }
                if components[ai.1] != components[next.1] {
                    continue;
                }
                elim.extend([ai.0, ai.1, next.0, next.1]);
                if ta.as_ref().is_none_or(|t| t.is_empty()) {
                    ta = Some(tn::mul::split(ex)?);
                }
                hit = true;
                if i == 0 {
                    coeff = tn::expr::coeff(ex)?;
                }
                let mu = tn::index::tensor_index(
                    self,
                    tn::index::IndexName::Name(self.symbol("mu")),
                    d.lorentz,
                    true,
                    None,
                )?;
                let p = &components[ai.1];
                let mut tx = times(
                    self,
                    &tn::head::call(p, vec![mu.clone()])?,
                    &tn::head::call(p, vec![tn::neg(&mu)])?,
                )?;
                if a.len() == 2 {
                    tx = times(self, &tx, &self.int(4))?;
                }
                tv.push(tx);
                break;
            }
        }
        if tv.is_empty() {
            return Ok(ex.clone());
        }
        let mut kept: Vec<Expr> = ta
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .filter(|(j, _)| !elim.contains(j))
            .map(|(_, x)| x)
            .collect();
        kept.extend(tv);
        times(self, &tn::canon::tensor_mul(self, &kept)?, &coeff)
    }
}
