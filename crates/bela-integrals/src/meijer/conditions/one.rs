//! `_check_antecedents_1` of SymPy 1.14's meijerint.py: when the Mellin
//! transform of one G function exists (Luke §5.6.1, Prudnikov 2.24.2).
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::*;
use crate::expr::Compound::{
    Equality as Eq, StrictGreaterThan as Gt, StrictLessThan as Lt, Unequality as Ne,
};
#[allow(unused_imports)]
use crate::prelude::*;

/// `_check_antecedents_1(g, x, helper)` for `g` with argument `eta*x`.
pub(crate) fn antecedents_1(c: &Context, g: &G, eta: &Expr, helper: bool) -> Result<Expr> {
    let (m, n) = (g.bm.len() as i64, g.an.len() as i64);
    let (p, q) = (
        (g.an.len() + g.ap.len()) as i64,
        (g.bm.len() + g.bq.len()) as i64,
    );
    if p > q {
        // Upstream recurses on the flipped function without `helper`.
        return antecedents_1(c, &g.flip(c), &c.div_(&c.one(), eta), false);
    }
    let rel = |k, a: &Expr, b: &Expr| c.relational(k, a, b);
    let b = |v: bool| c.boolean(v);
    let and = |v: Vec<Expr>| c.and_or(true, v);
    let one = c.one();
    let pi = c.special(Special::Pi);
    // delta = m + n - (p + q)/2
    let delta = c.mj_rat(g.delta2(), 2);
    let delta_num = g.delta2();
    let mut tmp = vec![];
    for bb in &g.bm {
        tmp.push(rel(Lt, &c.neg_(&re(c, bb)), &one)?);
    }
    for a in &g.an {
        // `1 < 1 - re(a)` is `(1 - re(a)) > 1`.
        tmp.push(rel(Gt, &c.sub_(&one, &re(c, a)), &one)?);
    }
    let cond_3 = and(tmp)?;
    let cond_4 = rel(
        Gt,
        &c.add_(vec![c.neg_(&re(c, &g.nu(c))), c.mj_rat(q + 1 - p, 2)]),
        &c.int(q - p),
    )?;
    let ua = abs(c, &angle(c, eta));
    let delta_pi = c.mul_(vec![delta.clone(), pi.clone()]);
    let mut conds = vec![];
    // case 1
    let tmp1 = vec![b(1 <= n), b(p < q), b(1 <= m)];
    let tmp2 = vec![
        b(1 <= p),
        b(1 <= m),
        b(q == p + 1),
        b(!(n == 0 && m == p + 1)),
    ];
    let mut tmp3 = vec![b(1 <= p), b(q == p)];
    // range(ceiling(delta/2) + 1)
    let top = (delta_num as f64 / 4.0).ceil() as i64;
    for k in 0..=top {
        tmp3.push(rel(
            Ne,
            &ua,
            &c.mul_(vec![c.sub_(&delta, &c.int(2 * k)), pi.clone()]),
        )?);
    }
    let tmp = [b(delta_num > 0), rel(Lt, &ua, &delta_pi)?];
    let extra = if helper {
        vec![]
    } else {
        vec![rel(Ne, eta, &c.zero())?, cond_3.clone()]
    };
    for t in [tmp1, tmp2, tmp3] {
        let mut v = t;
        v.extend(tmp.iter().cloned());
        v.extend(extra.iter().cloned());
        conds.push(and(v)?);
    }
    // case 2
    let extra = if helper { vec![] } else { vec![cond_3.clone()] };
    let mut v = vec![b(n == 0), b(p < m), b(m <= q), rel(Lt, &ua, &delta_pi)?];
    v.extend(extra);
    conds.push(and(v)?);
    // case 3
    let extra = if helper {
        vec![]
    } else {
        vec![cond_3.clone(), cond_4]
    };
    let mut v = vec![
        b(p < q),
        b(1 <= m),
        b(delta_num > 0),
        rel(Eq, &ua, &delta_pi)?,
    ];
    v.extend(extra.iter().cloned());
    conds.push(and(v)?);
    let mut v = vec![b(p <= q - 2), b(delta_num == 0), rel(Eq, &ua, &c.zero())?];
    v.extend(extra);
    conds.push(and(v)?);
    // extra case from the Wolfram functions site (Prudnikov 2.24.2)
    let mut v = vec![
        b(p == q),
        b(delta_num == 0),
        rel(Eq, &angle(c, eta), &c.zero())?,
        rel(Ne, eta, &c.zero())?,
    ];
    if !helper {
        v.push(cond_3.clone());
    }
    let ap: Vec<Expr> = g.an.iter().chain(&g.ap).cloned().collect();
    let bq: Vec<Expr> = g.bm.iter().chain(&g.bq).cloned().collect();
    let s: Vec<Expr> = ap.iter().zip(&bq).map(|(a, bb)| c.sub_(bb, a)).collect();
    v.push(rel(Lt, &re(c, &c.add_(s)), &c.zero())?);
    conds.push(and(v)?);
    // second extra case
    let mut v = vec![b(delta_num > 0), rel(Lt, &ua, &delta_pi)?];
    if !helper {
        v.push(cond_3);
    }
    conds.push(and(v)?);
    c.and_or(false, conds)
}
