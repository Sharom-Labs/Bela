//! Native Meijer-G integration, ported from SymPy 1.14 integrals/meijerint.py.
//!
//! Copyright (c) SymPy Development Team. BSD-3-Clause (see LICENSES/SymPy.txt).
//! Formula references: Luke (1969), vol. 1, §§5.2, 5.6; Prudnikov,
//! Brychkov and Marichev (1990), vol. 3, §§2.24, 8.4.
#[allow(unused_imports)]
use crate::prelude::*;
mod bessel_expand;
pub mod branch_check;
pub(crate) use branch_check::{conditional_count, declined_count, wrong_kept_count};
mod conditions;
pub mod definite;
pub mod expand;
pub mod indefinite;
pub mod inversion;
pub mod lookup;
pub mod mellin;
pub(crate) fn clear_memo() {
    lookup::clear_memo();
    conditions::clear_memo();
}
pub(crate) use mellin::{dummy, dummy_};
pub(crate) mod probe_float;
pub mod proof;
pub mod repair;
pub mod repair_binomial;
pub mod rewrite;
pub use rewrite::COEFF_EXP_ERROR;
pub(crate) use rewrite::get_coeff_exp;
pub mod table;
#[cfg(test)]
mod tests;

use crate::Result;
use crate::build::hyper_node::meijerg_parts;
use crate::expr::{Context, Expr, Func, Node, Special};

/// Parameter groups in Mellin-Barnes contour order (not flattened ap/bq).
#[derive(Clone, Debug)]
pub struct G {
    pub an: Vec<Expr>,
    pub ap: Vec<Expr>,
    pub bm: Vec<Expr>,
    pub bq: Vec<Expr>,
    pub argument: Expr,
}
impl G {
    pub fn from_expr(e: &Expr) -> Option<Self> {
        let Node::Func(Func::Meijerg, a) = e.node() else {
            return None;
        };
        let [an, ap, bm, bq] = meijerg_parts(a);
        Some(Self {
            an: an.to_vec(),
            ap: ap.to_vec(),
            bm: bm.to_vec(),
            bq: bq.to_vec(),
            argument: a[2].clone(),
        })
    }
    pub fn expr(&self, c: &Context) -> Result<Expr> {
        c.meijerg_new(&self.an, &self.ap, &self.bm, &self.bq, &self.argument, true)
    }
    fn map(&self, f: impl Fn(&Expr) -> Expr, argument: Expr) -> Self {
        Self {
            an: self.an.iter().map(&f).collect(),
            ap: self.ap.iter().map(&f).collect(),
            bm: self.bm.iter().map(&f).collect(),
            bq: self.bq.iter().map(&f).collect(),
            argument,
        }
    }
    fn flip(&self, c: &Context) -> Self {
        let tr = |v: &[Expr]| v.iter().map(|a| c.sub_(&c.one(), a)).collect();
        Self {
            an: tr(&self.bm),
            ap: tr(&self.bq),
            bm: tr(&self.an),
            bq: tr(&self.ap),
            argument: c.div_(&c.one(), &self.argument),
        }
    }
    pub(crate) fn delta2(&self) -> i64 {
        (self.an.len() + self.bm.len()) as i64 * 2
            - (self.an.len() + self.ap.len() + self.bm.len() + self.bq.len()) as i64
    }
    pub(crate) fn nu(&self, c: &Context) -> Expr {
        c.sub_(
            &c.add_(self.bm.iter().chain(&self.bq).cloned().collect()),
            &c.add_(self.an.iter().chain(&self.ap).cloned().collect()),
        )
    }
}
/// A term C*x**s*G(a*x**b).
#[derive(Clone, Debug)]
pub struct Term {
    pub coefficient: Expr,
    pub exponent: Expr,
    pub g: G,
    /// Literal Python integers used by the direct/recursive helper paths.
    pub coefficient_is_literal: bool,
    pub exponent_is_literal: bool,
}
#[derive(Clone, Debug)]
pub struct Rewrite {
    pub terms: Vec<Term>,
    pub condition: Expr,
    /// Python bool literals and symbolic Boolean predicates are distinct in
    /// the upstream low-level helper contract, even when both are true.
    pub condition_is_literal: bool,
}
#[derive(Clone, Debug)]
pub struct Rewrite1 {
    pub coefficient: Expr,
    pub power: Expr,
    pub rewrite: Rewrite,
}
/// Key, symbolic formula, coefficient/G terms, predicate and literal flag.
pub type LookupEntry = (Vec<String>, Expr, Vec<(Expr, Expr)>, Expr, bool);

fn truth(c: &Context) -> Expr {
    c.special(Special::True)
}
fn is_false(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::False))
}

/// A refusal is not necessarily a mathematical divergence. Keep that
/// distinction available to the integration dispatch and native callers.
#[derive(Clone, Debug)]
pub enum DefiniteOutcome {
    Value(Expr, Expr),
    Divergent,
    Failed,
    Unported,
}

/// Whether every piece of `res` differentiates back to `f` at every probe
/// point inside its own region (branch_check.rs): the standard a repaired
/// antiderivative must meet.
pub(crate) fn antiderivative_valid_everywhere(c: &Context, f: &Expr, x: &Expr, res: &Expr) -> bool {
    c.meijer_valid_everywhere(f, x, res)
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait MeijerContext {
    fn meijer_definite_outcome(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<DefiniteOutcome>;
}

impl MeijerContext for crate::Context {
    fn meijer_definite_outcome(
        &self,
        f: &Expr,
        x: &Expr,
        a: &Expr,
        b: &Expr,
    ) -> Result<DefiniteOutcome> {
        if let Some((r, q)) = self.meijerint_definite(f, x, a, b)? {
            return Ok(DefiniteOutcome::Value(r, q));
        }
        if super::has_node(f, |e| {
            matches!(
                e.node(),
                Node::Func(Func::DiracDelta | Func::SingularityFunction, _)
            )
        }) {
            return Ok(DefiniteOutcome::Failed);
        }
        // The elementary exponential Mellin family has a complete strip
        // test. A false strip here is a proven divergence, not a missing
        // rewrite or a license to return its meromorphic gamma continuation.
        if a.is_zero() && *b == self.special(Special::Infinity) {
            if let Some(r) = self.meijer_rewrite1(f, x)? {
                if r.rewrite.terms.len() == 1 {
                    let g = &r.rewrite.terms[0].g;
                    if g.an.is_empty()
                        && g.ap.is_empty()
                        && g.bq.is_empty()
                        && g.bm == [self.zero()]
                    {
                        if let Some((scale, power)) = rewrite::monomial(self, &g.argument, x) {
                            use crate::assume::facts;
                            if facts(&power).real() == Some(true)
                                && facts(&power).nonzero() == Some(true)
                                // (`exp_polar(-I*pi).is_nonzero` is None.)
                                && facts(&scale).zero() == Some(false)
                            {
                                return Ok(DefiniteOutcome::Divergent);
                            }
                        }
                    }
                }
            }
        }
        Ok(DefiniteOutcome::Unported)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerContextInternal {
    fn mj_rat(&self, p: i64, q: i64) -> Expr;
}

impl MeijerContextInternal for crate::Context {
    fn mj_rat(&self, p: i64, q: i64) -> Expr {
        self.rat(p.into(), q.into())
    }
}
