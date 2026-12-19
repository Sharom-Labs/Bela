//! The Laplace transform (`sympy/integrals/laplace.py`): the front end
//! `_laplace_transform`, which splits sums, rewrites `SingularityFunction`
//! and `Piecewise` terms with `Heaviside`, and tries the simple rules (a
//! table of Bateman's transforms), the program rules (time shift and
//! scaling, frequency shift, trigonometric factors, derivatives,
//! multiplication by polynomials), expansion, and finally integration.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_polytools::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;
#[allow(unused_imports)]
use bela_solvers::prelude::*;

mod helpers;
pub mod integration;
pub mod inverse;
pub mod prog;
pub mod rules;
pub mod trig;

pub use helpers::{laplace_correspondence, laplace_initial_conds};

use crate::Result;
use crate::build::matching::has_subexpr;
use crate::expr::{Expr, Func, Node, Special};
use crate::rewrite::Target;
use bela_solvers::ode_helpers as u;

/// `(F, plane, cond)`.
pub(crate) type Lt = (Expr, Expr, Expr);

pub(crate) fn is_relational(e: &Expr) -> bool {
    matches!(e.node(), Node::Compound(k, _) if k.is_relational())
}

/// `(rel.lts, rel.gts)` of an inequality.
pub(crate) fn lts_gts(e: &Expr) -> (Expr, Expr) {
    use crate::expr::Compound;
    let a = e.args();
    match e.node() {
        Node::Compound(Compound::StrictGreaterThan | Compound::GreaterThan, _) => {
            (a[1].clone(), a[0].clone())
        }
        _ => (a[0].clone(), a[1].clone()),
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait TransformsLaplaceContext {
    /// `_laplace_transform(fn, t_, s_, simplify=simplify)`.
    fn laplace_transform_(&self, f: &Expr, t: &Expr, s: &Expr, simplify: bool) -> Result<Lt>;
    /// `LaplaceTransform(f, t, s).doit(noconds=False, simplify=simplify)`.
    fn laplace_transform(&self, f: &Expr, t: &Expr, s: &Expr, simplify: bool) -> Result<Lt>;
    /// `expand_dirac_delta(expr)`: `expr` as a linear combination of its
    /// `DiracDelta`s, the constant term and the coefficients.
    fn expand_dirac_delta(&self, e: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)>;
    /// `_laplace_deep_collect(f, t)`.
    fn laplace_deep_collect(&self, f: &Expr, t: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceContext for crate::Context {
    fn laplace_transform_(&self, f: &Expr, t: &Expr, s: &Expr, simplify: bool) -> Result<Lt> {
        let mut terms: Vec<(Expr, Expr)> = vec![];
        let heaviside_t = self.heaviside1(t)?;
        let delta_t = self.func(Func::DiracDelta, std::slice::from_ref(t))?;
        for ff in u::add_args(self, f) {
            let (k, ft) = self.as_independent(&ff, std::slice::from_ref(t), Some(false));
            if u::has_func(&ft, Func::SingularityFunction) {
                let h = self.rewrite(&ft, Target::Heaviside)?;
                for term in u::add_args(self, &h) {
                    let (k1, f1) = self.as_independent(&term, std::slice::from_ref(t), Some(false));
                    terms.push((self.mul_(vec![k.clone(), k1]), f1));
                }
            } else if u::is_func(&ft, Func::Piecewise) && !has_subexpr(&ft, &delta_t) {
                let h = self.laplace_piecewise_to_heaviside(&ft, t)?;
                for term in u::add_args(self, &h) {
                    let (k1, f1) = self.as_independent(&term, std::slice::from_ref(t), Some(false));
                    terms.push((self.mul_(vec![k.clone(), k1]), f1));
                }
            } else {
                terms.push((k, ft));
            }
        }

        let mut terms_s = vec![];
        let mut planes = vec![];
        let mut conditions = vec![];
        for (k, ft) in terms {
            let r = if u::has_func(&ft, Func::SingularityFunction) {
                self.laplace_unevaluated_lt(&ft, t, s)?
            } else {
                let mut ft = ft;
                if has_subexpr(&ft, &heaviside_t) && !has_subexpr(&ft, &delta_t) {
                    ft = self.subs(&ft, &heaviside_t, &self.one())?;
                }
                if let Some(r) = self.laplace_apply_simple_rules(&ft, t, s)? {
                    r
                } else if let Some(r) = self.laplace_apply_prog_rules(&ft, t, s)? {
                    r
                } else if let Some(r) = self.laplace_expand(&ft, t, s)? {
                    r
                } else if u::applied_undefs(&ft).iter().any(|x| u::has(x, t)) {
                    self.laplace_unevaluated_lt(&ft, t, s)?
                } else if let Some(r) = self.laplace_transform_integration(&ft, t, s, simplify)? {
                    r
                } else {
                    self.laplace_unevaluated_lt(&ft, t, s)?
                }
            };
            terms_s.push(self.mul_(vec![k, r.0]));
            planes.push(r.1);
            conditions.push(r.2);
        }
        let mut result = self.add_(terms_s);
        if simplify {
            result = self.simplify(
                &result,
                crate::build::simplify_settings::SimplifyOpts {
                    doit: false,
                    ..Default::default()
                },
            )?;
        }
        let plane = self.func(Func::Max, &planes)?;
        let condition = self.and_or(true, conditions)?;
        Ok((result, plane, condition))
    }
    fn laplace_transform(&self, f: &Expr, t: &Expr, s: &Expr, simplify: bool) -> Result<Lt> {
        self.check_all([f, t, s])?;
        self.laplace_transform_(f, t, s, simplify)
    }
    fn expand_dirac_delta(&self, e: &Expr) -> Result<(Expr, Vec<(Expr, Expr)>)> {
        self.check(e)?;
        let deltas = u::atoms_where(e, |n| u::is_func(n, Func::DiracDelta));
        let set = deltas.iter().cloned().collect();
        self.lin_eq_to_dict1(e, &deltas, &set)
    }
    fn laplace_deep_collect(&self, f: &Expr, t: &Expr) -> Result<Expr> {
        if !crate::build::matching::is_expr(f) {
            return Ok(f.clone());
        }
        if let Some(p) = crate::risch::poly::as_poly(self, f, std::slice::from_ref(t))? {
            return Ok(self.poly_as_expr(&p));
        }
        let args = u::args(f);
        if args.is_empty() {
            return Ok(f.clone());
        }
        let new = args
            .iter()
            .map(|a| self.laplace_deep_collect(a, t))
            .collect::<Result<Vec<_>>>()?;
        self.rebuild(f.node(), new)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait TransformsLaplaceContextInternal {
    /// `Heaviside(x)` (with the default `H0 = 1/2`).
    fn heaviside1(&self, x: &Expr) -> Result<Expr>;
    /// `LaplaceTransform(f, t, s)` (unevaluated).
    fn laplace_unevaluated(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Expr>;
    /// `(LaplaceTransform(f, t, s), -oo, True)`.
    fn laplace_unevaluated_lt(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Lt>;
    /// `_piecewise_to_heaviside(f, t)`.
    fn laplace_piecewise_to_heaviside(&self, f: &Expr, t: &Expr) -> Result<Expr>;
}

impl TransformsLaplaceContextInternal for crate::Context {
    fn heaviside1(&self, x: &Expr) -> Result<Expr> {
        self.func(Func::Heaviside, &[x.clone(), u::rat(self, 1, 2)])
    }
    fn laplace_unevaluated(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Expr> {
        self.func_unevaluated(Func::LaplaceTransform, &[f.clone(), t.clone(), s.clone()])
    }
    fn laplace_unevaluated_lt(&self, f: &Expr, t: &Expr, s: &Expr) -> Result<Lt> {
        Ok((
            self.laplace_unevaluated(f, t, s)?,
            self.special(Special::NegativeInfinity),
            self.special(Special::True),
        ))
    }
    fn laplace_piecewise_to_heaviside(&self, f: &Expr, t: &Expr) -> Result<Expr> {
        use crate::assume::Fact;
        use crate::expr::Compound;
        if crate::assume::ask(t, Fact::Real) != Some(true) {
            let r = self.dummy(Some("r"), &[(Fact::Real, true)], None)?;
            let g = u::xreplace(f, &[(t.clone(), r.clone())])?;
            let h = self.laplace_piecewise_to_heaviside(&g, &r)?;
            return u::xreplace(&h, &[(r, t.clone())]);
        }
        let x = self.piecewise_exclusive(f, false, true)?;
        let heaviside = |e: Expr| self.heaviside1(&e);
        let mut r = vec![];
        let Node::Func(Func::Piecewise, pairs) = x.node() else {
            return Ok(f.clone());
        };
        for pair in pairs.iter() {
            let (fun, cond) = (&pair.args()[0], &pair.args()[1]);
            let is_rel = matches!(cond.node(), Node::Compound(k, _) if k.is_relational());
            if is_rel && cond.args().iter().any(|a| a == t) {
                if u::is_kind(cond, Compound::Equality) || u::is_kind(cond, Compound::Unequality) {
                    return Ok(f.clone());
                }
                let (lts, gts) = lts_gts(cond);
                r.push(self.mul_(vec![heaviside(self.sub_(&gts, &lts))?, fun.clone()]));
            } else if u::is_kind(cond, Compound::Or) && cond.args().len() == 2 {
                for c2 in u::args(cond) {
                    if is_relational(&c2) && c2.args()[0] == *t {
                        let (lts, gts) = lts_gts(&c2);
                        r.push(self.mul_(vec![heaviside(self.sub_(&gts, &lts))?, fun.clone()]));
                    } else {
                        return Ok(f.clone());
                    }
                }
            } else if u::is_kind(cond, Compound::And) && cond.args().len() == 2 {
                let ca = u::args(cond);
                let (mut c0, mut c1) = (ca[0].clone(), ca[1].clone());
                if is_relational(&c0)
                    && is_relational(&c1)
                    && c0.args()[0] == *t
                    && c1.args()[0] == *t
                {
                    if matches!(
                        c0.node(),
                        Node::Compound(Compound::StrictGreaterThan | Compound::GreaterThan, _)
                    ) {
                        std::mem::swap(&mut c0, &mut c1);
                    }
                    let (l1, g1) = lts_gts(&c1);
                    let (l0, g0) = lts_gts(&c0);
                    r.push(self.mul_(vec![
                        self.sub_(
                            &heaviside(self.sub_(&g1, &l1))?,
                            &heaviside(self.sub_(&l0, &g0))?,
                        ),
                        fun.clone(),
                    ]));
                } else {
                    return Ok(f.clone());
                }
            } else {
                return Ok(f.clone());
            }
        }
        Ok(self.add_(r))
    }
}
