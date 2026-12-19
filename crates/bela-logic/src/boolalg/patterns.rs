//! The relational patterns of `BooleanFunction._eval_simplify`
//! (`_simplify_patterns_and`, `_and3`, `_or`, `_xor`) and
//! `_apply_patternbased_simplification`.
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{is_kind, is_relational};
use crate::Result;
use crate::expr::{Compound, Expr, Node};
use crate::order::{ordered, sympy_args};
use crate::traverse::post_order;

/// Which pattern table.
#[derive(Clone, Copy)]
pub(super) enum PatternSet {
    And,
    And3,
    Or,
    Xor,
}

/// `combinations(range(n), 2)`.
fn combinations2(n: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    for i in 0..n {
        for j in i + 1..n {
            out.push(vec![i, j]);
        }
    }
    out
}

/// `permutations(range(n), 3)`.
fn permutations3(n: usize) -> Vec<Vec<usize>> {
    let mut out = vec![];
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                if i != j && j != k && i != k {
                    out.push(vec![i, j, k]);
                }
            }
        }
    }
    out
}

/// `itertools.product(*lists)`.
fn product(lists: &[Vec<Expr>]) -> Vec<Vec<Expr>> {
    let mut out: Vec<Vec<Expr>> = vec![vec![]];
    for l in lists {
        let mut next = vec![];
        for prefix in &out {
            for x in l {
                let mut p = prefix.clone();
                p.push(x.clone());
                next.push(p);
            }
        }
        out = next;
    }
    out
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgPatternsContext {
    /// `_simplify_patterns_<name>()` for `name` in `and`, `and3`, `or` and
    /// `xor`: `(Tuple(pattern...), simplified)` pairs over the wilds `a`,
    /// `b`, `c`.
    fn simplify_patterns(&self, name: &str) -> Result<Option<Vec<(Expr, Expr)>>>;
}

impl BoolalgPatternsContext for crate::Context {
    fn simplify_patterns(&self, name: &str) -> Result<Option<Vec<(Expr, Expr)>>> {
        let set = match name {
            "and" => PatternSet::And,
            "and3" => PatternSet::And3,
            "or" => PatternSet::Or,
            "xor" => PatternSet::Xor,
            _ => return Ok(None),
        };
        self.bool_patterns(set).map(Some)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait BoolalgPatternsContextInternal {
    /// `_canonical(cond)`: every relational in `cond` made canonical.
    fn canonical_all(&self, e: &Expr) -> Result<Expr>;
    /// `_apply_patternbased_simplification(rv, patterns, measure,
    /// dominatingvalue, threeterm_patterns=...)`.
    fn patternbased(
        &self,
        rv: &Expr,
        patterns: &[(Expr, Expr)],
        dominating: Option<bool>,
        three: Option<&[(Expr, Expr)]>,
    ) -> Result<Expr>;
    /// The two-term (`n == 2`) and three-term (`n == 3`) replacement loops.
    fn patternbased_terms(
        &self,
        rel: Vec<Expr>,
        patterns: &[(Expr, Expr)],
        func: Compound,
        dominating: Option<bool>,
        n: usize,
    ) -> Result<Vec<Expr>>;
}

impl BoolalgPatternsContextInternal for crate::Context {
    fn canonical_all(&self, e: &Expr) -> Result<Expr> {
        let mut map = crate::hash::ExprMap::default();
        for r in self.relational_atoms(e) {
            let c = self.rel_canonical(&r)?;
            map.insert(r, c);
        }
        Ok(self.xreplace_one(e, &map))
    }
    fn patternbased(
        &self,
        rv: &Expr,
        patterns: &[(Expr, Expr)],
        dominating: Option<bool>,
        three: Option<&[(Expr, Expr)]>,
    ) -> Result<Expr> {
        let Node::Compound(func @ (Compound::And | Compound::Or | Compound::Xor), _) = rv.node()
        else {
            return Ok(rv.clone());
        };
        let func = *func;
        let (rels, non_rel): (Vec<Expr>, Vec<Expr>) =
            sympy_args(rv).into_iter().partition(is_relational);
        if rels.len() <= 1 {
            return Ok(rv.clone());
        }
        let (rels, non_real): (Vec<Expr>, Vec<Expr>) = rels.into_iter().partition(|r| {
            !self
                .free_symbols(r)
                .iter()
                .any(|s| crate::assume::ask(s, crate::assume::Fact::Real) == Some(false))
        });
        let mut rel = rels
            .iter()
            .map(|r| self.rel_canonical(r))
            .collect::<Result<Vec<_>>>()?;
        if let Some(three) = three {
            if rel.len() >= 3 {
                rel = self.patternbased_terms(rel, three, func, dominating, 3)?;
            }
        }
        rel = self.patternbased_terms(rel, patterns, func, dominating, 2)?;
        ordered(&mut rel);
        let mut all = rel
            .iter()
            .map(|r| self.canonical_all(r))
            .collect::<Result<Vec<_>>>()?;
        all.extend(non_rel);
        all.extend(non_real);
        self.boolean_kind_args(func, all)
    }
    fn patternbased_terms(
        &self,
        mut rel: Vec<Expr>,
        patterns: &[(Expr, Expr)],
        func: Compound,
        dominating: Option<bool>,
        n: usize,
    ) -> Result<Vec<Expr>> {
        let replacement = dominating.map(|d| self.boolean(d));
        let mut changed = true;
        while changed && rel.len() >= n {
            changed = false;
            // two terms: only < or <=; three terms: only > or >=
            rel = rel
                .iter()
                .map(|r| {
                    let flip = match r.node() {
                        Node::Compound(Compound::StrictGreaterThan | Compound::GreaterThan, _) => {
                            n == 2
                        }
                        Node::Compound(Compound::StrictLessThan | Compound::LessThan, _) => n == 3,
                        _ => false,
                    };
                    if flip {
                        self.rel_reversed(r).unwrap_or_else(|| r.clone())
                    } else {
                        r.clone()
                    }
                })
                .collect();
            ordered(&mut rel);
            let rtmp: Vec<Vec<Expr>> = rel
                .iter()
                .map(|r| match r.node() {
                    Node::Compound(
                        Compound::StrictGreaterThan
                        | Compound::GreaterThan
                        | Compound::StrictLessThan
                        | Compound::LessThan,
                        _,
                    ) => vec![r.clone()],
                    _ => match self.rel_reversed(r) {
                        Some(rr) => vec![r.clone(), rr],
                        None => vec![r.clone()],
                    },
                })
                .collect();
            let idxs: Vec<Vec<usize>> = if n == 2 {
                combinations2(rel.len())
            } else {
                permutations3(rel.len())
            };
            let mut results: Vec<(f64, (Vec<usize>, Expr))> = vec![];
            for idx in idxs {
                for (pattern, simp) in patterns {
                    let mut res = vec![];
                    for combo in product(&idx.iter().map(|&i| rtmp[i].clone()).collect::<Vec<_>>())
                    {
                        let old = self.tuple_(combo);
                        if let Some(m) = self.pattern_match(&old, pattern, false)? {
                            if !m.0.is_empty() {
                                res.push((m, old));
                            }
                        }
                    }
                    for (m, old) in res {
                        let map: crate::hash::ExprMap<Expr> = m.0.iter().cloned().collect();
                        let np = crate::subs::xreplace(std::slice::from_ref(simp), &map)?
                            .pop()
                            .unwrap();
                        if replacement.as_ref() == Some(&np) {
                            return Ok(vec![replacement.unwrap()]);
                        }
                        let has_minmax = post_order(std::slice::from_ref(&np)).iter().any(|x| {
                            matches!(x.node(), Node::Func(crate::Func::Min | crate::Func::Max, _))
                        });
                        if !is_kind(&np, Compound::ITE) && !has_minmax {
                            let before = self.boolean_kind_args(func, old.args().to_vec())?;
                            let saving =
                                self.simplify_measure(&before) - self.simplify_measure(&np);
                            if saving > 0.0 {
                                results.push((saving, (idx.clone(), np)));
                            }
                        }
                    }
                }
            }
            if !results.is_empty() {
                // `sorted(..., reverse=True)` keeps ties in order.
                let best = results.iter().map(|r| r.0).reduce(f64::max).unwrap();
                let (mut idx, newrel) = results.into_iter().find(|r| r.0 == best).unwrap().1;
                idx.sort_unstable();
                for &i in idx.iter().rev() {
                    rel.remove(i);
                }
                let neg_dom = dominating.map(|d| self.boolean(!d));
                if neg_dom.as_ref() != Some(&newrel) {
                    if is_kind(&newrel, func) {
                        rel.extend(sympy_args(&newrel));
                    } else {
                        rel.push(newrel);
                    }
                }
                changed = true;
            }
        }
        Ok(rel)
    }
}

/// Helpers whose argument or result types are internal to this implementation.
pub(super) trait BoolalgPatternsLocalContextInternal {
    /// The `Wild` patterns of `_simplify_patterns_and`, `_and3`, `_or` and
    /// `_xor`.
    fn bool_patterns(&self, set: PatternSet) -> Result<Vec<(Expr, Expr)>>;
}

impl BoolalgPatternsLocalContextInternal for crate::Context {
    fn bool_patterns(&self, set: PatternSet) -> Result<Vec<(Expr, Expr)>> {
        let w = |n: &str| self.wild(n, &[], vec![], vec![]);
        let (a, b, c) = (w("a")?, w("b")?, w("c")?);
        use Compound::{
            Equality as EQ, GreaterThan as GE, LessThan as LE, StrictGreaterThan as GT,
            StrictLessThan as LT, Unequality as NE,
        };
        let r = |k: Compound, x: &Expr, y: &Expr| self.relational(k, x, y);
        let t = |xs: Vec<Expr>| self.tuple_(xs);
        let f = self.boolean(false);
        let tr = self.boolean(true);
        let z = self.zero();
        let nb = self.neg_(&b);
        let max_bc = self.func_(crate::Func::Max, vec![b.clone(), c.clone()]);
        let min_bc = self.func_(crate::Func::Min, vec![b.clone(), c.clone()]);
        let abs_a = self.func_(crate::Func::Abs, vec![a.clone()]);
        let and = |xs: Vec<Expr>| self.and_or(true, xs);
        let or = |xs: Vec<Expr>| self.and_or(false, xs);
        let ite = |x: Expr, y: Expr, z: Expr| self.ite(&x, &y, &z);
        Ok(match set {
            PatternSet::And => vec![
                (t(vec![r(EQ, &a, &b)?, r(LT, &a, &b)?]), f.clone()),
                (t(vec![r(LT, &b, &a)?, r(LT, &a, &b)?]), f.clone()),
                (t(vec![r(EQ, &a, &b)?, r(LE, &b, &a)?]), r(EQ, &a, &b)?),
                (t(vec![r(LE, &b, &a)?, r(LE, &a, &b)?]), r(EQ, &a, &b)?),
                (t(vec![r(LE, &a, &b)?, r(LT, &a, &b)?]), r(LT, &a, &b)?),
                (t(vec![r(LE, &a, &b)?, r(NE, &a, &b)?]), r(LT, &a, &b)?),
                (t(vec![r(LT, &a, &b)?, r(NE, &a, &b)?]), r(LT, &a, &b)?),
                (
                    t(vec![r(EQ, &a, &b)?, r(EQ, &a, &nb)?]),
                    and(vec![r(EQ, &a, &z)?, r(EQ, &b, &z)?])?,
                ),
                (t(vec![r(LE, &b, &a)?, r(LE, &c, &a)?]), r(GE, &a, &max_bc)?),
                (
                    t(vec![r(LE, &b, &a)?, r(LT, &c, &a)?]),
                    ite(r(GT, &b, &c)?, r(GE, &a, &b)?, r(GT, &a, &c)?)?,
                ),
                (t(vec![r(LT, &b, &a)?, r(LT, &c, &a)?]), r(GT, &a, &max_bc)?),
                (t(vec![r(LE, &a, &b)?, r(LE, &a, &c)?]), r(LE, &a, &min_bc)?),
                (
                    t(vec![r(LE, &a, &b)?, r(LT, &a, &c)?]),
                    ite(r(LT, &b, &c)?, r(LE, &a, &b)?, r(LT, &a, &c)?)?,
                ),
                (t(vec![r(LT, &a, &b)?, r(LT, &a, &c)?]), r(LT, &a, &min_bc)?),
                (
                    t(vec![r(LE, &a, &b)?, r(LE, &c, &a)?]),
                    ite(
                        r(EQ, &b, &c)?,
                        r(EQ, &a, &b)?,
                        ite(
                            r(LT, &b, &c)?,
                            f.clone(),
                            and(vec![r(LE, &a, &b)?, r(GE, &a, &c)?])?,
                        )?,
                    )?,
                ),
                (
                    t(vec![r(LE, &c, &a)?, r(LE, &a, &b)?]),
                    ite(
                        r(EQ, &b, &c)?,
                        r(EQ, &a, &b)?,
                        ite(
                            r(LT, &b, &c)?,
                            f.clone(),
                            and(vec![r(LE, &a, &b)?, r(GE, &a, &c)?])?,
                        )?,
                    )?,
                ),
                (
                    t(vec![r(LT, &a, &b)?, r(LT, &c, &a)?]),
                    ite(
                        r(LT, &b, &c)?,
                        f.clone(),
                        and(vec![r(LT, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &c, &a)?, r(LT, &a, &b)?]),
                    ite(
                        r(LT, &b, &c)?,
                        f.clone(),
                        and(vec![r(LT, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LE, &a, &b)?, r(LT, &c, &a)?]),
                    ite(
                        r(LE, &b, &c)?,
                        f.clone(),
                        and(vec![r(LE, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LE, &c, &a)?, r(LT, &a, &b)?]),
                    ite(
                        r(LE, &b, &c)?,
                        f.clone(),
                        and(vec![r(LT, &a, &b)?, r(GE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(EQ, &a, &b)?, r(EQ, &a, &c)?]),
                    ite(r(EQ, &b, &c)?, r(EQ, &a, &b)?, f.clone())?,
                ),
                (
                    t(vec![r(LT, &a, &b)?, r(LT, &nb, &a)?]),
                    ite(r(GT, &b, &z)?, r(LT, &abs_a, &b)?, f.clone())?,
                ),
                (
                    t(vec![r(LE, &a, &b)?, r(LE, &nb, &a)?]),
                    ite(r(GE, &b, &z)?, r(LE, &abs_a, &b)?, f.clone())?,
                ),
            ],
            PatternSet::And3 => vec![
                (
                    t(vec![r(GE, &a, &b)?, r(GE, &b, &c)?, r(GT, &c, &a)?]),
                    f.clone(),
                ),
                (
                    t(vec![r(GE, &a, &b)?, r(GT, &b, &c)?, r(GT, &c, &a)?]),
                    f.clone(),
                ),
                (
                    t(vec![r(GT, &a, &b)?, r(GT, &b, &c)?, r(GT, &c, &a)?]),
                    f.clone(),
                ),
                (
                    t(vec![r(GE, &a, &b)?, r(GE, &a, &c)?, r(GE, &b, &c)?]),
                    and(vec![r(GE, &a, &b)?, r(GE, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &a, &b)?, r(GE, &a, &c)?, r(GT, &b, &c)?]),
                    and(vec![r(GE, &a, &b)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &a, &b)?, r(GT, &a, &c)?, r(GT, &b, &c)?]),
                    and(vec![r(GE, &a, &b)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &a, &c)?, r(GT, &a, &b)?, r(GT, &b, &c)?]),
                    and(vec![r(GT, &a, &b)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &b, &c)?, r(GT, &a, &b)?, r(GT, &a, &c)?]),
                    and(vec![r(GT, &a, &b)?, r(GE, &b, &c)?])?,
                ),
                (
                    t(vec![r(GT, &a, &b)?, r(GT, &a, &c)?, r(GT, &b, &c)?]),
                    and(vec![r(GT, &a, &b)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &b, &a)?, r(GE, &c, &a)?, r(GE, &b, &c)?]),
                    and(vec![r(GE, &c, &a)?, r(GE, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &b, &a)?, r(GE, &c, &a)?, r(GT, &b, &c)?]),
                    and(vec![r(GE, &c, &a)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &b, &a)?, r(GT, &c, &a)?, r(GT, &b, &c)?]),
                    and(vec![r(GT, &c, &a)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &c, &a)?, r(GT, &b, &a)?, r(GT, &b, &c)?]),
                    and(vec![r(GE, &c, &a)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &b, &c)?, r(GT, &b, &a)?, r(GT, &c, &a)?]),
                    and(vec![r(GT, &c, &a)?, r(GE, &b, &c)?])?,
                ),
                (
                    t(vec![r(GT, &b, &a)?, r(GT, &c, &a)?, r(GT, &b, &c)?]),
                    and(vec![r(GT, &c, &a)?, r(GT, &b, &c)?])?,
                ),
                (
                    t(vec![r(GE, &a, &b)?, r(GE, &b, &c)?, r(GE, &c, &a)?]),
                    and(vec![r(EQ, &a, &b)?, r(EQ, &b, &c)?])?,
                ),
            ],
            PatternSet::Xor => vec![
                (t(vec![r(EQ, &a, &b)?, r(LE, &a, &b)?]), r(LT, &a, &b)?),
                (t(vec![r(EQ, &a, &b)?, r(LT, &a, &b)?]), r(LE, &a, &b)?),
                (t(vec![r(LE, &a, &b)?, r(LT, &a, &b)?]), r(EQ, &a, &b)?),
                (t(vec![r(LE, &a, &b)?, r(LE, &b, &a)?]), r(NE, &a, &b)?),
                (t(vec![r(LE, &b, &a)?, r(NE, &a, &b)?]), r(LE, &a, &b)?),
                (t(vec![r(LT, &b, &a)?, r(NE, &a, &b)?]), r(LT, &a, &b)?),
                (
                    t(vec![r(LE, &b, &a)?, r(LE, &c, &a)?]),
                    and(vec![r(GE, &a, &min_bc)?, r(LT, &a, &max_bc)?])?,
                ),
                (
                    t(vec![r(LE, &b, &a)?, r(LT, &c, &a)?]),
                    ite(
                        r(GT, &b, &c)?,
                        and(vec![r(GT, &a, &c)?, r(LT, &a, &b)?])?,
                        and(vec![r(GE, &a, &b)?, r(LE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &b, &a)?, r(LT, &c, &a)?]),
                    and(vec![r(GT, &a, &min_bc)?, r(LE, &a, &max_bc)?])?,
                ),
                (
                    t(vec![r(LE, &a, &b)?, r(LE, &a, &c)?]),
                    and(vec![r(LE, &a, &max_bc)?, r(GT, &a, &min_bc)?])?,
                ),
                (
                    t(vec![r(LE, &a, &b)?, r(LT, &a, &c)?]),
                    ite(
                        r(LT, &b, &c)?,
                        and(vec![r(LT, &a, &c)?, r(GT, &a, &b)?])?,
                        and(vec![r(LE, &a, &b)?, r(GE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &a, &b)?, r(LT, &a, &c)?]),
                    and(vec![r(LT, &a, &max_bc)?, r(GE, &a, &min_bc)?])?,
                ),
            ],
            PatternSet::Or => vec![
                (t(vec![r(LE, &b, &a)?, r(LE, &a, &b)?]), tr.clone()),
                (t(vec![r(LE, &b, &a)?, r(NE, &a, &b)?]), tr.clone()),
                (t(vec![r(EQ, &a, &b)?, r(LE, &a, &b)?]), r(LE, &a, &b)?),
                (t(vec![r(EQ, &a, &b)?, r(LT, &a, &b)?]), r(LE, &a, &b)?),
                (t(vec![r(LT, &b, &a)?, r(LT, &a, &b)?]), r(NE, &a, &b)?),
                (t(vec![r(LT, &b, &a)?, r(NE, &a, &b)?]), r(NE, &a, &b)?),
                (t(vec![r(LE, &a, &b)?, r(LT, &a, &b)?]), r(LE, &a, &b)?),
                (
                    t(vec![r(EQ, &a, &b)?, r(NE, &a, &c)?]),
                    ite(r(EQ, &b, &c)?, tr.clone(), r(NE, &a, &c)?)?,
                ),
                (
                    t(vec![r(NE, &a, &b)?, r(NE, &a, &c)?]),
                    ite(r(EQ, &b, &c)?, r(NE, &a, &b)?, tr.clone())?,
                ),
                (t(vec![r(LE, &b, &a)?, r(LE, &c, &a)?]), r(GE, &a, &min_bc)?),
                (
                    t(vec![r(LE, &b, &a)?, r(LT, &c, &a)?]),
                    ite(r(GT, &b, &c)?, r(LT, &c, &a)?, r(LE, &b, &a)?)?,
                ),
                (t(vec![r(LT, &b, &a)?, r(LT, &c, &a)?]), r(GT, &a, &min_bc)?),
                (t(vec![r(LE, &a, &b)?, r(LE, &a, &c)?]), r(LE, &a, &max_bc)?),
                (
                    t(vec![r(LE, &a, &b)?, r(LT, &a, &c)?]),
                    ite(r(GE, &b, &c)?, r(LE, &a, &b)?, r(LT, &a, &c)?)?,
                ),
                (t(vec![r(LT, &a, &b)?, r(LT, &a, &c)?]), r(LT, &a, &max_bc)?),
                (
                    t(vec![r(LE, &a, &b)?, r(LE, &c, &a)?]),
                    ite(
                        r(GE, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LE, &a, &b)?, r(GE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LE, &c, &a)?, r(LE, &a, &b)?]),
                    ite(
                        r(GE, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LE, &a, &b)?, r(GE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &a, &b)?, r(LT, &c, &a)?]),
                    ite(
                        r(GT, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LT, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &c, &a)?, r(LT, &a, &b)?]),
                    ite(
                        r(GT, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LT, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LE, &a, &b)?, r(LT, &c, &a)?]),
                    ite(
                        r(GE, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LE, &a, &b)?, r(GT, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LE, &c, &a)?, r(LT, &a, &b)?]),
                    ite(
                        r(GE, &b, &c)?,
                        tr.clone(),
                        or(vec![r(LT, &a, &b)?, r(GE, &a, &c)?])?,
                    )?,
                ),
                (
                    t(vec![r(LT, &b, &a)?, r(LT, &a, &nb)?]),
                    ite(r(GE, &b, &z)?, r(GT, &abs_a, &b)?, tr.clone())?,
                ),
                (
                    t(vec![r(LE, &b, &a)?, r(LE, &a, &nb)?]),
                    ite(r(GT, &b, &z)?, r(GE, &abs_a, &b)?, tr.clone())?,
                ),
            ],
        })
    }
}
