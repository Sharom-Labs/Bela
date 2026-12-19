//! `canon_bp` (the Butler-Portugal canonicalization of tensor
//! expressions), `expand`, `contract_metric`, `substitute_indices`,
//! `riemann_cyclic` and `get_lines`.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_combinatorics::tensor_can::{self as tc, Metrics};

use super::expr::{components, dum, free, index_structure};
use super::mul::{indices_to_args_pos, set_new_index_structure, sorted_components};
use super::structure::{IndexStructure, components_canon_args};
use super::{T, class, is, is_tens_expr, is_tensor, value_error};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};

fn comb_err(e: bela_combinatorics::Error) -> Error {
    match e.kind {
        bela_combinatorics::ErrorKind::Type => Error::Type(e.message),
        bela_combinatorics::ErrorKind::NotImplemented => Error::NotImplemented(e.message),
        bela_combinatorics::ErrorKind::Index => Error::Index(e.message),
        bela_combinatorics::ErrorKind::Value => Error::InvalidArgument(e.message),
    }
}

/// `expr.expand()` of a tensor expression: the coefficients expanded, the
/// sums among the factors of products distributed.
pub fn expand(e: &Expr) -> Result<Expr> {
    let (mut e, _) = expand_pass(e)?;
    loop {
        let was = e.clone();
        e = expand_pass(&e)?.0;
        if e == was {
            return Ok(e);
        }
    }
}

/// One `_expand_hint` pass over the tree.
fn expand_pass(e: &Expr) -> Result<(Expr, bool)> {
    let ctx = e.context();
    if !is_tens_expr(e) {
        let r = ctx.expand(e)?;
        let hit = r != *e;
        return Ok((r, hit));
    }
    let mut hit = false;
    let mut args = vec![];
    for a in e.args() {
        let (x, h) = if is_tens_expr(a) {
            expand_pass(a)?
        } else if crate::build::logic::is_expr(a)
            && !matches!(
                a.node(),
                crate::expr::Node::Compound(crate::expr::Compound::Tuple, _)
            )
        {
            let r = ctx.expand(a)?;
            let h = r != *a;
            (r, h)
        } else {
            (a.clone(), false)
        };
        hit |= h;
        args.push(x);
    }
    let mut e = e.clone();
    if hit {
        e = match class(&e) {
            Some(T::TensMul) => super::mul::new(&ctx, args)?,
            Some(T::TensAdd) => super::add::new(&ctx, args)?,
            _ => ctx.rebuild(e.node(), args)?,
        };
    }
    if is(&e, T::TensMul) {
        let n = super::mul::expand_mul(&e)?;
        if n != e {
            return Ok((n, true));
        }
    }
    Ok((e, hit))
}

/// `canonicalize(g, dummies, msym, *v)` over the structure of `t`.
fn canonicalize(t: &Expr, s: &IndexStructure, comps: &[Expr]) -> Result<Option<Vec<usize>>> {
    let _ = t;
    let (g, dummies, msym) = s.indices_canon_args()?;
    let v = components_canon_args(comps)?;
    tc::canonicalize(&g, &Metrics::Many(dummies, msym), &v).map_err(comb_err)
}

/// `perm2tensor(t, g)`.
pub fn perm2tensor(t: &Expr, g: &[usize]) -> Result<Expr> {
    let nim = index_structure(t)?.perm2tensor(g)?;
    let res = set_new_index_structure(t, &nim)?;
    if g[g.len() - 1] != g.len() - 1 {
        return super::expr::neg(&res);
    }
    Ok(res)
}

/// `canon_bp(p)`.
pub fn canon_bp(p: &Expr) -> Result<Expr> {
    let ctx = p.context();
    match class(p) {
        Some(T::Tensor | T::WildTensor) => {
            let expr = expand(p)?;
            let s = index_structure(&expr)?;
            match canonicalize(&expr, &s, &[super::component(&expr).clone()])? {
                None => Ok(ctx.zero()),
                Some(can) => perm2tensor(p, &can),
            }
        }
        Some(T::TensMul) => {
            let expr = expand(p)?;
            if is(&expr, T::TensAdd) {
                return canon_bp(&expr);
            }
            if !is_tens_expr(&expr) || components(&expr)?.is_empty() {
                return Ok(expr);
            }
            let expr = super::expr::doit(&expr, false)?;
            let t = sorted_components(&expr)?;
            if !is_tens_expr(&t) {
                return Ok(t);
            }
            let s = index_structure(&t)?;
            match canonicalize(&t, &s, &components(&t)?)? {
                None => Ok(ctx.zero()),
                Some(can) => perm2tensor(&t, &can),
            }
        }
        Some(T::TensAdd) => {
            let expr = expand(p)?;
            if is(&expr, T::TensAdd) {
                let args = expr
                    .args()
                    .iter()
                    .map(canon_bp)
                    .collect::<Result<Vec<_>>>()?;
                let s = super::add::new(&ctx, args)?;
                return super::add::doit_any(&s, false);
            }
            canon_bp(&expr)
        }
        Some(c) if c.is_expr() => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'canon_bp'",
            c.name()
        ))),
        _ => Ok(p.clone()),
    }
}

/// `contract_metric(t, g)`.
pub fn contract_metric(t: &Expr, g: &Expr) -> Result<Expr> {
    let ctx = t.context();
    match class(t) {
        Some(T::Tensor | T::WildTensor) => super::tensor::contract_metric(t, g),
        Some(T::TensMul) => mul_contract_metric(t, g),
        Some(T::TensAdd) => {
            let args = t
                .args()
                .iter()
                .map(|x| contract_metric(x, g))
                .collect::<Result<Vec<_>>>()?;
            let s = super::add::doit_any(&super::add::new(&ctx, args)?, false)?;
            canon_bp(&s)
        }
        Some(c) if c.is_expr() => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'contract_metric'",
            c.name()
        ))),
        _ => Ok(t.clone()),
    }
}

/// `contract_delta(t, delta)`.
pub fn contract_delta(t: &Expr, delta: &Expr) -> Result<Expr> {
    let ctx = t.context();
    match class(t) {
        Some(T::TensAdd) => {
            let args = t
                .args()
                .iter()
                .map(|x| {
                    if is_tens_expr(x) {
                        contract_delta(x, delta)
                    } else {
                        Ok(x.clone())
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            let s = super::add::doit_any(&super::add::new(&ctx, args)?, false)?;
            canon_bp(&s)
        }
        _ => contract_metric(t, delta),
    }
}

/// `TensMul.contract_metric(g)`.
fn mul_contract_metric(t: &Expr, g: &Expr) -> Result<Expr> {
    let ctx = t.context();
    let expr = super::expr::doit(&expand(t)?, false)?;
    if *t != expr {
        let expr = canon_bp(&expr)?;
        return contract_metric(&expr, g);
    }
    let pos_map = indices_to_args_pos(t)?;
    let mut args: Vec<Expr> = t.args().to_vec();
    let antisym = super::tensor::metric_antisym(g)?;
    let gpos: Vec<usize> = t
        .args()
        .iter()
        .enumerate()
        .filter(|(_, x)| is_tensor(x) && super::component(x) == g)
        .map(|(i, _)| i)
        .collect();
    if gpos.is_empty() {
        return Ok(t.clone());
    }
    let mut sign = ctx.one();
    let mut dum = dum(t)?;
    let mut free = free(t)?;
    let mut elim: Vec<usize> = vec![];
    let not_antisym = !matches!(antisym, Some(1));
    for &gposx in &gpos {
        if elim.contains(&gposx) {
            continue;
        }
        let free1: Vec<(Expr, usize)> = free
            .iter()
            .filter(|x| pos_map[x.1] == gposx)
            .cloned()
            .collect();
        let dum1: Vec<(usize, usize)> = dum
            .iter()
            .filter(|x| pos_map[x.0] == gposx || pos_map[x.1] == gposx)
            .copied()
            .collect();
        if dum1.is_empty() {
            continue;
        }
        elim.push(gposx);
        args[gposx] = ctx.one();
        if dum1.len() == 2 {
            let (d10, d11) = (dum1[0], dum1[1]);
            if not_antisym {
                let p0 = if pos_map[d10.1] == gposx {
                    d10.0
                } else {
                    d10.1
                };
                let p1 = if pos_map[d11.1] == gposx {
                    d11.0
                } else {
                    d11.1
                };
                dum.push((p0, p1));
            } else {
                let p0 = if pos_map[d10.1] == gposx {
                    if d10.1 == 1 {
                        sign = ctx.neg(&sign)?;
                    }
                    d10.0
                } else {
                    if d10.0 == 0 {
                        sign = ctx.neg(&sign)?;
                    }
                    d10.1
                };
                let p1 = if pos_map[d11.1] == gposx {
                    sign = ctx.neg(&sign)?;
                    d11.0
                } else {
                    d11.1
                };
                dum.push((p0, p1));
            }
        } else if dum1.len() == 1 {
            let (dp0, dp1) = dum1[0];
            if pos_map[dp0] == pos_map[dp1] {
                let typ = &super::head_index_types(g)[0];
                sign = ctx.mul([sign, super::dim(typ).clone()])?;
                if !not_antisym && dp0 < dp1 {
                    sign = ctx.neg(&sign)?;
                }
            } else {
                let p1 = if pos_map[dp0] == gposx {
                    if !not_antisym && dp0 == 0 {
                        sign = ctx.neg(&sign)?;
                    }
                    dp1
                } else {
                    dp0
                };
                let (ind, _) = free1
                    .first()
                    .cloned()
                    .ok_or_else(|| Error::Index("list index out of range".into()))?;
                free.push((ind, p1));
            }
        }
        dum.retain(|x| !dum1.contains(x));
        free.retain(|x| !free1.contains(x));
    }
    let mut shift = 0;
    let mut shifts = vec![0; args.len()];
    for (i, s) in shifts.iter_mut().enumerate() {
        if elim.contains(&i) {
            shift += 2;
            continue;
        }
        *s = shift;
    }
    let free: Vec<(Expr, usize)> = free
        .into_iter()
        .filter(|(_, p)| !elim.contains(&pos_map[*p]))
        .map(|(i, p)| (i, p - shifts[pos_map[p]]))
        .collect();
    let dum: Vec<(usize, usize)> = dum
        .into_iter()
        .filter(|(p0, p1)| !elim.contains(&pos_map[*p0]) && !elim.contains(&pos_map[*p1]))
        .map(|(p0, p1)| (p0 - shifts[pos_map[p0]], p1 - shifts[pos_map[p1]]))
        .collect();
    let m = super::mul::doit_any(&super::mul::new(&ctx, args)?, false)?;
    let res = super::expr::times(&ctx, &sign, &m)?;
    let res = super::expr::doit_with(&res, false)?;
    if !is_tens_expr(&res) {
        return Ok(res);
    }
    let im = IndexStructure::from_components_free_dum(&components(&res)?, free, dum)?;
    set_new_index_structure(&res, &im)
}

/// `substitute_indices(t, *index_tuples)`.
pub fn substitute_indices(t: &Expr, tuples: &[(Expr, Expr)]) -> Result<Expr> {
    match class(t) {
        Some(T::Tensor | T::WildTensor) => super::tensor::substitute_indices(t, tuples),
        Some(T::TensMul) => super::mul::substitute_indices(t, tuples),
        Some(T::TensAdd) => super::add::substitute_indices(t, tuples),
        Some(c) if c.is_expr() => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'substitute_indices'",
            c.name()
        ))),
        _ => Ok(t.clone()),
    }
}

/// `tensor_mul(*a)`: the product of the factors.
pub fn tensor_mul(ctx: &Context, a: &[Expr]) -> Result<Expr> {
    if a.is_empty() {
        let m = super::mul::new(ctx, vec![ctx.one()])?;
        return super::mul::doit_any(&m, false);
    }
    let mut t = a[0].clone();
    for x in &a[1..] {
        t = super::expr::times(ctx, &t, x)?;
    }
    Ok(t)
}

/// `riemann_cyclic_replace(t_r)`.
pub fn riemann_cyclic_replace(t: &Expr) -> Result<Expr> {
    let ctx = t.context();
    let mut f = free(t)?;
    f.sort_by_key(|x| x.1);
    if f.len() != 4 {
        return Err(value_error(format!(
            "not enough values to unpack (expected 4, got {})",
            f.len()
        )));
    }
    let (m, n, p, q) = (
        f[0].0.clone(),
        f[1].0.clone(),
        f[2].0.clone(),
        f[3].0.clone(),
    );
    let third = ctx.rational(1, 3)?;
    let t0 = super::expr::times(&ctx, t, &ctx.rational(2, 3)?)?;
    let s1 = substitute_indices(
        t,
        &[
            (m.clone(), m.clone()),
            (n.clone(), q.clone()),
            (p.clone(), n.clone()),
            (q.clone(), p.clone()),
        ],
    )?;
    let t1 = super::expr::times(&ctx, &super::tensor::neg_any(&s1)?, &third)?;
    let s2 = substitute_indices(
        t,
        &[
            (m.clone(), m),
            (n.clone(), p.clone()),
            (p, n),
            (q.clone(), q),
        ],
    )?;
    let t2 = super::expr::times(&ctx, &s2, &third)?;
    let s = super::expr::add(&t0, &t1)?;
    super::expr::add(&s, &t2)
}

/// `riemann_cyclic(t2)`.
pub fn riemann_cyclic(t: &Expr) -> Result<Expr> {
    let ctx = t.context();
    let t2 = expand(t)?;
    let args: Vec<Expr> = if matches!(class(&t2), Some(T::TensMul | T::Tensor)) {
        vec![t2.clone()]
    } else {
        t2.args().to_vec()
    };
    let mut a3 = vec![];
    for x in &args {
        let parts = split_any(x)?;
        let replaced = parts
            .iter()
            .map(riemann_cyclic_replace)
            .collect::<Result<Vec<_>>>()?;
        a3.push(tensor_mul(&ctx, &replaced)?);
    }
    let t3 = super::add::doit_any(&super::add::new(&ctx, a3)?, false)?;
    if t3.is_zero() {
        return Ok(t3);
    }
    canon_bp(&t3)
}

/// `x.split()`.
pub fn split_any(x: &Expr) -> Result<Vec<Expr>> {
    match class(x) {
        Some(T::Tensor | T::WildTensor) => Ok(vec![x.clone()]),
        Some(T::TensMul) => super::mul::split(x),
        _ => Err(Error::Attribute(format!(
            "'{}' object has no attribute 'split'",
            crate::order::class_name(x)
        ))),
    }
}

/// `get_coeff(t)`.
pub fn get_coeff(t: &Expr) -> Result<Expr> {
    match class(t) {
        Some(T::Tensor | T::WildTensor) => Ok(t.context().one()),
        Some(T::TensMul) => super::expr::coeff(t),
        Some(c) if c.is_expr() => Err(value_error(
            "no coefficient associated to this tensor expression",
        )),
        _ => Ok(t.clone()),
    }
}

/// `get_lines(ex, index_type)`: `(lines, traces, rest)`.
#[allow(clippy::type_complexity)]
pub fn get_lines(ex: &Expr, typ: &Expr) -> Result<(Vec<Vec<usize>>, Vec<Vec<usize>>, Vec<usize>)> {
    let arguments = ex.args();
    let mut dt: Vec<(Expr, Vec<usize>)> = vec![];
    for c in arguments {
        if !is_tens_expr(c) || dt.iter().any(|(k, _)| k == c) {
            continue;
        }
        let types = super::head_index_types(super::component(c));
        let a: Vec<usize> = (0..types.len()).filter(|&i| types[i] == *typ).collect();
        if a.len() > 2 {
            return Err(value_error(format!(
                "at most two indices of type {} allowed",
                super::name(typ)
            )));
        }
        if a.len() == 2 {
            dt.push((c.clone(), a));
        }
    }
    let get = |c: &Expr| dt.iter().find(|(k, _)| k == c).map(|(_, v)| v.clone());
    let mut lines: Vec<Vec<usize>> = vec![];
    let mut traces: Vec<Vec<usize>> = vec![];
    let mut traces1: Vec<Vec<usize>> = vec![];
    for (p0, p1, c0, c1) in super::mul::dum_in_args(ex)? {
        let Some(ta0) = get(&arguments[c0]) else {
            continue;
        };
        if c0 == c1 {
            traces.push(vec![c0]);
            continue;
        }
        let ta1 = get(&arguments[c1]).ok_or_else(|| Error::Key(arguments[c1].to_string()))?;
        if !ta0.contains(&p0) {
            continue;
        }
        let i0 = ta0.iter().position(|&x| x == p0);
        let i1 = ta1.iter().position(|&x| x == p1);
        if i1.is_none() {
            return Err(value_error(format!("{p1} is not in list")));
        }
        if i0 == i1 {
            return Err(Error::NotImplemented(String::new()));
        }
        let (b0, b1) = if p0 == ta0[1] { (c0, c1) } else { (c1, c0) };
        let mut lines1 = lines.clone();
        let mut found = false;
        for (k, line) in lines.iter_mut().enumerate() {
            if *line.last().unwrap() == b0 {
                if line[0] == b1 {
                    let mn = *line.iter().min().unwrap();
                    let n = line.iter().position(|&x| x == mn).unwrap();
                    traces1.push(line.clone());
                    let mut t = line[n..].to_vec();
                    t.extend_from_slice(&line[..n]);
                    traces.push(t);
                } else {
                    line.push(b1);
                    lines1[k] = line.clone();
                }
                found = true;
                break;
            } else if line[0] == b1 {
                line.insert(0, b0);
                lines1[k] = line.clone();
                found = true;
                break;
            }
        }
        if !found {
            lines1.push(vec![b0, b1]);
        }
        lines = lines1
            .into_iter()
            .filter(|x| !traces1.contains(x))
            .collect();
        lines = join_lines(lines)?;
    }
    let mut used: Vec<usize> = vec![];
    for line in lines.iter().chain(&traces) {
        used.extend(line.iter().copied());
    }
    let rest = (0..arguments.len()).filter(|x| !used.contains(x)).collect();
    Ok((lines, traces, rest))
}

/// `_join_lines(a)` of `get_lines` (whose loop moves on past a line it
/// has just joined, as Python's `for j in range(...)` does).
fn join_lines(mut a: Vec<Vec<usize>>) -> Result<Vec<Vec<usize>>> {
    let mut i = 0;
    while i < a.len() {
        let mut xend = *a[i].last().unwrap();
        let mut xstart = a[i][0];
        let mut hit = true;
        while hit {
            hit = false;
            let n0 = a.len();
            for j in i + 1..n0 {
                if j >= a.len() {
                    break;
                }
                if a[j][0] == xend {
                    hit = true;
                    let tail = a[j][1..].to_vec();
                    a[i].extend(tail);
                    xend = *a[i].last().unwrap();
                    a.remove(j);
                    continue;
                }
                if a[j][0] == xstart {
                    // SymPy adds a reversed iterator to a list here, and fails.
                    return Err(Error::Type(
                        "unsupported operand type(s) for +: 'list_reverseiterator' and 'list'"
                            .into(),
                    ));
                }
                if *a[j].last().unwrap() == xend {
                    hit = true;
                    let n = a[j].len();
                    let head: Vec<usize> = a[j][..n - 1].iter().rev().copied().collect();
                    a[i].extend(head);
                    xend = *a[i].last().unwrap();
                    a.remove(j);
                    continue;
                }
                if *a[j].last().unwrap() == xstart {
                    hit = true;
                    let n = a[j].len();
                    let mut y = a[j][..n - 1].to_vec();
                    y.extend(a[i].iter().copied());
                    a[i] = y;
                    xstart = a[i][0];
                    a.remove(j);
                    continue;
                }
            }
        }
        i += 1;
    }
    Ok(a)
}
