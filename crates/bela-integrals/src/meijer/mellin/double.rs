//! `_meijerint_definite_4(f, x, only_double=True)`: the integral from 0 to
//! oo of a product of two G functions (`_rewrite2`, `_rewrite_saxena`,
//! `_check_antecedents`, `_int0oo`), and `my_integrator` of
//! `_rewrite_single`.
//!
//! Ported from SymPy 1.14 (`meijerint.py`), Copyright (c) SymPy
//! Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use super::super::conditions::{and, two};
use super::super::rewrite::{get_coeff_exp, inflate, split};
use super::super::*;
use crate::assume::facts;
use crate::ext::hyperexpand::Rewrite as HxRewrite;
use crate::transforms::{TResult as MResult, is_false};

/// `_rewrite2(f, x)`: `fac, po, g1, g2, cond`.
type Rewrite2 = (Expr, Expr, Vec<Term>, Vec<Term>, Expr);

/// `_exponents(expr, x)`.
fn exponents(c: &Context, e: &Expr, x: &Expr, out: &mut Vec<Expr>) {
    if e == x {
        out.push(c.one());
        return;
    }
    if let Node::Pow([b, p]) = e.node()
        && b == x
    {
        out.push(p.clone());
        return;
    }
    for a in crate::order::sympy_args(e).iter() {
        exponents(c, a, x, out);
    }
}
fn count_distinct(mut v: Vec<Expr>) -> usize {
    v.sort_by_cached_key(crate::order::sort_key);
    v.dedup();
    v.len()
}
/// `_functions(expr, x)`: the distinct classes of functions of `x`.
fn functions(c: &Context, e: &Expr, x: &Expr) -> usize {
    let mut out: Vec<String> = vec![];
    for n in crate::traverse::post_order(std::slice::from_ref(e)) {
        let name = match n.node() {
            Node::Func(f, _) => f.name().to_string(),
            Node::Apply(..) => crate::order::class_name(&n).to_string(),
            _ => continue,
        };
        if c.free_symbols(&n).contains(x) && !out.contains(&name) {
            out.push(name);
        }
    }
    out.len()
}

/// `multiset_partitions(gs, 2)` (more than two factors): the factors are
/// sorted (`ordered`) unless they are all equal, then
///
/// - all equal: the integer partitions of `n` into two parts, smaller
///   block first, by increasing size;
/// - otherwise: the first block's multiplicities (over the distinct
///   factors) in decreasing lexicographic order, never below the second
///   block's (the order of `_set_partitions` for distinct factors and of
///   `MultisetPartitionTraverser.enum_range` for repeated ones).
fn two_block_partitions(mut gs: Vec<Expr>) -> Vec<(Vec<Expr>, Vec<Expr>)> {
    let n = gs.len();
    if gs.iter().all(|g| *g == gs[0]) {
        return (1..=n / 2)
            .map(|k| (vec![gs[0].clone(); k], vec![gs[0].clone(); n - k]))
            .collect();
    }
    crate::order::ordered(&mut gs);
    let mut elements: Vec<Expr> = vec![];
    let mut mult: Vec<usize> = vec![];
    for g in gs {
        match elements.last() {
            Some(e) if *e == g => *mult.last_mut().expect("a count") += 1,
            _ => {
                elements.push(g);
                mult.push(1);
            }
        }
    }
    fn walk(i: usize, mult: &[usize], v: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if i == mult.len() {
            out.push(v.clone());
            return;
        }
        for k in (0..=mult[i]).rev() {
            v.push(k);
            walk(i + 1, mult, v, out);
            v.pop();
        }
    }
    let mut vs = vec![];
    walk(0, &mult, &mut vec![], &mut vs);
    let block = |v: &[usize]| -> Vec<Expr> {
        elements
            .iter()
            .zip(v)
            .flat_map(|(e, &k)| std::iter::repeat_n(e.clone(), k))
            .collect()
    };
    vs.into_iter()
        .filter_map(|v| {
            let w: Vec<usize> = mult.iter().zip(&v).map(|(m, k)| m - k).collect();
            if v.iter().all(|&k| k == 0) || w.iter().all(|&k| k == 0) || v < w {
                return None;
            }
            Some((block(&v), block(&w)))
        })
        .collect()
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait MeijerMellinDoubleContextInternal {
    /// `_mul_args(f)`. `[base]*n` raises OverflowError for an `n` past
    /// `sys.maxsize`.
    fn mellin_mul_args(&self, f: &Expr) -> Result<Vec<Expr>>;
    /// `_mul_as_two_parts(f)`, in `multiset_partitions(gs, 2)` order.
    fn mellin_two_parts(&self, f: &Expr) -> Result<Option<Vec<(Expr, Expr)>>>;
    /// `_rewrite2(f, x)`.
    fn mellin_rewrite2(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite2>>;
    /// `_rewrite_saxena(fac, po, g1, g2, x, full_pb)`: `C, f1, f2`.
    fn mellin_saxena(
        &self,
        fac: &Expr,
        po: &Expr,
        g1: &G,
        g2: &G,
        x: &Expr,
        full_pb: bool,
    ) -> Result<Option<(Expr, G, G)>>;
    /// `_int0oo(g1, g2, x)`.
    fn mellin_int0oo(&self, g1: &G, g2: &G, x: &Expr) -> Result<Expr>;
    /// `_meijerint_definite_4(f, x, only_double=True)`.
    fn mellin_definite4_double(&self, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>>;
    /// `my_integrator(f, x)` of `_rewrite_single`: `(res, cond)`, or
    /// `None` for the unevaluated `Integral`.
    fn mellin_integrator(&self, f: &Expr, x: &Expr) -> MResult<Option<(Expr, Expr)>>;
}

impl MeijerMellinDoubleContextInternal for crate::Context {
    fn mellin_mul_args(&self, f: &Expr) -> Result<Vec<Expr>> {
        let mut gs = vec![];
        for g in self.make_mul_args(f) {
            if let Node::Pow([base, e]) = g.node()
                && let Some(n) = e.as_number().and_then(|n| n.as_integer())
            {
                let negative = n.is_negative();
                let Some(n) = n.abs().to_i64() else {
                    return Err(crate::error::Error::Overflow(
                        "cannot fit 'Integer' into an index-sized integer".into(),
                    ));
                };
                let base = if negative {
                    self.div_(&self.one(), base)
                } else {
                    base.clone()
                };
                for _ in 0..n {
                    gs.push(base.clone());
                }
                continue;
            }
            gs.push(g);
        }
        Ok(gs)
    }
    fn mellin_two_parts(&self, f: &Expr) -> Result<Option<Vec<(Expr, Expr)>>> {
        let gs = self.mellin_mul_args(f)?;
        if gs.len() < 2 {
            return Ok(None);
        }
        if gs.len() == 2 {
            return Ok(Some(vec![(gs[0].clone(), gs[1].clone())]));
        }
        Ok(Some(
            two_block_partitions(gs)
                .into_iter()
                .map(|(a, b)| (self.mul_(a), self.mul_(b)))
                .collect(),
        ))
    }
    fn mellin_rewrite2(&self, f: &Expr, x: &Expr) -> Result<Option<Rewrite2>> {
        let (fac, po, g) = split(self, f, x);
        for e in self.mellin_mul_args(&g)? {
            if self.meijer_rewrite_single_mode(&e, x, false)?.is_none() {
                return Ok(None);
            }
        }
        let Some(l) = self.mellin_two_parts(&g)? else {
            return Ok(None);
        };
        // ordered(l, [max exponents, max functions, max splitting points])
        let mut keyed = vec![];
        for (a, b) in l {
            let ea = {
                let mut v = vec![];
                exponents(self, &a, x, &mut v);
                count_distinct(v)
            };
            let eb = {
                let mut v = vec![];
                exponents(self, &b, x, &mut v);
                count_distinct(v)
            };
            let k1 = ea.max(eb);
            let k2 = functions(self, &a, x).max(functions(self, &b, x));
            let sa = super::super::rewrite::splitting_points(self, &a, x)?.len();
            let sb = super::super::rewrite::splitting_points(self, &b, x)?.len();
            let k3 = sa.max(sb);
            keyed.push(((k1, k2, k3), self.tuple_(vec![a, b])));
        }
        keyed.sort_by_key(|p| p.0);
        let mut l = vec![];
        let mut i = 0;
        while i < keyed.len() {
            let mut j = i + 1;
            while j < keyed.len() && keyed[j].0 == keyed[i].0 {
                j += 1;
            }
            let mut group: Vec<Expr> = keyed[i..j].iter().map(|k| k.1.clone()).collect();
            crate::order::ordered(&mut group);
            l.extend(group);
            i = j;
        }
        for recursive in [false, true] {
            for pair in &l {
                let (fac1, fac2) = (&pair.args()[0], &pair.args()[1]);
                let Some(g1) = self.meijer_rewrite_single_mode(fac1, x, recursive)? else {
                    continue;
                };
                let Some(g2) = self.meijer_rewrite_single_mode(fac2, x, recursive)? else {
                    continue;
                };
                if g1.terms.is_empty() || g2.terms.is_empty() {
                    continue;
                }
                let cond = and(self, vec![g1.condition.clone(), g2.condition.clone()])?;
                if !is_false(&cond) {
                    return Ok(Some((
                        fac.clone(),
                        self.pow_(x, &po),
                        g1.terms,
                        g2.terms,
                        cond,
                    )));
                }
            }
        }
        Ok(None)
    }
    fn mellin_saxena(
        &self,
        fac: &Expr,
        po: &Expr,
        g1: &G,
        g2: &G,
        x: &Expr,
        full_pb: bool,
    ) -> Result<Option<(Expr, G, G)>> {
        let pb = |g: &G| -> Result<G> {
            let (a, b) = get_coeff_exp(self, &g.argument, x)?;
            let period = self.meijerg_get_period(&g.expr(self)?)?;
            let mut res = self.func(Func::PrincipalBranch, &[a, period])?;
            if !full_pb {
                res = self.replace_bottom_up(&res, &mut |n| {
                    Ok(match n.node() {
                        Node::Func(Func::PrincipalBranch, v) => Some(v[0].clone()),
                        _ => None,
                    })
                })?;
            }
            let mut h = g.clone();
            h.argument = self.mul_(vec![res, self.pow_(x, &b)]);
            Ok(h)
        };
        let (_, s) = get_coeff_exp(self, po, x)?;
        let (_, mut b1) = get_coeff_exp(self, &g1.argument, x)?;
        let (_, mut b2) = get_coeff_exp(self, &g2.argument, x)?;
        let mut g1 = g1.clone();
        let mut g2 = g2.clone();
        if facts(&b1).negative() == Some(true) && b1.as_number().is_some() {
            b1 = self.neg_(&b1);
            g1 = g1.flip(self);
        }
        if facts(&b2).negative() == Some(true) && b2.as_number().is_some() {
            b2 = self.neg_(&b2);
            g2 = g2.flip(self);
        }
        let (Some((m1, n1)), Some((m2, n2))) = (
            b1.as_number().and_then(|n| n.as_fraction()),
            b2.as_number().and_then(|n| n.as_fraction()),
        ) else {
            return Ok(None);
        };
        let p1 = m1.mul(&n2);
        let p2 = m2.mul(&n1);
        if p1.is_zero() || p2.is_zero() {
            return Err(crate::error::Error::ZeroDivision(
                "integer division or modulo by zero".into(),
            ));
        }
        let g = p1.gcd(&p2);
        let tau = p1.abs().div_mod_floor(&g).0.mul(&p2.abs());
        let (Some(r1), Some(r2)) = (
            tau.div_mod_floor(&p1).0.to_i64(),
            tau.div_mod_floor(&p2).0.to_i64(),
        ) else {
            return Err(crate::error::Error::Unsupported("Saxena inflation".into()));
        };
        let (c1, g1) = inflate(self, &g1, r1);
        let (c2, g2) = inflate(self, &g2, r2);
        let g1 = pb(&g1)?;
        let g2 = pb(&g2)?;
        let fac = self.mul_(vec![fac.clone(), c1, c2]);
        let (a1, b) = get_coeff_exp(self, &g1.argument, x)?;
        let (a2, _) = get_coeff_exp(self, &g2.argument, x)?;
        let exp = self.sub_(&self.div_(&self.add_(vec![s, self.one()]), &b), &self.one());
        let fac = self.div_(
            &fac,
            &self.mul_(vec![self.func(Func::Abs, &[b])?, self.pow_(&a1, &exp)]),
        );
        let g1 = g1.map(
            |v| self.add_(vec![v.clone(), exp.clone()]),
            self.mul_(vec![a1, x.clone()]),
        );
        let mut g2 = g2;
        g2.argument = self.mul_(vec![a2, x.clone()]);
        // meijerg() validates the parameters
        g1.expr(self)?;
        g2.expr(self)?;
        Ok(Some((self.powdenest_opts(&fac, false, true)?, g1, g2)))
    }
    fn mellin_int0oo(&self, g1: &G, g2: &G, x: &Expr) -> Result<Expr> {
        let (eta, _) = get_coeff_exp(self, &g1.argument, x)?;
        let (omega, _) = get_coeff_exp(self, &g2.argument, x)?;
        let neg = |v: &[Expr]| v.iter().map(|a| self.neg_(a)).collect::<Vec<_>>();
        let mut an = neg(&g1.bm);
        an.extend(g2.an.iter().cloned());
        let mut ap = g2.ap.clone();
        ap.extend(neg(&g1.bq));
        let mut bm = neg(&g1.an);
        bm.extend(g2.bm.iter().cloned());
        let mut bq = g2.bq.clone();
        bq.extend(neg(&g1.ap));
        let g = self.meijerg_new(&an, &ap, &bm, &bq, &self.div_(&omega, &eta), true)?;
        Ok(self.div_(&g, &eta))
    }
    fn mellin_definite4_double(&self, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
        let Some((fac, po, g1, g2, cond0)) = self.mellin_rewrite2(f, x)? else {
            return Ok(None);
        };
        for full_pb in [false, true] {
            let mut cond = cond0.clone();
            let mut res = vec![];
            'outer: for t1 in &g1 {
                for t2 in &g2 {
                    let Some((c, f1, f2)) = self.mellin_saxena(
                        &self.mul_(vec![
                            fac.clone(),
                            t1.coefficient.clone(),
                            t2.coefficient.clone(),
                        ]),
                        &self.mul_(vec![
                            po.clone(),
                            self.pow_(
                                x,
                                &self.add_(vec![t1.exponent.clone(), t2.exponent.clone()]),
                            ),
                        ]),
                        &t1.g,
                        &t2.g,
                        x,
                        full_pb,
                    )?
                    else {
                        return Ok(None);
                    };
                    let (sigma, _) = get_coeff_exp(self, &f1.argument, x)?;
                    let (omega, _) = get_coeff_exp(self, &f2.argument, x)?;
                    cond = and(self, vec![cond, two(self, &f1, &f2, &sigma, &omega)?])?;
                    if is_false(&cond) {
                        break 'outer;
                    }
                    res.push(self.mul_(vec![c, self.mellin_int0oo(&f1, &f2, x)?]));
                }
            }
            let cond = super::super::conditions::finish(self, &cond)?;
            if !is_false(&cond) {
                return Ok(Some((self.add_(res), cond)));
            }
        }
        Ok(None)
    }
    fn mellin_integrator(&self, f: &Expr, x: &Expr) -> MResult<Option<(Expr, Expr)>> {
        let Some((res, cond)) = self.mellin_definite4_double(f, x)? else {
            return Ok(None);
        };
        let res = self.hyperexpand_opts(&res, false, HxRewrite::NonRepSmall, None)?;
        let res = self.unpolarify(&res, false)?;
        Ok(Some((res, cond)))
    }
}
