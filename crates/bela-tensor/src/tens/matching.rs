//! Matching of tensor expressions (`matches` of `Tensor`, `TensMul`,
//! `TensAdd`, `WildTensor` and `WildTensorIndex`), which `match` and
//! `replace` use.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::build::matching::Repl;
use crate::error::{Error, Result};
use crate::expr::{Expr, Node};

use super::expr::{coeff, components, get_free_indices, get_indices};
use super::{T, class, index_type, is, is_index, is_tens_expr, is_tensor, is_up, neg};

fn get<'a>(r: &'a Repl, k: &Expr) -> Option<&'a Expr> {
    r.0.iter().find(|(a, _)| a == k).map(|(_, v)| v)
}

fn update(r: &mut Repl, m: &Repl) {
    for (k, v) in &m.0 {
        r.insert(k, v);
    }
}

/// `_get_wilds(expr)`: the wild symbols, functions, tensors, indices and
/// heads in `e`.
pub fn wilds(e: &Expr) -> Vec<Expr> {
    let mut out: Vec<Expr> = vec![];
    for x in crate::traverse::post_order(std::slice::from_ref(e)) {
        let w = match x.node() {
            Node::Symbol(s) => s.is_wild() || s.is_wild_function(),
            _ => matches!(
                class(&x),
                Some(T::WildTensor | T::WildTensorIndex | T::WildTensorHead)
            ),
        };
        if w && !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

/// `pattern.matches(expr, repl_dict, old)` for a tensor pattern.
pub fn matches(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Result<Option<Repl>> {
    match class(pat) {
        Some(T::WildTensorIndex) => Ok(wild_index_matches(pat, expr, repl)),
        Some(T::WildTensor) => wild_tensor_matches(pat, expr, repl),
        Some(T::Tensor) => tensor_matches(pat, expr, repl, old),
        Some(T::TensMul) => mul_matches(pat, expr, repl, old),
        Some(T::TensAdd) => add_matches(pat, expr, repl, old),
        _ => Ok(basic_matches(pat, expr, repl, old)),
    }
}

/// `Basic.matches` of a class without its own: arguments matched in turn.
fn basic_matches(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Option<Repl> {
    if class(pat) != class(expr) {
        return None;
    }
    if pat == expr {
        return Some(repl.clone());
    }
    if pat.args().len() != expr.args().len() {
        return None;
    }
    let ctx = pat.context();
    let mut d = repl.clone();
    for (a, b) in pat.args().iter().zip(expr.args()) {
        if a == b {
            continue;
        }
        let ax = super::expr::xreplace(a, &d.0).ok()?;
        d = ctx.pattern_matches(&ax, b, &d, old).ok()??;
    }
    Some(d)
}

/// `WildTensorIndex.matches(expr)`.
fn wild_index_matches(pat: &Expr, expr: &Expr, repl: &Repl) -> Option<Repl> {
    if !is_index(expr) || index_type(pat) != index_type(expr) {
        return None;
    }
    let ignore = super::truth(&pat.args()[3]);
    if !ignore && is_up(pat) != is_up(expr) {
        return None;
    }
    let mut d = repl.clone();
    d.insert(pat, expr);
    Some(d)
}

/// `index.matches(other)` of any index.
fn index_matches(pat: &Expr, expr: &Expr) -> Option<Repl> {
    if is(pat, T::WildTensorIndex) {
        return wild_index_matches(pat, expr, &Repl::default());
    }
    basic_matches(pat, expr, &Repl::default(), false)
}

/// `WildTensor.matches(expr)`.
fn wild_tensor_matches(pat: &Expr, expr: &Expr, repl: &Repl) -> Result<Option<Repl>> {
    let ctx = pat.context();
    if !is_tens_expr(expr) && !expr.is_one() {
        return Ok(None);
    }
    let mut d = repl.clone();
    let indices = super::tensor_indices(pat);
    if !indices.is_empty() {
        if !is_tens_expr(expr) {
            return Ok(None);
        }
        let e_indices = get_free_indices(expr)?;
        if e_indices.len() != indices.len() {
            return Ok(None);
        }
        let head = super::component(pat);
        if super::truth(&head.args()[4]) {
            match match_ignoring_order(pat, expr)? {
                None => return Ok(None),
                Some(m) => update(&mut d, &m),
            }
        } else {
            for (i, e) in indices.iter().zip(&e_indices) {
                match index_matches(i, e) {
                    None => return Ok(None),
                    Some(m) => update(&mut d, &m),
                }
            }
        }
        let w = super::raw(&ctx, T::WildTensExpr, vec![expr.clone()]);
        d.insert(head, &w);
    } else {
        d.insert(pat, expr);
    }
    Ok(Some(d))
}

/// `WildTensor._match_indices_ignoring_order(expr)`.
fn match_ignoring_order(pat: &Expr, expr: &Expr) -> Result<Option<Repl>> {
    let mut d = Repl::default();
    let indices = super::tensor_indices(pat);
    let kind = |i: &Expr| -> u8 {
        if is(i, T::WildTensorIndex) {
            if super::truth(&i.args()[3]) { 2 } else { 1 }
        } else {
            0
        }
    };
    let mut matched: Vec<Expr> = vec![];
    let all = get_indices(expr)?;
    for ind in indices.iter().filter(|i| kind(i) == 0) {
        let mut ok = false;
        for e in &all {
            if matched.contains(e) {
                continue;
            }
            if let Some(m) = index_matches(ind, e) {
                ok = true;
                update(&mut d, &m);
                matched.push(e.clone());
                break;
            }
        }
        if !ok {
            return Ok(None);
        }
    }
    for k in [1, 2] {
        let remaining: Vec<Expr> = all
            .iter()
            .filter(|i| !matched.contains(i))
            .cloned()
            .collect();
        for ind in indices.iter().filter(|i| kind(i) == k) {
            let mut ok = false;
            for e in &remaining {
                if let Some(m) = index_matches(ind, e) {
                    if let Some(prev) = get(&d, &neg(ind))
                        && Some(&neg(prev)) != get(&m, ind)
                    {
                        return Ok(None);
                    }
                    ok = true;
                    update(&mut d, &m);
                    matched.push(e.clone());
                    break;
                }
            }
            if !ok {
                return Ok(None);
            }
        }
    }
    if matched.len() < indices.len() {
        return Ok(None);
    }
    Ok(Some(d))
}

/// `Tensor.matches(expr)`: under the symmetries of `expr`.
fn tensor_matches(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Result<Option<Repl>> {
    let mut d = repl.clone();
    if pat == expr {
        return Ok(Some(d));
    }
    if !is_tensor(expr) || super::component(pat) != super::component(expr) {
        return Ok(None);
    }
    for new in super::tensor::symmetrized_forms(expr)? {
        if let Some(m) = tensor_matches_plain(pat, &new, &d, old)? {
            update(&mut d, &m);
            return Ok(Some(d));
        }
    }
    Ok(None)
}

/// `Tensor._matches(expr)`: index by index.
fn tensor_matches_plain(pat: &Expr, expr: &Expr, repl: &Repl, _old: bool) -> Result<Option<Repl>> {
    let mut d = repl.clone();
    if pat == expr {
        return Ok(Some(d));
    }
    if !is_tensor(expr) || super::component(pat) != super::component(expr) {
        return Ok(None);
    }
    let si = get_indices(pat)?;
    let ei = get_indices(expr)?;
    if si.len() != ei.len() {
        return Ok(None);
    }
    for (s, e) in si.iter().zip(&ei) {
        let Some(m) = index_matches(s, e) else {
            return Ok(None);
        };
        if let Some(prev) = get(&d, &neg(s))
            && Some(&neg(prev)) != get(&m, s)
        {
            return Ok(None);
        }
        update(&mut d, &m);
    }
    Ok(Some(d))
}

/// `TensExpr._matches_simple(expr)`: without wilds, a match is a zero
/// difference.
fn matches_simple(pat: &Expr, expr: &Expr, repl: &Repl) -> Result<Option<Repl>> {
    let fp = get_free_indices(pat)?;
    if !is_tens_expr(expr) {
        if !fp.is_empty() {
            return Ok(None);
        }
    } else {
        let fe = get_free_indices(expr)?;
        let same = fp.iter().all(|x| fe.contains(x)) && fe.iter().all(|x| fp.contains(x));
        if !same {
            return Ok(None);
        }
    }
    let diff = super::expr::sub(pat, expr)?;
    if super::canon::canon_bp(&diff)?.is_zero() {
        Ok(Some(repl.clone()))
    } else {
        Ok(None)
    }
}

/// `TensMul.matches(expr)`.
fn mul_matches(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Result<Option<Repl>> {
    let commute = expr
        .args()
        .iter()
        .filter(|a| is(a, T::Tensor))
        .all(|a| super::head_comm(super::component(a)) == 0);
    if !commute {
        return Err(Error::NotImplemented(
            "Tensor matching not implemented for non-commuting tensors".into(),
        ));
    }
    matches_commutative(pat, expr, repl, old)
}

/// `TensMul._matches_commutative(expr)`.
fn matches_commutative(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Result<Option<Repl>> {
    let ctx = pat.context();
    let mut expr = expr.clone();
    if !is(&expr, T::TensMul) {
        if is_tens_expr(&expr) || crate::build::logic::is_expr(&expr) {
            expr = super::mul::new(&ctx, vec![expr])?;
        } else {
            return Ok(None);
        }
    }
    let mut pat = pat.clone();
    let mut d = repl.clone();
    if !repl.0.is_empty() {
        let indices: Vec<Expr> = repl
            .0
            .iter()
            .map(|(_, v)| v.clone())
            .filter(is_index)
            .collect();
        if let Some(r) = super::mul::dedupe_indices(&pat, &indices)? {
            pat = r;
        }
        if let Some(r) = super::mul::dedupe_indices(&expr, &indices)? {
            expr = r;
        }
    }
    let mut expr_coeff = ctx.one();
    for a in expr.args().iter().filter(|a| !is_tens_expr(a)) {
        expr_coeff = ctx.mul([expr_coeff, a.clone()])?;
    }
    if pat == expr {
        return Ok(Some(d));
    }
    if wilds(&pat).is_empty() {
        return matches_simple(&pat, &expr, &d);
    }
    let kind = |a: &Expr| -> u8 {
        if is(a, T::WildTensor) {
            0
        } else if is_tens_expr(a) {
            1
        } else {
            2
        }
    };
    let q_wild: Vec<Expr> = pat
        .args()
        .iter()
        .filter(|a| kind(a) == 0)
        .cloned()
        .collect();
    let q_tens: Vec<Expr> = pat
        .args()
        .iter()
        .filter(|a| kind(a) == 1)
        .cloned()
        .collect();
    let q_coeff: Vec<Expr> = pat
        .args()
        .iter()
        .filter(|a| kind(a) == 2)
        .cloned()
        .collect();

    let e_coeff: Vec<Expr> = expr
        .args()
        .iter()
        .filter(|a| kind(a) == 2)
        .cloned()
        .collect();
    let e_tens_only: Vec<Expr> = expr
        .args()
        .iter()
        .filter(|a| kind(a) == 1)
        .cloned()
        .collect();
    if !q_coeff.is_empty() {
        let m = super::mul::doit_any(&super::mul::new(&ctx, q_coeff.clone())?, false)?;
        if m != coeff(&pat)? {
            return Err(Error::NotImplemented(format!(
                "Found something that we do not know to handle: {q_coeff:?}"
            )));
        }
    }
    if !e_coeff.is_empty() {
        let m = super::mul::doit_any(&super::mul::new(&ctx, e_coeff.clone())?, false)?;
        if m != expr_coeff {
            return Err(Error::NotImplemented(format!(
                "Found something that we do not know to handle: {e_coeff:?}"
            )));
        }
    }
    let heads = |v: &[Expr]| -> Vec<Vec<Expr>> {
        let mut out: Vec<Vec<Expr>> = vec![];
        for x in v {
            let c = components(x).unwrap_or_default();
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    };
    let qh = heads(&q_tens);
    let eh = heads(&e_tens_only);
    if !qh.iter().all(|h| eh.contains(h)) {
        return Ok(None);
    }

    if let Some(q_tensor) = q_tens.first() {
        for q in super::tensor::symmetrized_forms(q_tensor)? {
            for e in &e_tens_only {
                let (sign, qt) = if is(&q, T::TensMul) {
                    (-1, super::expr::times(&ctx, &ctx.int(-1), &q)?)
                } else {
                    (1, q.clone())
                };
                let Some(m) = tensor_matches_plain(&qt, e, &Repl::default(), old)? else {
                    continue;
                };
                let mut rq_args = vec![ctx.int(sign)];
                rq_args.extend(pat.args().iter().filter(|a| *a != q_tensor).cloned());
                let rem_query = super::mul::doit_any(&super::mul::new(&ctx, rq_args)?, false)?;
                let re_args: Vec<Expr> = expr.args().iter().filter(|a| *a != e).cloned().collect();
                let rem_expr = super::mul::doit_any(&super::mul::new(&ctx, re_args)?, false)?;
                let mut tmp = d.clone();
                update(&mut tmp, &m);
                let rem_m =
                    crate::build::matching::tens_or_core_matches(&rem_query, &rem_expr, &tmp, old)?;
                if let Some(rm) = rem_m {
                    let consistent = rm.0.iter().all(|(k, v)| {
                        !is_index(k)
                            || get(&rm, &neg(k)).is_none_or(|w| is_index(v) && *w == neg(v))
                    });
                    if consistent {
                        update(&mut d, &rm);
                        return Ok(Some(d));
                    }
                }
            }
        }
        return Ok(None);
    }
    let mut matched: Vec<Expr> = vec![];
    let (indexless, with_idx): (Vec<Expr>, Vec<Expr>) = q_wild
        .iter()
        .cloned()
        .partition(|w| get_free_indices(w).map(|f| f.is_empty()).unwrap_or(false));
    for w in &with_idx {
        let fw = get_free_indices(w)?;
        let mut to_try = vec![];
        for t in &e_tens_only {
            let ft = get_free_indices(t)?;
            let shares = ft
                .iter()
                .all(|i| fw.iter().any(|j| index_matches(j, i).is_some()));
            if shares {
                to_try.push(t.clone());
            }
        }
        let m = super::mul::doit_any(&super::mul::new(&ctx, to_try.clone())?, false)?;
        match wild_tensor_matches(w, &m, &Repl::default())? {
            None => return Ok(None),
            Some(mm) => {
                matched.extend(to_try);
                update(&mut d, &mm);
            }
        }
    }
    let remaining: Vec<Expr> = e_tens_only
        .iter()
        .filter(|t| !matched.contains(t))
        .cloned()
        .collect();
    if let Some(w) = indexless.first() {
        let mut args = vec![ctx.one()];
        args.extend(remaining);
        let m = super::mul::doit_any(&super::mul::new(&ctx, args)?, false)?;
        match wild_tensor_matches(w, &m, &Repl::default())? {
            None => return Ok(None),
            Some(mm) => update(&mut d, &mm),
        }
    } else if !remaining.is_empty() {
        return Ok(None);
    }
    let pc = coeff(&pat)?;
    match ctx.pattern_matches(&pc, &expr_coeff, &Repl::default(), old)? {
        None => Ok(None),
        Some(m) => {
            update(&mut d, &m);
            Ok(Some(d))
        }
    }
}

/// `TensAdd.matches(expr)`.
fn add_matches(pat: &Expr, expr: &Expr, repl: &Repl, old: bool) -> Result<Option<Repl>> {
    let mut d = repl.clone();
    if !is(expr, T::TensAdd) {
        return Ok(None);
    }
    if wilds(pat).is_empty() {
        return matches_simple(pat, expr, &d);
    }
    let key = |a: &Expr| -> u8 {
        let w = wilds(a);
        if w.is_empty() {
            0
        } else if w.iter().any(|x| is(x, T::WildTensor)) {
            1
        } else {
            2
        }
    };
    let qn: Vec<Expr> = pat.args().iter().filter(|a| key(a) == 0).cloned().collect();
    let qo: Vec<Expr> = pat.args().iter().filter(|a| key(a) == 2).cloned().collect();
    let qw: Vec<Expr> = pat.args().iter().filter(|a| key(a) == 1).cloned().collect();
    let en: Vec<Expr> = expr
        .args()
        .iter()
        .filter(|a| key(a) == 0)
        .cloned()
        .collect();
    let mut matched: Vec<Expr> = vec![];
    for q in &qn {
        let mut ok = false;
        for e in &en {
            if matched.contains(e) {
                continue;
            }
            if let Some(m) = crate::build::matching::tens_or_core_matches(q, e, &d, old)? {
                ok = true;
                update(&mut d, &m);
                matched.push(e.clone());
                break;
            }
        }
        if !ok {
            return Ok(None);
        }
    }
    let ctx = pat.context();
    for (group, by_component) in [(&qo, false), (&qw, true)] {
        let remaining: Vec<Expr> = en
            .iter()
            .filter(|t| !matched.contains(t))
            .cloned()
            .collect();
        for w in group.iter() {
            for e in &remaining {
                if let Some(mut m) =
                    crate::build::matching::tens_or_core_matches(w, e, &Repl::default(), old)?
                {
                    matched.push(e.clone());
                    let k = if by_component && is_tensor(w) {
                        super::component(w).clone()
                    } else {
                        w.clone()
                    };
                    if let Some(prev) = get(&d, &k).cloned() {
                        if let Some(pos) = m.0.iter().position(|(a, _)| *a == k) {
                            let (_, v) = m.0.remove(pos);
                            let s = wild_expr_add(&ctx, &prev, &v)?;
                            d.insert(&k, &s);
                        }
                    }
                    update(&mut d, &m);
                }
            }
        }
    }
    let remaining: Vec<Expr> = en
        .iter()
        .filter(|t| !matched.contains(t))
        .cloned()
        .collect();
    if !remaining.is_empty() {
        return Ok(None);
    }
    Ok(Some(d))
}

/// `a + b` of two matched values (`_WildTensExpr.__add__`).
fn wild_expr_add(ctx: &crate::expr::Context, a: &Expr, b: &Expr) -> Result<Expr> {
    if is(a, T::WildTensExpr) && is(b, T::WildTensExpr) {
        let s = super::expr::add(&a.args()[0], &b.args()[0])?;
        return Ok(super::raw(ctx, T::WildTensExpr, vec![s]));
    }
    if is(a, T::WildTensExpr) || is(b, T::WildTensExpr) {
        return Err(Error::Type(
            "Cannot add a _WildTensExpr to another object".into(),
        ));
    }
    if is_tens_expr(a) || is_tens_expr(b) {
        return super::expr::add(a, b);
    }
    ctx.add([a.clone(), b.clone()])
}

/// `_WildTensExpr(expr)(*indices)`: the expression with its free indices
/// renamed.
pub fn wild_expr_call(w: &Expr, indices: &[Expr]) -> Result<Expr> {
    let expr = &w.args()[0];
    let free = get_free_indices(expr)?;
    let repl: Vec<(Expr, Expr)> = free.into_iter().zip(indices.iter().cloned()).collect();
    super::expr::replace_indices(expr, &repl)
}
